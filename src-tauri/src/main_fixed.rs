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
use tauri::{AppHandle, Manager};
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
}

#[derive(Debug, Deserialize)]
struct MergeRequest {
  items: Vec<MergeItem>,
  output_path: String,
}

#[derive(Debug, Serialize)]
struct MergeResponse {
  session: MergeSession,
  metadata_path: String,
}

#[derive(Debug, Deserialize)]
struct SplitRequest {
  session_id: String,
  subtitle_path: String,
  output_dir: String,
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
  probe_duration_with_handle(Path::new(&path), &app).map_err(display_error)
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

// Helper function to resolve ffmpeg/ffprobe path using Tauri's resource resolver
fn resolve_ffmpeg_tool_with_app(tool: &str, app: &AppHandle) -> Result<PathBuf> {
  // First, try Tauri's resource resolver
  let resource_path = app
    .path_resolver()
    .resolve_resource(format!("resources/{}", tool));

  if let Some(path) = resource_path {
    if path.exists() {
      eprintln!("[VideoMixer] Using bundled {} from Tauri resources: {:?}", tool, path);
      return Ok(path);
    }
  }

  // Fallback to the original resolution method
  resolve_ffmpeg_tool(tool)
}

fn resolve_ffmpeg_tool(tool: &str) -> Result<PathBuf> {
  // Try to use bundled ffmpeg from resources directory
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
        eprintln!("[VideoMixer] Using bundled {} at: {:?}", tool, bundled_path);
        return Ok(bundled_path);
      }
    }
  }

  // For development mode, check src-tauri/resources directory
  if cfg!(debug_assertions) {
    let dev_path = PathBuf::from("src-tauri/resources").join(tool);
    if dev_path.exists() {
      eprintln!("[VideoMixer] Using development {} at: {:?}", tool, dev_path);
      return Ok(dev_path);
    }
  }

  // Fallback to system ffmpeg
  if let Ok(path) = which(tool) {
    eprintln!("[VideoMixer] Using system {} at: {:?}", tool, path);
    return Ok(path);
  }

  if let Some(path) = common_ffmpeg_locations()
    .iter()
    .map(|dir| Path::new(dir).join(tool))
    .find(|candidate| candidate.exists())
  {
    eprintln!("[VideoMixer] Using {} from common location: {:?}", tool, path);
    return Ok(path);
  }

  // Only try to install if we can't find bundled or system ffmpeg
  if which("brew").is_ok() {
    eprintln!("[VideoMixer] Attempting to install ffmpeg via Homebrew...");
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

// Add app handle parameter to run_command
fn run_command_with_app(binary: &str, args: &[String], app: &AppHandle) -> Result<CommandOutput> {
  let mut command = match binary {
    "ffmpeg" | "ffprobe" => {
      let resolved = resolve_ffmpeg_tool_with_app(binary, app)?;
      Command::new(resolved)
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
      Command::new(resolved)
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

struct CommandOutput {
  stdout: Vec<u8>,
}

// The rest of your functions remain the same, but update the ones that need app handle
fn probe_duration_with_handle(path: &Path, app: &AppHandle) -> Result<f64> {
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
  let trimmed = stdout.trim();

  if trimmed.is_empty() {
    return Err(anyhow!("ffprobe returned no duration for {:?}", path));
  }

  let duration: f64 = trimmed
    .parse()
    .with_context(|| format!("Failed to parse duration from ffprobe output: {trimmed}"))?;

  Ok(duration)
}

// Update merge_videos_internal to use app handle for running ffmpeg
fn merge_videos_internal(app: &AppHandle, request: MergeRequest) -> Result<MergeResponse> {
  // ... (keep existing validation and preparation code)

  // When running ffmpeg command, use the app handle version
  // Find and replace the run_command calls with run_command_with_app

  // This is a placeholder - copy the rest of your merge_videos_internal function here
  // and update the run_command calls to use run_command_with_app

  // The rest of the original implementation stays the same...
  todo!("Copy the rest of merge_videos_internal implementation here")
}

// Keep all other functions as they are...
// (metadata_dir, sessions_store_path, read_sessions, write_sessions,
//  infer_session_name, export_session_internal, import_session_internal,
//  escape_concat_path, split_video_internal, parse_srt, parse_time_range,
//  parse_timestamp, format_timestamp, common_ffmpeg_locations,
//  install_ffmpeg_via_brew)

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