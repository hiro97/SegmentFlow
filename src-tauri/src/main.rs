#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
  env,
  fs::{self, File},
  io::Write,
  path::{Path, PathBuf},
  process::Command,
};
use tauri::api::path as tauri_path;
use tauri::AppHandle;
#[allow(unused_imports)]
use tauri::Manager;
use tempfile::NamedTempFile;
use uuid::Uuid;
use which::which;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SegmentRecord {
  index: usize,
  source_path: String,
  source_name: String,
  source_stem: String,
  source_extension: String,
  duration_ms: u64,
  label: Option<String>,
  subtitle_path: Option<String>,
  /// Precise duration in seconds (f64) from ffprobe.
  /// This field preserves sub-millisecond precision to prevent cumulative drift
  /// in long videos when splitting. Optional for backward compatibility.
  #[serde(default)]
  duration_seconds_precise: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MergeSession {
  session_id: String,
  created_at: String,
  output_path: Option<String>,
  #[serde(default)]
  session_name: String,
  items: Vec<SegmentRecord>,
}

#[derive(Debug, Deserialize)]
struct MergeItem {
  path: String,
  label: Option<String>,
  subtitle_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MergeRequest {
  items: Vec<MergeItem>,
  output_path: String,
  output_subtitle_path: Option<String>,
  output_subtitle_format: Option<String>, // "srt" or "vtt"
}

#[derive(Debug, Serialize)]
struct MergeResponse {
  session: MergeSession,
  metadata_path: String,
  merged_subtitle_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SplitRequest {
  session_id: String,
  subtitle_path: String,
  output_dir: String,
  output_subtitle_format: Option<String>, // "srt" or "vtt"
}

#[derive(Debug, Serialize)]
struct SplitProduct {
  index: usize,
  label: Option<String>,
  subtitle_path: String,
  duration_ms: u64,
}

#[derive(Debug, Serialize)]
struct SplitResponse {
  outputs: Vec<SplitProduct>,
}

#[tauri::command]
fn probe_video_duration(app: AppHandle, path: String) -> Result<f64, String> {
  probe_duration_with_app(Path::new(&path), &app).map_err(display_error)
}

#[tauri::command]
fn merge_videos(app: AppHandle, request: MergeRequest) -> Result<MergeResponse, String> {
  merge_videos_internal(&app, request).map_err(display_error)
}

#[tauri::command]
fn list_sessions(app: AppHandle) -> Result<Vec<MergeSession>, String> {
  let sessions = read_sessions(&app).map_err(display_error)?;
  Ok(sessions)
}

#[tauri::command]
fn split_video(app: AppHandle, request: SplitRequest) -> Result<SplitResponse, String> {
  split_video_internal(&app, request).map_err(display_error)
}

#[tauri::command]
fn export_session(app: AppHandle, session_id: String, destination_path: String) -> Result<(), String> {
  export_session_internal(&app, &session_id, &destination_path).map_err(display_error)
}

#[tauri::command]
fn import_session(app: AppHandle, source_path: String) -> Result<MergeSession, String> {
  import_session_internal(&app, &source_path).map_err(display_error)
}

fn display_error(error: anyhow::Error) -> String {
  format!("{:#}", error)
}

fn metadata_dir(app: &AppHandle) -> Result<PathBuf> {
  let base = tauri_path::app_local_data_dir(app.config().as_ref())
    .ok_or_else(|| anyhow!("Failed to resolve app data directory"))?;
  let dir = base.join("sessions");
  fs::create_dir_all(&dir).context("creating metadata directory")?;
  Ok(dir)
}

fn sessions_store_path(app: &AppHandle) -> Result<PathBuf> {
  Ok(metadata_dir(app)?.join("sessions.json"))
}

fn read_sessions(app: &AppHandle) -> Result<Vec<MergeSession>> {
  let path = sessions_store_path(app)?;
  if !path.exists() {
    return Ok(Vec::new());
  }
  let body = fs::read_to_string(path).context("reading sessions store")?;
  let mut sessions: Vec<MergeSession> = serde_json::from_str(&body).context("parsing sessions store")?;
  for session in sessions.iter_mut() {
    if session.session_name.trim().is_empty() {
      let name = infer_session_name(&session.items, session.output_path.as_ref(), &session.session_id);
      session.session_name = name;
    }
  }
  Ok(sessions)
}

fn write_sessions(app: &AppHandle, sessions: &[MergeSession]) -> Result<PathBuf> {
  let path = sessions_store_path(app)?;
  let body = serde_json::to_string_pretty(sessions).context("serializing sessions store")?;
  fs::write(&path, body).context("writing sessions store")?;
  Ok(path)
}

fn infer_session_name(items: &[SegmentRecord], output_path: Option<&String>, session_id: &str) -> String {
  if let Some(path) = output_path {
    if let Some(name) = Path::new(path).file_name().and_then(|v| v.to_str()) {
      if !name.trim().is_empty() {
        return name.to_string();
      }
    }
  }
  if let Some(first) = items.first() {
    if !first.source_name.trim().is_empty() {
      return first.source_name.clone();
    }
    if let Some(label) = &first.label {
      if !label.trim().is_empty() {
        return label.clone();
      }
    }
  }
  format!("Session-{}", &session_id[..session_id.len().min(8)])
}

fn export_session_internal(app: &AppHandle, session_id: &str, destination_path: &str) -> Result<()> {
  if destination_path.trim().is_empty() {
    return Err(anyhow!("Destination path is empty"));
  }
  let sessions = read_sessions(app)?;
  let session = sessions
    .into_iter()
    .find(|s| s.session_id == session_id)
    .ok_or_else(|| anyhow!("Session not found"))?;

  // Use the path as-is from the frontend
  let destination = PathBuf::from(destination_path);

  // Create parent directory if it doesn't exist
  if let Some(parent) = destination.parent() {
    if !parent.as_os_str().is_empty() && !parent.exists() {
      fs::create_dir_all(parent).context("creating export directory")?;
    }
  }

  let body = serde_json::to_string_pretty(&session).context("serializing session")?;

  // Write the file and provide detailed error context
  fs::write(&destination, body)
    .with_context(|| format!("Failed to write exported session to: {:?}", destination))?;

  Ok(())
}

fn import_session_internal(app: &AppHandle, source_path: &str) -> Result<MergeSession> {
  if source_path.trim().is_empty() {
    return Err(anyhow!("Source path is empty"));
  }

  let body = fs::read_to_string(source_path).context("reading session file")?;
  let mut session: MergeSession = serde_json::from_str(&body).context("parsing session file")?;

  if session.session_id.trim().is_empty() {
    session.session_id = Uuid::new_v4().to_string();
  }

  if session.created_at.trim().is_empty() {
    session.created_at = Utc::now().to_rfc3339();
  }

  if session.session_name.trim().is_empty() {
    session.session_name = infer_session_name(&session.items, session.output_path.as_ref(), &session.session_id);
  }

  let mut sessions = read_sessions(app)?;
  if sessions.iter().any(|s| s.session_id == session.session_id) {
    session.session_id = Uuid::new_v4().to_string();
  }

  let session_name = infer_session_name(&session.items, session.output_path.as_ref(), &session.session_id);
  session.session_name = session_name;

  sessions.push(session.clone());
  write_sessions(app, &sessions)?;

  let metadata_path = metadata_dir(app)?.join(format!("session-{}.json", session.session_id));
  let metadata_body = serde_json::to_string_pretty(&session).context("serializing imported session")?;
  fs::write(metadata_path, metadata_body).context("writing imported session metadata")?;

  Ok(session)
}

fn escape_concat_path(path: &Path) -> Result<String> {
  let raw = path
    .to_str()
    .ok_or_else(|| anyhow!("Invalid UTF-8 in path"))?;
  let mut escaped = String::with_capacity(raw.len());
  for ch in raw.chars() {
    if ch == '\'' {
      escaped.push_str("'\\''");
    } else {
      escaped.push(ch);
    }
  }
  Ok(escaped)
}

fn merge_videos_internal(app: &AppHandle, request: MergeRequest) -> Result<MergeResponse> {
  if request.items.is_empty() {
    return Err(anyhow!("No videos provided for merge"));
  }

  let mut concat_lines = Vec::with_capacity(request.items.len());
  let mut segment_records = Vec::with_capacity(request.items.len());

  for (index, item) in request.items.iter().enumerate() {
    let path = Path::new(&item.path);
    if !path.exists() {
      return Err(anyhow!("File not found: {}", item.path));
    }

    let duration_seconds = probe_duration(path)?;
    let duration_ms = (duration_seconds * 1000.0).round() as u64;
    let source_name = path
      .file_name()
      .and_then(|v| v.to_str())
      .ok_or_else(|| anyhow!("Unable to read file name for {}", item.path))?
      .to_string();
    let source_stem = path
      .file_stem()
      .and_then(|v| v.to_str())
      .unwrap_or("segment")
      .to_string();
    let source_extension = path
      .extension()
      .and_then(|v| v.to_str())
      .unwrap_or("")
      .to_string();

    segment_records.push(SegmentRecord {
      index,
      source_path: item.path.clone(),
      source_name,
      source_stem,
      source_extension,
      duration_ms,
      label: item.label.clone(),
      subtitle_path: item.subtitle_path.clone(),
      duration_seconds_precise: Some(duration_seconds),
    });

    let concat_line = format!("file '{}'", escape_concat_path(path)?);
    concat_lines.push(concat_line);
  }

  let mut concat_file = NamedTempFile::new().context("creating temporary concat file")?;
  concat_file
    .write_all(concat_lines.join("\n").as_bytes())
    .context("writing concat file")?;
  concat_file.flush().ok();

  let output_path = Path::new(&request.output_path);
  if let Some(parent) = output_path.parent() {
    if !parent.exists() {
      fs::create_dir_all(parent).context("creating output directory")?;
    }
  }

  let ffmpeg_args = vec![
    "-y".to_string(),
    "-f".to_string(),
    "concat".to_string(),
    "-safe".to_string(),
    "0".to_string(),
    "-i".to_string(),
    concat_file
      .path()
      .to_str()
      .ok_or_else(|| anyhow!("Invalid concat file path"))?
      .to_string(),
    "-c".to_string(),
    "copy".to_string(),
    output_path
      .to_str()
      .ok_or_else(|| anyhow!("Invalid output path"))?
      .to_string(),
  ];

  run_ffmpeg_with_app(&ffmpeg_args, app).context("merging videos with ffmpeg")?;

  // Validate merged video duration to detect potential issues
  if let Ok(actual_duration) = probe_duration(output_path) {
    let expected_duration: f64 = segment_records
      .iter()
      .filter_map(|r| r.duration_seconds_precise)
      .sum();

    let diff = (actual_duration - expected_duration).abs();
    if diff > 0.1 {
      eprintln!(
        "[WARNING] Merged video duration mismatch detected!\n  \
         Expected: {:.3}s, Actual: {:.3}s, Difference: {:.3}s\n  \
         This may indicate GOP alignment or container overhead issues.",
        expected_duration, actual_duration, diff
      );
    }
  }

  let session_id = Uuid::new_v4().to_string();
  let session_name = infer_session_name(&segment_records, Some(&request.output_path), &session_id);
  let session = MergeSession {
    session_id: session_id.clone(),
    created_at: Utc::now().to_rfc3339(),
    output_path: Some(request.output_path.clone()),
    session_name,
    items: segment_records.clone(),
  };

  let mut sessions = read_sessions(app)?;
  sessions.push(session.clone());
  write_sessions(app, &sessions)?;

  let metadata_path = metadata_dir(app)?.join(format!("session-{session_id}.json"));
  let metadata_body = serde_json::to_string_pretty(&session).context("serializing session metadata")?;
  fs::write(&metadata_path, metadata_body).context("writing session metadata file")?;

  // Merge subtitles if output_subtitle_path is provided
  let merged_subtitle_path = if let Some(subtitle_output) = &request.output_subtitle_path {
    let subtitle_path = Path::new(subtitle_output);

    // Check if any segment has a subtitle
    let has_subtitles = segment_records.iter().any(|r| r.subtitle_path.is_some());

    if has_subtitles {
      // Determine output format (user choice or detect from output path)
      let output_format = if let Some(format_str) = &request.output_subtitle_format {
        match format_str.to_lowercase().as_str() {
          "srt" => SubtitleFormat::Srt,
          "vtt" => SubtitleFormat::Vtt,
          _ => detect_subtitle_format_from_path(subtitle_path).unwrap_or(SubtitleFormat::Srt),
        }
      } else {
        // Default: detect from output file extension
        detect_subtitle_format_from_path(subtitle_path).unwrap_or(SubtitleFormat::Srt)
      };

      match merge_subtitles_internal(&segment_records, subtitle_path, output_format) {
        Ok(_) => {
          eprintln!("[SegmentFlow] Successfully merged subtitles to {:?}", subtitle_path);
          Some(subtitle_output.clone())
        }
        Err(e) => {
          eprintln!("[SegmentFlow] Failed to merge subtitles: {}", e);
          None
        }
      }
    } else {
      eprintln!("[SegmentFlow] No subtitles to merge");
      None
    }
  } else {
    None
  };

  Ok(MergeResponse {
    session,
    metadata_path: metadata_path.to_string_lossy().to_string(),
    merged_subtitle_path,
  })
}

fn split_video_internal(app: &AppHandle, request: SplitRequest) -> Result<SplitResponse> {
  let sessions = read_sessions(app)?;
  let session = sessions
    .into_iter()
    .find(|s| s.session_id == request.session_id)
    .ok_or_else(|| anyhow!("Session not found"))?;

  let subtitle_path = Path::new(&request.subtitle_path);
  if !subtitle_path.exists() {
    return Err(anyhow!("Subtitle file not found"));
  }

  let output_dir = Path::new(&request.output_dir);
  fs::create_dir_all(output_dir).context("creating output directory")?;

  // Read subtitle file first
  let subtitle_body = fs::read_to_string(subtitle_path).context("reading subtitle file")?;

  // Detect input subtitle format from content (more reliable than extension)
  let input_format = detect_subtitle_format_from_content(&subtitle_body);

  // Determine output format (user choice or same as input)
  let output_format = if let Some(format_str) = &request.output_subtitle_format {
    match format_str.to_lowercase().as_str() {
      "srt" => SubtitleFormat::Srt,
      "vtt" => SubtitleFormat::Vtt,
      _ => input_format, // fallback to input format
    }
  } else {
    input_format // default: same as input
  };

  let output_extension = match output_format {
    SubtitleFormat::Srt => "srt",
    SubtitleFormat::Vtt => "vtt",
  };

  let subtitle_entries = parse_subtitle(&subtitle_body, input_format).context("parsing subtitle file")?;

  let mut outputs = Vec::new();
  let mut cursor_ms: u64 = 0;
  // Track precise cumulative duration to prevent drift in long videos
  let mut precise_cursor_seconds: f64 = 0.0;

  for item in session.items.iter() {
    // Use precise calculation if available (prevents cumulative rounding errors)
    let start_ms = if item.duration_seconds_precise.is_some() {
      (precise_cursor_seconds * 1000.0).round() as u64
    } else {
      cursor_ms  // Fallback for old session files
    };

    let duration_ms = item.duration_ms;
    let end_ms = start_ms + duration_ms;

    let file_stem = sanitize_file_stem(&item.source_stem, item.index);
    let subtitle_output = output_dir.join(format!("{file_stem}.{output_extension}"));

    let segment_subs = slice_subtitles(&subtitle_entries, start_ms, end_ms);
    write_subtitle(&subtitle_output, &segment_subs, output_format)
      .with_context(|| format!("writing subtitles for segment {}", item.index + 1))?;

    outputs.push(SplitProduct {
      index: item.index,
      label: item.label.clone(),
      subtitle_path: subtitle_output.to_string_lossy().to_string(),
      duration_ms,
    });

    // Update precise cursor for next iteration
    if let Some(precise_dur) = item.duration_seconds_precise {
      precise_cursor_seconds += precise_dur;
    }
    cursor_ms = end_ms;
  }

  Ok(SplitResponse { outputs })
}

fn sanitize_file_stem(stem: &str, index: usize) -> String {
  let cleaned: String = stem
    .chars()
    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
    .collect::<String>()
    .trim_matches('-')
    .to_string();
  if cleaned.is_empty() {
    format!("segment-{index:03}")
  } else {
    format!("{index:03}-{cleaned}")
  }
}

fn probe_duration_with_app(path: &Path, app: &AppHandle) -> Result<f64> {
  let args = vec![
    "-v".to_string(),
    "error".to_string(),
    "-show_entries".to_string(),
    "format=duration".to_string(),
    "-of".to_string(),
    "default=noprint_wrappers=1:nokey=1".to_string(),
    path
      .to_str()
      .ok_or_else(|| anyhow!("Invalid path for ffprobe"))?
      .to_string(),
  ];

  let output = run_command_with_app("ffprobe", &args, app)?;
  let stdout = String::from_utf8_lossy(&output.stdout);
  let trimmed = stdout.trim();

  if trimmed.is_empty() {
    return Err(anyhow!("ffprobe returned no duration for {:?}", path));
  }

  let duration: f64 = trimmed
    .parse()
    .with_context(|| format!("Failed to parse duration from ffprobe output: {trimmed}"))?;

  Ok(duration)
}

fn probe_duration(path: &Path) -> Result<f64> {
  let args = vec![
    "-v".to_string(),
    "error".to_string(),
    "-show_entries".to_string(),
    "format=duration".to_string(),
    "-of".to_string(),
    "default=noprint_wrappers=1:nokey=1".to_string(),
    path
      .to_str()
      .ok_or_else(|| anyhow!("Invalid path for ffprobe"))?
      .to_string(),
  ];

  let output = run_command("ffprobe", &args)?;
  let stdout = String::from_utf8_lossy(&output.stdout);
  let duration = stdout
    .trim()
    .parse::<f64>()
    .map_err(|_| anyhow!("Unable to parse duration from ffprobe output: {}", stdout.trim()))?;
  Ok(duration)
}

fn run_ffmpeg_with_app(args: &[String], app: &AppHandle) -> Result<()> {
  run_command_with_app("ffmpeg", args, app)?;
  Ok(())
}

#[allow(dead_code)]
fn run_ffmpeg(args: &[String]) -> Result<()> {
  run_command("ffmpeg", args)?;
  Ok(())
}

struct CommandOutput {
  stdout: Vec<u8>,
}

fn run_command_with_app(binary: &str, args: &[String], app: &AppHandle) -> Result<CommandOutput> {
  let mut command = match binary {
    "ffmpeg" | "ffprobe" => {
      let resolved = resolve_ffmpeg_tool_with_app(binary, app)?;
      let cmd = Command::new(resolved);
      cmd
    }
    _ => Command::new(binary),
  };
  command.args(args);

  let output = command
    .output()
    .map_err(|e| anyhow!("Failed to run {binary}: {e}"))?;

  let status = output.status;
  if !status.success() {
    let stderr = String::from_utf8_lossy(&output.stderr);
    return Err(anyhow!(
      "{binary} failed with exit code {:?}: {stderr}",
      status.code()
    ));
  }

  Ok(CommandOutput {
    stdout: output.stdout,
  })
}

fn run_command(binary: &str, args: &[String]) -> Result<CommandOutput> {
  let mut command = match binary {
    "ffmpeg" | "ffprobe" => {
      let resolved = resolve_ffmpeg_tool(binary)?;
      let cmd = Command::new(resolved);
      cmd
    }
    _ => Command::new(binary),
  };
  command.args(args);

  let output = command
    .output()
    .map_err(|e| anyhow!("Failed to run {binary}: {e}"))?;

  if !output.status.success() {
    let stderr = String::from_utf8_lossy(&output.stderr);
    return Err(anyhow!(
      "{binary} exited with code {:?}: {}",
      output.status.code(),
      stderr.trim()
    ));
  }

  Ok(CommandOutput {
    stdout: output.stdout,
  })
}

fn resolve_ffmpeg_tool_with_app(tool: &str, app: &AppHandle) -> Result<PathBuf> {
  // First, try Tauri's resource resolver
  let resource_path = app
    .path_resolver()
    .resolve_resource(format!("resources/{}", tool));

  if let Some(path) = resource_path {
    if path.exists() {
      eprintln!("[SegmentFlow] Using bundled {} from Tauri resources: {:?}", tool, path);
      return Ok(path);
    }
  }

  // Fallback to the original resolution method
  resolve_ffmpeg_tool(tool)
}

fn resolve_ffmpeg_tool(tool: &str) -> Result<PathBuf> {
  // First, try to use bundled ffmpeg from resources directory
  if let Ok(resource_dir) = env::current_exe() {
    let exe_dir = resource_dir.parent().unwrap();

    // Try various locations where resources might be
    let bundled_locations = vec![
      exe_dir.join("../Resources").join(tool), // macOS app bundle
      exe_dir.join("resources").join(tool),     // Windows/Linux bundle
      exe_dir.join(tool),                       // Same directory as executable
    ];

    for bundled_path in bundled_locations {
      if bundled_path.exists() {
        eprintln!("[SegmentFlow] Using bundled {} at: {:?}", tool, bundled_path);
        return Ok(bundled_path);
      }
    }
  }

  // For development mode, check src-tauri/resources directory
  if cfg!(debug_assertions) {
    let dev_path = PathBuf::from("src-tauri/resources").join(tool);
    if dev_path.exists() {
      eprintln!("[SegmentFlow] Using development {} at: {:?}", tool, dev_path);
      return Ok(dev_path);
    }
  }

  // Fallback to system ffmpeg
  if let Ok(path) = which(tool) {
    eprintln!("[SegmentFlow] Using system {} at: {:?}", tool, path);
    return Ok(path);
  }

  if let Some(path) = common_ffmpeg_locations()
    .iter()
    .map(|dir| Path::new(dir).join(tool))
    .find(|candidate| candidate.exists())
  {
    eprintln!("[SegmentFlow] Using {} from common location: {:?}", tool, path);
    return Ok(path);
  }

  // Only try to install if we can't find bundled or system ffmpeg
  if which("brew").is_ok() {
    eprintln!("[SegmentFlow] Attempting to install ffmpeg via Homebrew...");
    install_ffmpeg_via_brew()?;

    if let Ok(path) = which(tool) {
      return Ok(path);
    }

    if let Some(path) = common_ffmpeg_locations()
      .iter()
      .map(|dir| Path::new(dir).join(tool))
      .find(|candidate| candidate.exists())
    {
      return Ok(path);
    }
  }

  Err(anyhow!(
    "{tool} not found. The bundled version could not be located and no system installation was found."
  ))
}

fn common_ffmpeg_locations() -> Vec<&'static str> {
  vec![
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/usr/bin",
    "/bin",
  ]
}

fn install_ffmpeg_via_brew() -> Result<()> {
  if which("brew").is_err() {
    return Err(anyhow!(
      "ffmpeg/ffprobe not found on PATH and Homebrew is not installed. Install Homebrew from https://brew.sh and run `brew install ffmpeg`, then restart SegmentFlow."
    ));
  }

  let status = Command::new("brew")
    .args(["install", "ffmpeg"])
    .status()
    .context("running `brew install ffmpeg`")?;

  if !status.success() {
    return Err(anyhow!(
      "Homebrew failed to install ffmpeg (exit code {:?}). Please run `brew install ffmpeg` manually and restart SegmentFlow.",
      status.code()
    ));
  }

  Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum SubtitleFormat {
  Srt,
  Vtt,
}

#[derive(Debug, Clone)]
struct SubtitleEntry {
  start_ms: u64,
  end_ms: u64,
  content: String,
  cue_id: Option<String>,      // WebVTT cue identifier
  cue_settings: Option<String>, // WebVTT cue settings (position, align, line, size, etc.)
}

fn parse_srt(body: &str) -> Result<Vec<SubtitleEntry>> {
  let normalized = body.replace("\r\n", "\n");
  let mut entries = Vec::new();

  for block in normalized.split("\n\n") {
    let trimmed = block.trim();
    if trimmed.is_empty() {
      continue;
    }

    let mut lines = trimmed.lines();
    let first = lines.next().unwrap();
    let (time_line, text_iter): (&str, Vec<&str>) = if first.contains("-->") {
      (first, lines.collect())
    } else {
      let Some(second) = lines.next() else {
        continue;
      };
      (second, lines.collect())
    };

    let (start_ms, end_ms) = parse_time_range(time_line)?;
    let content = text_iter.join("\n");
    entries.push(SubtitleEntry {
      start_ms,
      end_ms,
      content,
      cue_id: None,
      cue_settings: None,
    });
  }

  Ok(entries)
}

fn parse_vtt(body: &str) -> Result<Vec<SubtitleEntry>> {
  let normalized = body.replace("\r\n", "\n");

  // Check for WEBVTT header
  if !normalized.trim_start().starts_with("WEBVTT") {
    return Err(anyhow!("Invalid WebVTT file: missing WEBVTT header"));
  }

  let mut entries = Vec::new();
  let mut lines = normalized.lines().skip_while(|line| !line.is_empty());

  // Skip WEBVTT header line
  if lines.next().is_some() {
    // Process cues
    let mut current_cue_id: Option<String> = None;
    let mut in_cue = false;
    let mut cue_lines = Vec::new();

    for line in lines {
      let trimmed = line.trim();

      // Skip NOTE blocks
      if trimmed.starts_with("NOTE") {
        continue;
      }

      // Skip STYLE and REGION blocks (we'll preserve cue-level styles only)
      if trimmed.starts_with("STYLE") || trimmed.starts_with("REGION") {
        continue;
      }

      // Empty line marks end of cue
      if trimmed.is_empty() {
        if in_cue && !cue_lines.is_empty() {
          if let Some(entry) = parse_vtt_cue(&cue_lines, current_cue_id.take())? {
            entries.push(entry);
          }
          cue_lines.clear();
          in_cue = false;
        }
        current_cue_id = None;
        continue;
      }

      // Check if this is a timestamp line
      if trimmed.contains("-->") {
        in_cue = true;
        cue_lines.push(trimmed.to_string());
      } else if in_cue {
        // This is cue text
        cue_lines.push(trimmed.to_string());
      } else {
        // This might be a cue identifier
        current_cue_id = Some(trimmed.to_string());
      }
    }

    // Process last cue if exists
    if in_cue && !cue_lines.is_empty() {
      if let Some(entry) = parse_vtt_cue(&cue_lines, current_cue_id)? {
        entries.push(entry);
      }
    }
  }

  Ok(entries)
}

fn parse_vtt_cue(lines: &[String], cue_id: Option<String>) -> Result<Option<SubtitleEntry>> {
  if lines.is_empty() {
    return Ok(None);
  }

  // First line should be timestamp with optional cue settings
  let timing_line = &lines[0];
  let (timing_part, cue_settings) = if let Some(arrow_pos) = timing_line.find("-->") {
    // Split by arrow
    let after_arrow = &timing_line[arrow_pos + 3..].trim_start();

    // Find where end timestamp ends (first space after timestamp)
    let end_timestamp_end = after_arrow
      .find(|c: char| c.is_whitespace())
      .unwrap_or(after_arrow.len());

    // Extract timing part: "start --> end"
    let timing = format!(
      "{} --> {}",
      timing_line[..arrow_pos].trim(),
      &after_arrow[..end_timestamp_end].trim()
    );

    // Extract cue settings (everything after end timestamp)
    let settings = after_arrow[end_timestamp_end..].trim();

    (timing, if settings.is_empty() { None } else { Some(settings.to_string()) })
  } else {
    return Ok(None);
  };

  let (start_ms, end_ms) = parse_vtt_time_range(&timing_part)?;

  // Remaining lines are the cue text
  let content = lines[1..].join("\n");

  Ok(Some(SubtitleEntry {
    start_ms,
    end_ms,
    content,
    cue_id,
    cue_settings,
  }))
}

fn parse_vtt_time_range(line: &str) -> Result<(u64, u64)> {
  let parts: Vec<&str> = line.split("-->").map(|s| s.trim()).collect();
  if parts.len() != 2 {
    return Err(anyhow!("Invalid time range in WebVTT (expected 'start --> end'): {line}"));
  }
  let start = parse_vtt_timestamp(parts[0])
    .with_context(|| format!("parsing start timestamp in line: {line}"))?;
  let end = parse_vtt_timestamp(parts[1])
    .with_context(|| format!("parsing end timestamp in line: {line}"))?;
  Ok((start, end))
}

fn parse_vtt_timestamp(raw: &str) -> Result<u64> {
  let trimmed = raw.trim();

  // Check for empty timestamp
  if trimmed.is_empty() {
    return Err(anyhow!("Empty WebVTT timestamp"));
  }

  // WebVTT format: HH:MM:SS.mmm or MM:SS.mmm
  let (time_part, fractional) = trimmed
    .split_once('.')
    .unwrap_or((trimmed, "0"));

  let time_parts: Vec<&str> = time_part.split(':').collect();

  // Validate all parts are non-empty
  for part in &time_parts {
    if part.trim().is_empty() {
      return Err(anyhow!("Invalid WebVTT timestamp format (empty component): {raw}"));
    }
  }

  let (hours, minutes, seconds) = match time_parts.len() {
    3 => {
      // HH:MM:SS format
      let h: u64 = time_parts[0].parse()
        .with_context(|| format!("parsing hours in timestamp: {raw}"))?;
      let m: u64 = time_parts[1].parse()
        .with_context(|| format!("parsing minutes in timestamp: {raw}"))?;
      let s: u64 = time_parts[2].parse()
        .with_context(|| format!("parsing seconds in timestamp: {raw}"))?;
      (h, m, s)
    }
    2 => {
      // MM:SS format (no hours)
      let m: u64 = time_parts[0].parse()
        .with_context(|| format!("parsing minutes in timestamp: {raw}"))?;
      let s: u64 = time_parts[1].parse()
        .with_context(|| format!("parsing seconds in timestamp: {raw}"))?;
      (0, m, s)
    }
    _ => {
      return Err(anyhow!("Invalid WebVTT timestamp format (expected HH:MM:SS or MM:SS): {raw}"));
    }
  };

  let millis: u64 = format!("{fractional:0<3}")
    .chars()
    .take(3)
    .collect::<String>()
    .parse()
    .unwrap_or(0);

  let total_ms = ((hours * 60 + minutes) * 60 + seconds) * 1000 + millis;
  Ok(total_ms)
}

fn parse_time_range(line: &str) -> Result<(u64, u64)> {
  let parts: Vec<&str> = line.split("-->").collect();
  if parts.len() != 2 {
    return Err(anyhow!("Invalid time range in subtitle: {line}"));
  }
  let start = parse_timestamp(parts[0].trim())?;
  let end = parse_timestamp(parts[1].trim())?;
  Ok((start, end))
}

fn parse_timestamp(raw: &str) -> Result<u64> {
  let trimmed = raw.trim();
  let (time_part, fractional) = trimmed
    .split_once(',')
    .or_else(|| trimmed.split_once('.'))
    .unwrap_or((trimmed, "0"));
  let mut time_parts = time_part.split(':');
  let hours: u64 = time_parts
    .next()
    .ok_or_else(|| anyhow!("Invalid timestamp: {raw}"))?
    .parse()
    .context("hours")?;
  let minutes: u64 = time_parts
    .next()
    .ok_or_else(|| anyhow!("Invalid timestamp: {raw}"))?
    .parse()
    .context("minutes")?;
  let seconds: u64 = time_parts
    .next()
    .ok_or_else(|| anyhow!("Invalid timestamp: {raw}"))?
    .parse()
    .context("seconds")?;
  let millis: u64 = format!("{fractional:0<3}")
    .chars()
    .take(3)
    .collect::<String>()
    .parse()
    .unwrap_or(0);

  let total_ms = ((hours * 60 + minutes) * 60 + seconds) * 1000 + millis;
  Ok(total_ms)
}

/// Extracts subtitles that overlap with the given time range [start_ms, end_ms).
///
/// This function handles boundary-crossing subtitles correctly by including any subtitle
/// that has ANY overlap with the target range, regardless of where it started.
///
/// Example:
/// - Segment range: [10000ms, 20000ms)
/// - Subtitle A: 8000-12000ms → Included as 0-2000ms (clipped and normalized)
/// - Subtitle B: 15000-25000ms → Included as 5000-10000ms (clipped and normalized)
/// - Subtitle C: 5000-8000ms → Excluded (no overlap)
///
/// This ensures that when split videos are played sequentially, viewers see all
/// subtitles that should appear during each segment, even if they started in a
/// previous segment.
fn slice_subtitles(entries: &[SubtitleEntry], start_ms: u64, end_ms: u64) -> Vec<SubtitleEntry> {
  let mut result = Vec::new();
  for entry in entries {
    // Skip entries completely outside the range
    if entry.end_ms <= start_ms || entry.start_ms >= end_ms {
      continue;
    }

    // Clip the subtitle to the segment boundaries
    let clipped_start = entry.start_ms.max(start_ms);
    let clipped_end = entry.end_ms.min(end_ms);

    // Skip if clipping resulted in an invalid range
    if clipped_end <= clipped_start {
      continue;
    }

    // Add the subtitle with timestamps normalized to segment start (0ms)
    result.push(SubtitleEntry {
      start_ms: clipped_start - start_ms,
      end_ms: clipped_end - start_ms,
      content: entry.content.clone(),
      cue_id: entry.cue_id.clone(),
      cue_settings: entry.cue_settings.clone(),
    });
  }
  result
}

/// Writes subtitle entries to an SRT file.
///
/// **Note on WebVTT → SRT conversion:**
/// When converting from WebVTT to SRT, the following metadata is lost:
/// - Cue IDs (stored in `cue_id` field)
/// - Cue settings (position, align, line, size, etc. stored in `cue_settings`)
///
/// This is a limitation of the SRT format, which only supports:
/// - Sequence numbers (auto-generated: 1, 2, 3...)
/// - Timestamps (HH:MM:SS,mmm format with comma separator)
/// - Plain text content
///
/// The subtitle timing and text content are preserved accurately.
fn write_srt(path: &Path, entries: &[SubtitleEntry]) -> Result<()> {
  let mut file = File::create(path)
    .with_context(|| format!("creating subtitle file {}", path.display()))?;

  for (idx, entry) in entries.iter().enumerate() {
    writeln!(file, "{}", idx + 1).context("writing subtitle index")?;
    writeln!(
      file,
      "{} --> {}",
      format_timestamp(entry.start_ms),
      format_timestamp(entry.end_ms)
    )
    .context("writing subtitle time range")?;
    writeln!(file, "{}", entry.content).context("writing subtitle text")?;
    writeln!(file).ok();
  }

  Ok(())
}

fn format_timestamp(ms: u64) -> String {
  let hours = ms / 3_600_000;
  let minutes = (ms % 3_600_000) / 60_000;
  let seconds = (ms % 60_000) / 1000;
  let millis = ms % 1000;
  format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

fn write_vtt(path: &Path, entries: &[SubtitleEntry]) -> Result<()> {
  let mut file = File::create(path)
    .with_context(|| format!("creating WebVTT file {}", path.display()))?;

  // Write WEBVTT header
  writeln!(file, "WEBVTT").context("writing WEBVTT header")?;
  writeln!(file).ok();

  for entry in entries {
    // Write cue identifier if present
    if let Some(cue_id) = &entry.cue_id {
      writeln!(file, "{}", cue_id).context("writing cue identifier")?;
    }

    // Write timestamp with optional cue settings
    if let Some(settings) = &entry.cue_settings {
      writeln!(
        file,
        "{} --> {} {}",
        format_vtt_timestamp(entry.start_ms),
        format_vtt_timestamp(entry.end_ms),
        settings
      )
      .context("writing cue timing with settings")?;
    } else {
      writeln!(
        file,
        "{} --> {}",
        format_vtt_timestamp(entry.start_ms),
        format_vtt_timestamp(entry.end_ms)
      )
      .context("writing cue timing")?;
    }

    // Write cue text
    writeln!(file, "{}", entry.content).context("writing cue text")?;
    writeln!(file).ok();
  }

  Ok(())
}

fn format_vtt_timestamp(ms: u64) -> String {
  let hours = ms / 3_600_000;
  let minutes = (ms % 3_600_000) / 60_000;
  let seconds = (ms % 60_000) / 1000;
  let millis = ms % 1000;
  format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

/// Detect subtitle format from file path
fn detect_subtitle_format_from_path(path: &Path) -> Result<SubtitleFormat> {
  let extension = path
    .extension()
    .and_then(|ext| ext.to_str())
    .ok_or_else(|| anyhow!("No file extension found"))?
    .to_lowercase();

  match extension.as_str() {
    "srt" => Ok(SubtitleFormat::Srt),
    "vtt" => Ok(SubtitleFormat::Vtt),
    _ => Err(anyhow!("Unsupported subtitle format: {}", extension)),
  }
}

/// Detect subtitle format from file content
fn detect_subtitle_format_from_content(body: &str) -> SubtitleFormat {
  if body.trim_start().starts_with("WEBVTT") {
    SubtitleFormat::Vtt
  } else {
    SubtitleFormat::Srt
  }
}

/// Parse subtitle file with automatic format detection
fn parse_subtitle(body: &str, format: SubtitleFormat) -> Result<Vec<SubtitleEntry>> {
  match format {
    SubtitleFormat::Srt => parse_srt(body),
    SubtitleFormat::Vtt => parse_vtt(body),
  }
}

/// Write subtitle file in specified format
fn write_subtitle(path: &Path, entries: &[SubtitleEntry], format: SubtitleFormat) -> Result<()> {
  match format {
    SubtitleFormat::Srt => write_srt(path, entries),
    SubtitleFormat::Vtt => write_vtt(path, entries),
  }
}

fn merge_subtitles_internal(
  segment_records: &[SegmentRecord],
  output_path: &Path,
  output_format: SubtitleFormat,
) -> Result<()> {
  let mut all_entries = Vec::new();
  let mut cumulative_offset_ms: u64 = 0;

  for record in segment_records {
    if let Some(subtitle_path) = &record.subtitle_path {
      let path = Path::new(subtitle_path);
      if !path.exists() {
        eprintln!(
          "[SegmentFlow] Subtitle file not found for segment {}: {}",
          record.index, subtitle_path
        );
        cumulative_offset_ms += record.duration_ms;
        continue;
      }

      match fs::read_to_string(path) {
        Ok(subtitle_body) => {
          // Detect format from file extension or content
          let format = detect_subtitle_format_from_path(path)
            .unwrap_or_else(|_| detect_subtitle_format_from_content(&subtitle_body));

          match parse_subtitle(&subtitle_body, format) {
            Ok(entries) => {
              let entry_count = entries.len();
              for entry in entries {
                all_entries.push(SubtitleEntry {
                  start_ms: entry.start_ms + cumulative_offset_ms,
                  end_ms: entry.end_ms + cumulative_offset_ms,
                  content: entry.content,
                  cue_id: entry.cue_id,
                  cue_settings: entry.cue_settings,
                });
              }
              eprintln!(
                "[SegmentFlow] Merged {} subtitle entries from segment {} with offset {}ms",
                entry_count,
                record.index,
                cumulative_offset_ms
              );
            }
            Err(e) => {
              eprintln!(
                "[SegmentFlow] Failed to parse subtitle for segment {}: {}",
                record.index, e
              );
            }
          }
        }
        Err(e) => {
          eprintln!(
            "[SegmentFlow] Failed to read subtitle file for segment {}: {}",
            record.index, e
          );
        }
      }
    } else {
      eprintln!(
        "[SegmentFlow] No subtitle path for segment {}, skipping",
        record.index
      );
    }

    cumulative_offset_ms += record.duration_ms;
  }

  if all_entries.is_empty() {
    return Err(anyhow!("No subtitle entries to merge"));
  }

  write_subtitle(output_path, &all_entries, output_format).context("writing merged subtitle file")?;
  eprintln!(
    "[SegmentFlow] Successfully merged {} subtitle entries to {:?}",
    all_entries.len(),
    output_path
  );

  Ok(())
}

fn main() {
  if let Err(err) = tauri::Builder::default()
    .invoke_handler(tauri::generate_handler![
      probe_video_duration,
      merge_videos,
      list_sessions,
      split_video,
      export_session,
      import_session
    ])
    .run(tauri::generate_context!())
  {
    eprintln!("Tauri runtime error: {err:?}");
  }
}
