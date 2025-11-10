import { useEffect, useMemo, useRef, useState } from 'react';
import { open as dialogOpen, save as dialogSave } from '@tauri-apps/api/dialog';
import { open as shellOpen } from '@tauri-apps/api/shell';
import { downloadDir } from '@tauri-apps/api/path';
import { invoke } from '@tauri-apps/api/tauri';
import { exists } from '@tauri-apps/api/fs';
import { Tabs, TabsContent, TabsList, TabsTrigger } from './components/ui/tabs';
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from './components/ui/card';
import { Button } from './components/ui/button';
import { Input } from './components/ui/input';
import { Textarea } from './components/ui/textarea';
import { ScrollArea } from './components/ui/scroll-area';
import { Badge } from './components/ui/badge';
import { Label } from './components/ui/label';
import naturalCompare from 'natural-compare-lite';
import dayjs from 'dayjs';
import { v4 as uuidv4 } from 'uuid';

const videoFilters = [
  { name: 'Video Files', extensions: ['mp4', 'mov', 'mkv', 'avi', 'm4v'] },
];
const subtitleFilters = [{ name: 'Subtitle Files', extensions: ['srt', 'vtt'] }];
const sessionFileFilters = [{ name: 'SegmentFlow Session', extensions: ['txt'] }];

type SegmentRecord = {
  index: number;
  source_path: string;
  source_name: string;
  source_stem: string;
  source_extension: string;
  duration_ms: number;
  label?: string | null;
  subtitle_path?: string | null;
};

type MergeSession = {
  session_id: string;
  created_at: string;
  output_path?: string | null;
  session_name: string;
  items: SegmentRecord[];
};

type MergeResponse = {
  session: MergeSession;
  metadata_path: string;
  merged_subtitle_path?: string | null;
};

type SplitOutput = {
  index: number;
  label?: string | null;
  subtitle_path: string;
  duration_ms: number;
};

type SplitResponse = {
  outputs: SplitOutput[];
};

type VideoItem = {
  id: string;
  path: string;
  name: string;
  suffixValue?: number | null;
  durationSeconds?: number | null;
  label: string;
  subtitle_path?: string | null;
};

type MessageState = {
  type: 'success' | 'error' | 'info';
  title: string;
  description?: string;
};

const numericSuffix = (value: string) => {
  const match = value.match(/(\d+)(?!.*\d)/);
  if (!match) return null;
  return Number.parseInt(match[1], 10);
};

const sortVideoItems = (items: VideoItem[]) => {
  return [...items].sort((a, b) => {
    const suffixA = a.suffixValue;
    const suffixB = b.suffixValue;
    if (typeof suffixA === 'number' && typeof suffixB === 'number' && suffixA !== suffixB) {
      return suffixA - suffixB;
    }
    return naturalCompare(a.name, b.name);
  });
};

type SubtitleItem = {
  path: string;
  name: string;
  stem: string;
  suffixValue: number | null;
};

const sortSubtitleFiles = (paths: string[]): SubtitleItem[] => {
  const items: SubtitleItem[] = paths.map((path) => {
    const name = basename(path);
    const stem = name.replace(/\.(srt|vtt)$/i, '');
    return {
      path,
      name,
      stem,
      suffixValue: numericSuffix(stem),
    };
  });

  return [...items].sort((a, b) => {
    const suffixA = a.suffixValue;
    const suffixB = b.suffixValue;
    if (typeof suffixA === 'number' && typeof suffixB === 'number' && suffixA !== suffixB) {
      return suffixA - suffixB;
    }
    return naturalCompare(a.name, b.name);
  });
};

type MatchResult = {
  matched: number;
  unmatched: number;
  total: number;
};

const getFileExtension = (path: string): string => {
  const lastDot = path.lastIndexOf('.');
  if (lastDot === -1) return '';
  return path.substring(lastDot + 1).toLowerCase();
};

const isVideoFile = (path: string): boolean => {
  const ext = getFileExtension(path);
  return ['mp4', 'mov', 'mkv', 'avi', 'm4v'].includes(ext);
};

const isSubtitleFile = (path: string): boolean => {
  const ext = getFileExtension(path);
  return ext === 'srt' || ext === 'vtt';
};

const classifyFiles = (paths: string[]) => {
  const videos: string[] = [];
  const subtitles: string[] = [];
  const unknown: string[] = [];

  paths.forEach((path) => {
    if (isVideoFile(path)) {
      videos.push(path);
    } else if (isSubtitleFile(path)) {
      subtitles.push(path);
    } else {
      unknown.push(path);
    }
  });

  return { videos, subtitles, unknown };
};

const matchSubtitlesToVideos = (videos: VideoItem[], subtitles: SubtitleItem[]): MatchResult => {
  const usedSubtitleIndices = new Set<number>();
  let matched = 0;

  // Strategy 1: 파일명 stem 기반 정확 매칭
  videos.forEach((video, videoIndex) => {
    const videoStem = video.name.replace(/\.(mp4|mov|mkv|avi|m4v)$/i, '');

    const matchingSubIndex = subtitles.findIndex((sub, subIndex) => {
      if (usedSubtitleIndices.has(subIndex)) return false;
      return sub.stem === videoStem || sub.stem.toLowerCase() === videoStem.toLowerCase();
    });

    if (matchingSubIndex !== -1) {
      video.subtitle_path = subtitles[matchingSubIndex].path;
      usedSubtitleIndices.add(matchingSubIndex);
      matched++;
    }
  });

  // Strategy 2: 인덱스 기반 매칭 (stem 매칭 실패한 경우)
  let subtitleIndex = 0;
  videos.forEach((video) => {
    if (!video.subtitle_path) {
      // 아직 매칭 안 된 영상
      while (subtitleIndex < subtitles.length && usedSubtitleIndices.has(subtitleIndex)) {
        subtitleIndex++;
      }
      if (subtitleIndex < subtitles.length) {
        video.subtitle_path = subtitles[subtitleIndex].path;
        usedSubtitleIndices.add(subtitleIndex);
        matched++;
        subtitleIndex++;
      }
    }
  });

  const unmatched = videos.filter((v) => !v.subtitle_path).length;

  return {
    matched,
    unmatched,
    total: videos.length,
  };
};

const humanizeDuration = (seconds?: number | null) => {
  if (seconds == null || Number.isNaN(seconds)) return '—';
  const totalSeconds = Math.round(seconds);
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  if (hours > 0) {
    return `${hours}h ${remMins}m ${secs}s`;
  }
  if (mins > 0) {
    return `${mins}m ${secs}s`;
  }
  return `${secs}s`;
};

const humanizeMilliseconds = (ms: number) => humanizeDuration(ms / 1000);

const basename = (path: string) => path.split(/[/\\]/).pop() ?? path;
const dirname = (path: string) => {
  const lastForward = path.lastIndexOf('/');
  const lastBackward = path.lastIndexOf('\\');
  const index = Math.max(lastForward, lastBackward);
  if (index <= 0) {
    return '';
  }
  return path.slice(0, index);
};

const joinPaths = (directory: string, file: string) => {
  if (!directory) return file;
  if (directory.endsWith('/') || directory.endsWith('\\')) {
    return `${directory}${file}`;
  }
  return `${directory}/${file}`;
};

const sanitizeFileName = (value: string) => {
  const cleaned = value.replace(/[\\/:*?"<>|]/g, '_').trim();
  return cleaned.length > 0 ? cleaned : 'session';
};

const replaceExtension = (filename: string, newExtension: string) => {
  const lastDot = filename.lastIndexOf('.');
  if (lastDot > 0) {
    return `${filename.substring(0, lastDot)}.${newExtension}`;
  }
  return `${filename}.${newExtension}`;
};

const findMatchingSubtitle = async (videoPath: string): Promise<string | null> => {
  // Replace video extension with .srt
  const subtitlePath = replaceExtension(videoPath, 'srt');

  try {
    const fileExists = await exists(subtitlePath);
    if (fileExists) {
      return subtitlePath;
    }
  } catch (error) {
    console.warn('Failed to check subtitle file existence:', error);
  }

  return null;
};

const buildExportDefaultPath = async (session: MergeSession) => {
  const fileName = sanitizeFileName(replaceExtension(session.session_name || 'session', 'txt'));
  if (session.output_path) {
    const parent = dirname(session.output_path);
    if (parent) {
      return joinPaths(parent, fileName);
    }
  }
  try {
    const downloads = await downloadDir();
    return joinPaths(downloads, fileName);
  } catch {
    return fileName;
  }
};

const initialSplitForm = {
  subtitle_path: '',
  output_dir: '',
};

function App() {
  const [videos, setVideos] = useState<VideoItem[]>([]);
  const [orderConfirmed, setOrderConfirmed] = useState(false);
  const [probing, setProbing] = useState(false);
  const [mergeStatus, setMergeStatus] = useState<MessageState | null>(null);
  const [isMerging, setIsMerging] = useState(false);
  const [isDragging, setIsDragging] = useState(false);

  // Column widths for resizable table
  const [columnWidths, setColumnWidths] = useState({
    index: 50,
    filename: 300,
    duration: 80,
    label: 150,
    subtitle: 200,
    controls: 80
  });

  const resizingColumn = useRef<string | null>(null);
  const startX = useRef<number>(0);
  const startWidth = useRef<number>(0);
  const previousWindowWidth = useRef<number>(typeof window !== 'undefined' ? window.innerWidth : 1024);

  const [sessions, setSessions] = useState<MergeSession[]>([]);
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  type SplitFormState = typeof initialSplitForm;
  const [splitForm, setSplitForm] = useState<SplitFormState>(initialSplitForm);
  const [splitStatus, setSplitStatus] = useState<MessageState | null>(null);
  const [splitResult, setSplitResult] = useState<SplitOutput[]>([]);
  const [isSplitting, setIsSplitting] = useState(false);

  // Subtitle format selection
  const [mergeSubtitleFormat, setMergeSubtitleFormat] = useState<'srt' | 'vtt' | 'auto'>('auto');
  const [splitSubtitleFormat, setSplitSubtitleFormat] = useState<'srt' | 'vtt' | 'auto'>('auto');

  useEffect(() => {
    loadSessions();
  }, []);

  // Window resize listener for responsive column widths
  useEffect(() => {
    const handleWindowResize = () => {
      const currentWidth = window.innerWidth;
      const previousWidth = previousWindowWidth.current;

      // Only scale if window width changed significantly (more than 50px)
      if (Math.abs(currentWidth - previousWidth) > 50) {
        const scaleFactor = currentWidth / previousWidth;

        setColumnWidths(prev => ({
          index: Math.max(50, Math.round(prev.index * scaleFactor)),
          filename: Math.max(50, Math.round(prev.filename * scaleFactor)),
          duration: Math.max(50, Math.round(prev.duration * scaleFactor)),
          label: Math.max(50, Math.round(prev.label * scaleFactor)),
          subtitle: Math.max(50, Math.round(prev.subtitle * scaleFactor)),
          controls: Math.max(50, Math.round(prev.controls * scaleFactor))
        }));

        previousWindowWidth.current = currentWidth;
      }
    };

    window.addEventListener('resize', handleWindowResize);

    return () => {
      window.removeEventListener('resize', handleWindowResize);
    };
  }, []);

  useEffect(() => {
    const setupFileDropListener = async () => {
      const { listen } = await import('@tauri-apps/api/event');

      const unlistenHover = await listen('tauri://file-drop-hover', () => {
        setIsDragging(true);
      });

      const unlistenCancel = await listen('tauri://file-drop-cancelled', () => {
        setIsDragging(false);
      });

      const unlistenDrop = await listen<string[]>('tauri://file-drop', async (event) => {
        setIsDragging(false);

        const paths = event.payload;
        const { videos: videoPaths, subtitles: subtitlePaths, unknown } = classifyFiles(paths);

        if (unknown.length > 0) {
          setMergeStatus({
            type: 'error',
            title: '지원하지 않는 파일 형식',
            description: `다음 파일은 처리할 수 없습니다:\n${unknown.map((p) => basename(p)).join('\n')}`,
          });
        }

        if (videoPaths.length > 0) {
          await processVideoPaths(videoPaths);
        }

        if (subtitlePaths.length > 0) {
          processSubtitlePaths(subtitlePaths);
        }
      });

      return () => {
        unlistenHover();
        unlistenCancel();
        unlistenDrop();
      };
    };

    let cleanup: (() => void) | null = null;
    setupFileDropListener().then((fn) => {
      cleanup = fn;
    });

    return () => {
      if (cleanup) cleanup();
    };
  }, [videos]);

  const activeSession = useMemo(
    () => sessions.find((session) => session.session_id === activeSessionId) ?? null,
    [sessions, activeSessionId],
  );

  const loadSessions = async () => {
    try {
      const data = await invoke<MergeSession[]>('list_sessions');
      const sorted = [...data].sort((a, b) => (a.created_at > b.created_at ? -1 : 1));
      setSessions(sorted);
      if (!activeSessionId && sorted.length > 0) {
        setActiveSessionId(sorted[0].session_id);
      } else if (activeSessionId && !sorted.some((session) => session.session_id === activeSessionId) && sorted.length > 0) {
        setActiveSessionId(sorted[0].session_id);
      }
    } catch (error) {
      console.error('Failed to load sessions', error);
    }
  };

  const processVideoPaths = async (paths: string[]) => {
    setMergeStatus(null);

    const initialItems: VideoItem[] = paths.map((path) => {
      const name = basename(path);
      return {
        id: uuidv4(),
        path,
        name,
        suffixValue: numericSuffix(name),
        durationSeconds: null,
        label: name,
        subtitle_path: null,
      };
    });

    const sorted = sortVideoItems(initialItems);
    setVideos(sorted);
    setOrderConfirmed(false);
    setProbing(true);

    const updated: VideoItem[] = [];
    for (const item of sorted) {
      try {
        const duration = await invoke<number>('probe_video_duration', { path: item.path });
        const subtitlePath = await findMatchingSubtitle(item.path);
        updated.push({
          ...item,
          durationSeconds: duration,
          subtitle_path: subtitlePath,
        });
      } catch (error) {
        console.warn('Failed to probe duration', error);
        updated.push({ ...item, durationSeconds: null });
      }
    }

    setVideos(updated);
    setProbing(false);
  };

  const handleSelectVideos = async () => {
    const selection = await dialogOpen({ multiple: true, filters: videoFilters });
    if (!selection) return;

    const paths = Array.isArray(selection) ? selection : [selection];
    await processVideoPaths(paths);
  };

  const handleSelectSubtitle = async (index: number) => {
    setMergeStatus(null);
    const selection = await dialogOpen({ filters: subtitleFilters });
    if (!selection) return;

    const subtitlePath = Array.isArray(selection) ? selection[0] : selection;
    setVideos((prev) => {
      const next = [...prev];
      next[index] = { ...next[index], subtitle_path: subtitlePath };
      return next;
    });
  };

  const handleRemoveSubtitle = (index: number) => {
    setMergeStatus(null);
    setVideos((prev) => {
      const next = [...prev];
      next[index] = { ...next[index], subtitle_path: null };
      return next;
    });
  };

  const processSubtitlePaths = (paths: string[]) => {
    if (videos.length === 0) {
      setMergeStatus({ type: 'error', title: '먼저 영상을 선택해주세요.' });
      return;
    }

    setMergeStatus(null);

    const sortedSubtitles = sortSubtitleFiles(paths);

    setVideos((prev) => {
      const videosCopy = prev.map((v) => ({ ...v }));
      const result = matchSubtitlesToVideos(videosCopy, sortedSubtitles);

      let message = `총 ${result.total}개 영상 중:\n`;
      message += `✅ ${result.matched}개 자막 매칭됨\n`;
      if (result.unmatched > 0) {
        message += `⚠️ ${result.unmatched}개 자막 없음 (개별 선택 필요)`;
      }

      setMergeStatus({
        type: result.matched > 0 ? 'success' : 'info',
        title: '자막 일괄 매칭 완료',
        description: message,
      });

      return videosCopy;
    });
  };

  const handleBulkSelectSubtitles = async () => {
    const selection = await dialogOpen({ multiple: true, filters: subtitleFilters });
    if (!selection) return;

    const paths = Array.isArray(selection) ? selection : [selection];
    if (paths.length === 0) return;

    processSubtitlePaths(paths);
  };

  const handleMove = (index: number, direction: 'up' | 'down') => {
    setMergeStatus(null);
    setOrderConfirmed(false);
    setVideos((prev) => {
      const next = [...prev];
      const target = direction === 'up' ? index - 1 : index + 1;
      if (target < 0 || target >= next.length) return prev;
      const [item] = next.splice(index, 1);
      next.splice(target, 0, item);
      return next;
    });
  };

  const handleLabelChange = (index: number, label: string) => {
    setMergeStatus(null);
    setOrderConfirmed(false);
    setVideos((prev) => {
      const next = [...prev];
      next[index] = { ...next[index], label };
      return next;
    });
  };

  const handleConfirmOrder = () => {
    if (videos.length === 0) return;
    setOrderConfirmed(true);
    setMergeStatus({ type: 'info', title: '정렬이 확정되었어요.' });
  };

  // Column resize handlers
  const handleResizeStart = (e: React.MouseEvent, column: string) => {
    e.preventDefault();
    resizingColumn.current = column;
    startX.current = e.clientX;
    startWidth.current = columnWidths[column as keyof typeof columnWidths];

    document.addEventListener('mousemove', handleResizeMove);
    document.addEventListener('mouseup', handleResizeEnd);
  };

  const handleResizeMove = (e: MouseEvent) => {
    if (!resizingColumn.current) return;

    const diff = e.clientX - startX.current;
    const newWidth = Math.max(50, startWidth.current + diff); // Minimum 50px

    setColumnWidths(prev => ({
      ...prev,
      [resizingColumn.current as string]: newWidth
    }));
  };

  const handleResizeEnd = () => {
    resizingColumn.current = null;
    document.removeEventListener('mousemove', handleResizeMove);
    document.removeEventListener('mouseup', handleResizeEnd);
  };

  const handleMerge = async () => {
    if (!orderConfirmed || videos.length === 0) return;

    const defaultName = videos[0]?.name ? `merged-${videos[0].name}` : 'merged-video.mp4';
    const outputPath = await dialogSave({
      filters: videoFilters,
      defaultPath: defaultName,
    });

    if (!outputPath) return;

    setIsMerging(true);
    setMergeStatus({ type: 'info', title: '영상을 합치는 중입니다...' });

    try {
      // Check if any video has a subtitle
      const hasSubtitles = videos.some((v) => v.subtitle_path);

      // Determine subtitle extension based on format selection
      let subtitleExtension = 'srt';
      if (mergeSubtitleFormat === 'vtt') {
        subtitleExtension = 'vtt';
      } else if (mergeSubtitleFormat === 'auto') {
        // Auto: detect from first subtitle file
        const firstSubtitle = videos.find((v) => v.subtitle_path)?.subtitle_path;
        if (firstSubtitle) {
          const ext = getFileExtension(firstSubtitle);
          subtitleExtension = ext === 'vtt' ? 'vtt' : 'srt';
        }
      }

      // Generate subtitle output path if subtitles exist
      const outputSubtitlePath = hasSubtitles ? replaceExtension(outputPath, subtitleExtension) : null;

      const request = {
        items: videos.map((video) => ({
          path: video.path,
          label: video.label || null,
          subtitle_path: video.subtitle_path || null,
        })),
        output_path: outputPath,
        output_subtitle_path: outputSubtitlePath,
        output_subtitle_format: mergeSubtitleFormat === 'auto' ? null : mergeSubtitleFormat,
      };

      const response = await invoke<MergeResponse>('merge_videos', { request });

      let description = `저장 위치: ${outputPath}\n세션 이름: ${response.session.session_name}\n세션 ID: ${response.session.session_id}`;
      if (response.merged_subtitle_path) {
        description += `\n자막 저장: ${response.merged_subtitle_path}`;
      }

      setMergeStatus({
        type: 'success',
        title: '영상 합치기 완료!',
        description,
      });
      await loadSessions();
    } catch (error) {
      console.error(error);
      setMergeStatus({
        type: 'error',
        title: '영상 합치기에 실패했어요.',
        description: String(error),
      });
    } finally {
      setIsMerging(false);
    }
  };

  const totalDuration = useMemo(() => {
    if (!videos.length) return null;
    const sum = videos.reduce((acc, item) => acc + (item.durationSeconds ?? 0), 0);
    return sum;
  }, [videos]);

  const handleSplitInput = <K extends keyof SplitFormState>(field: K, value: SplitFormState[K]) => {
    setSplitStatus(null);
    setSplitForm((prev) => ({ ...prev, [field]: value }));
  };

  const selectSubtitleFile = async () => {
    const selection = await dialogOpen({ filters: subtitleFilters });
    if (!selection) return;
    const pathValue = Array.isArray(selection) ? selection[0] : selection;
    handleSplitInput('subtitle_path', pathValue);
    const folder = dirname(pathValue);
    if (folder) {
      handleSplitInput('output_dir', folder);
    }
  };

  const selectOutputDir = async () => {
    const selection = await dialogOpen({ directory: true, multiple: false });
    if (!selection) return;
    handleSplitInput('output_dir', Array.isArray(selection) ? selection[0] : selection);
  };

  const handleSplit = async () => {
    if (!activeSession) {
      setSplitStatus({ type: 'error', title: '세션을 선택해주세요.' });
      return;
    }

    if (!splitForm.subtitle_path || !splitForm.output_dir) {
      setSplitStatus({ type: 'error', title: '모든 파일과 폴더를 선택해주세요.' });
      return;
    }

    setIsSplitting(true);
    setSplitStatus({ type: 'info', title: '분할 중입니다...' });
    setSplitResult([]);

    try {
      const request = {
        session_id: activeSession.session_id,
        subtitle_path: splitForm.subtitle_path,
        output_dir: splitForm.output_dir,
        output_subtitle_format: splitSubtitleFormat === 'auto' ? null : splitSubtitleFormat,
      };

      const response = await invoke<SplitResponse>('split_video', { request });
      setSplitResult(response.outputs);
      setSplitStatus({ type: 'success', title: '분할 완료!', description: `${response.outputs.length}개의 파일이 생성되었습니다.` });
    } catch (error) {
      console.error(error);
      setSplitStatus({
        type: 'error',
        title: '분할에 실패했어요.',
        description: String(error),
      });
    } finally {
      setIsSplitting(false);
    }
  };

  const handleImportSession = async () => {
    setSplitStatus(null);
    const selection = await dialogOpen({ filters: sessionFileFilters });
    if (!selection) return;
    const pathValue = Array.isArray(selection) ? selection[0] : selection;
    try {
      const imported = await invoke<MergeSession>('import_session', { sourcePath: pathValue });
      await loadSessions();
      setActiveSessionId(imported.session_id);
      setSplitForm({ ...initialSplitForm });
      setSplitResult([]);
      setSplitStatus({
        type: 'success',
        title: '세션을 불러왔어요.',
        description: imported.session_name,
      });
    } catch (error) {
      console.error(error);
      setSplitStatus({
        type: 'error',
        title: '세션 불러오기에 실패했어요.',
        description: String(error),
      });
    }
  };

  const handleExportSession = async () => {
    if (!activeSession) {
      setSplitStatus({ type: 'error', title: '내보낼 세션을 선택해주세요.' });
      return;
    }
    setSplitStatus(null);
    try {
      const defaultFullPath = await buildExportDefaultPath(activeSession);

      // dialogSave already returns a complete path with extension
      const chosenPath = await dialogSave({
        filters: sessionFileFilters,
        defaultPath: defaultFullPath
      });

      if (!chosenPath) {
        setSplitStatus({ type: 'info', title: '세션 내보내기를 취소했어요.' });
        return;
      }

      // Simply use the path returned by dialogSave
      const finalPath = chosenPath;
      console.log('[session-export] saving to:', finalPath);

      await invoke('export_session', {
        sessionId: activeSession.session_id,
        destinationPath: finalPath,
      });

      setSplitStatus({
        type: 'success',
        title: '세션을 저장했어요.',
        description: finalPath,
      });
    } catch (error) {
      console.error('[session-export] failed', error);
      setSplitStatus({
        type: 'error',
        title: '세션 저장에 실패했어요.',
        description: String(error),
      });
    }
  };

  const mergeDisabled = !orderConfirmed || videos.length === 0 || isMerging;

  return (
    <div className="mx-auto max-w-6xl space-y-6 p-8">
      {/* 드래그 중 전체 화면 오버레이 */}
      {isDragging && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
          <div className="rounded-lg border-4 border-dashed border-primary bg-background p-12 text-center">
            <div className="text-6xl mb-4">📁</div>
            <h3 className="text-2xl font-bold mb-2">파일을 여기에 드롭하세요</h3>
            <p className="text-muted-foreground">
              영상 파일(MP4, MOV, MKV, AVI, M4V)과 자막 파일(SRT, VTT)을 자동으로 인식합니다
            </p>
          </div>
        </div>
      )}

      <header className="flex flex-col gap-2">
        <h1 className="text-3xl font-semibold">SegmentFlow for macOS</h1>
        <p className="text-muted-foreground">
          여러 영상을 번호 기준으로 정렬하고 합친 뒤, 저장된 길이 정보로 다시 나누고 자막까지 맞춰주는 도구입니다.
        </p>
      </header>

      <Tabs defaultValue="merge" className="space-y-6">
        <TabsList>
          <TabsTrigger value="merge">영상 합치기</TabsTrigger>
          <TabsTrigger value="split">자막 분할</TabsTrigger>
        </TabsList>

        <TabsContent value="merge">
          <Card>
            <CardHeader>
              <CardTitle>영상 합치기</CardTitle>
              <CardDescription>
                파일명 뒤 숫자를 기준으로 정렬한 뒤 ffmpeg로 한 파일로 합칩니다. 정렬 순서를 꼭 확인하고 확정해주세요.
                <br />
                <span className="text-primary">💡 팁: 영상과 자막 파일을 드래그 앤 드롭으로 추가할 수 있습니다.</span>
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-6">
              <div className="flex flex-wrap gap-3">
                <Button onClick={handleSelectVideos} variant="secondary">
                  영상 선택하기
                </Button>
                <Button onClick={handleBulkSelectSubtitles} variant="secondary" disabled={videos.length === 0}>
                  자막 일괄 선택
                </Button>
                <Button
                  onClick={() => {
                    setVideos([]);
                    setOrderConfirmed(false);
                    setMergeStatus(null);
                  }}
                  variant="ghost"
                  disabled={!videos.length}
                >
                  초기화
                </Button>
                {videos.length > 0 && (
                  <Button variant="outline" onClick={handleConfirmOrder} disabled={orderConfirmed}>
                    정렬 확인 완료
                  </Button>
                )}
                {orderConfirmed && (
                  <Badge variant="secondary">정렬이 확정되었습니다</Badge>
                )}
              </div>

              <div className="rounded-lg border overflow-x-auto">
                <ScrollArea className="h-[320px]">
                  <table className="w-full text-xs border-collapse" style={{ tableLayout: 'fixed' }}>
                    <thead className="sticky top-0 bg-muted">
                      <tr className="text-left">
                        <th className="px-2 py-1.5 relative" style={{ width: `${columnWidths.index}px` }}>
                          <div className="flex items-center justify-between">
                            <span>순번</span>
                            <div
                              className="absolute right-0 top-0 bottom-0 w-1 cursor-col-resize hover:bg-primary"
                              onMouseDown={(e) => handleResizeStart(e, 'index')}
                            />
                          </div>
                        </th>
                        <th className="px-2 py-1.5 relative" style={{ width: `${columnWidths.filename}px` }}>
                          <div className="flex items-center justify-between">
                            <span>파일명</span>
                            <div
                              className="absolute right-0 top-0 bottom-0 w-1 cursor-col-resize hover:bg-primary"
                              onMouseDown={(e) => handleResizeStart(e, 'filename')}
                            />
                          </div>
                        </th>
                        <th className="px-2 py-1.5 relative" style={{ width: `${columnWidths.duration}px` }}>
                          <div className="flex items-center justify-between">
                            <span>길이</span>
                            <div
                              className="absolute right-0 top-0 bottom-0 w-1 cursor-col-resize hover:bg-primary"
                              onMouseDown={(e) => handleResizeStart(e, 'duration')}
                            />
                          </div>
                        </th>
                        <th className="px-2 py-1.5 relative" style={{ width: `${columnWidths.label}px` }}>
                          <div className="flex items-center justify-between">
                            <span>레이블</span>
                            <div
                              className="absolute right-0 top-0 bottom-0 w-1 cursor-col-resize hover:bg-primary"
                              onMouseDown={(e) => handleResizeStart(e, 'label')}
                            />
                          </div>
                        </th>
                        <th className="px-2 py-1.5 relative" style={{ width: `${columnWidths.subtitle}px` }}>
                          <div className="flex items-center justify-between">
                            <span>자막</span>
                            <div
                              className="absolute right-0 top-0 bottom-0 w-1 cursor-col-resize hover:bg-primary"
                              onMouseDown={(e) => handleResizeStart(e, 'subtitle')}
                            />
                          </div>
                        </th>
                        <th className="px-2 py-1.5 relative text-right" style={{ width: `${columnWidths.controls}px` }}>
                          <span>조정</span>
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {videos.map((video, index) => (
                        <tr key={video.id} className="border-b last:border-0">
                          <td className="px-2 py-1.5 font-medium" style={{ width: `${columnWidths.index}px` }}>
                            {index + 1}
                          </td>
                          <td className="px-2 py-1.5 overflow-hidden" style={{ width: `${columnWidths.filename}px` }}>
                            <div className="font-medium truncate" title={video.path}>{video.name}</div>
                          </td>
                          <td className="px-2 py-1.5" style={{ width: `${columnWidths.duration}px` }}>
                            {probing && video.durationSeconds == null ? '측정 중…' : humanizeDuration(video.durationSeconds)}
                          </td>
                          <td className="px-2 py-1.5" style={{ width: `${columnWidths.label}px` }}>
                            <Input
                              value={video.label}
                              onChange={(event) => handleLabelChange(index, event.target.value)}
                              className="h-7 text-xs w-full"
                            />
                          </td>
                          <td className="px-2 py-1.5 overflow-hidden" style={{ width: `${columnWidths.subtitle}px` }}>
                            <div className="flex items-center gap-1.5">
                              {video.subtitle_path ? (
                                <>
                                  <span className="text-green-600 font-bold text-xs flex-shrink-0" title="자막 연결됨">✓</span>
                                  <span className="text-[10px] text-muted-foreground truncate flex-1 min-w-0" title={video.subtitle_path}>
                                    {basename(video.subtitle_path)}
                                  </span>
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => handleRemoveSubtitle(index)}
                                    className="h-5 w-5 p-0 text-xs flex-shrink-0"
                                  >
                                    ✕
                                  </Button>
                                </>
                              ) : (
                                <Button
                                  variant="outline"
                                  size="sm"
                                  onClick={() => handleSelectSubtitle(index)}
                                  className="h-6 text-[10px] px-2"
                                >
                                  자막 선택
                                </Button>
                              )}
                            </div>
                          </td>
                          <td className="px-2 py-1.5" style={{ width: `${columnWidths.controls}px` }}>
                            <div className="flex justify-end gap-0.5">
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={() => handleMove(index, 'up')}
                                disabled={index === 0}
                                className="h-6 w-6 p-0 text-xs"
                                title="위로 이동"
                              >
                                ↑
                              </Button>
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={() => handleMove(index, 'down')}
                                disabled={index === videos.length - 1}
                                className="h-6 w-6 p-0 text-xs"
                                title="아래로 이동"
                              >
                                ↓
                              </Button>
                            </div>
                          </td>
                        </tr>
                      ))}
                      {videos.length === 0 && (
                        <tr>
                          <td colSpan={6} className="px-2 py-6 text-center text-muted-foreground">
                            영상을 선택하면 목록이 표시됩니다.
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </ScrollArea>
              </div>

              {videos.length > 0 && (
                <div className="flex flex-wrap items-center justify-between gap-3 rounded-md border bg-muted/50 px-4 py-3 text-sm">
                  <div>
                    총 영상 수: <strong>{videos.length}</strong>
                  </div>
                  <div>
                    예상 총 길이: <strong>{humanizeDuration(totalDuration)}</strong>
                  </div>
                </div>
              )}

              {mergeStatus && (
                <div
                  className={
                    mergeStatus.type === 'error'
                      ? 'rounded-md border border-destructive/40 bg-destructive/10 px-4 py-3 text-destructive'
                      : mergeStatus.type === 'success'
                      ? 'rounded-md border border-green-500/40 bg-green-500/10 px-4 py-3 text-green-700'
                      : 'rounded-md border border-blue-500/40 bg-blue-500/10 px-4 py-3 text-blue-700'
                  }
                >
                  <strong className="block text-sm">{mergeStatus.title}</strong>
                  {mergeStatus.description && (
                    <span className="mt-1 block whitespace-pre-wrap text-xs">{mergeStatus.description}</span>
                  )}
                </div>
              )}
            </CardContent>
            <CardFooter className="flex-col gap-4 sm:flex-row sm:justify-between">
              <div className="flex items-center gap-3">
                <div className="text-xs text-muted-foreground">
                  ffmpeg / ffprobe가 PATH에 있어야 합니다. (Homebrew 설치 권장)
                </div>
              </div>
              <div className="flex items-center gap-3">
                {videos.some((v) => v.subtitle_path) && (
                  <div className="flex items-center gap-2">
                    <label className="text-sm">자막 형식:</label>
                    <select
                      value={mergeSubtitleFormat}
                      onChange={(e) => setMergeSubtitleFormat(e.target.value as 'srt' | 'vtt' | 'auto')}
                      className="rounded border px-2 py-1 text-sm"
                    >
                      <option value="auto">자동 감지</option>
                      <option value="srt">SRT</option>
                      <option value="vtt">WebVTT</option>
                    </select>
                  </div>
                )}
                <Button onClick={handleMerge} disabled={mergeDisabled}>
                  {isMerging ? '합치는 중…' : 'ffmpeg로 합치기'}
                </Button>
              </div>
            </CardFooter>
          </Card>
        </TabsContent>

        <TabsContent value="split">
          <div className="grid gap-6 md:grid-cols-[320px,1fr]">
            <Card className="md:self-start">
              <CardHeader className="space-y-3">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <CardTitle>저장된 세션</CardTitle>
                    <CardDescription>합치기 기록을 바탕으로 자막을 나눌 세션을 선택하세요.</CardDescription>
                  </div>
                  <Button variant="outline" size="sm" onClick={handleImportSession}>
                    세션 가져오기
                  </Button>
                </div>
              </CardHeader>
              <CardContent className="space-y-3">
                <ScrollArea className="h-[360px] pr-2">
                  <div className="space-y-2">
                    {sessions.map((session) => (
                      <button
                        key={session.session_id}
                        onClick={() => {
                          setActiveSessionId(session.session_id);
                          setSplitStatus(null);
                          setSplitResult([]);
                          setSplitForm({ ...initialSplitForm });
                        }}
                        className={`w-full rounded-md border px-3 py-2 text-left text-sm transition hover:bg-accent ${
                          activeSessionId === session.session_id
                            ? 'border-primary bg-primary/10'
                            : 'border-border'
                        }`}
                      >
                        <div className="font-semibold">{session.session_name}</div>
                        <div className="text-xs text-muted-foreground">
                          {dayjs(session.created_at).format('YYYY-MM-DD HH:mm')} · {session.items.length}개 세그먼트 · ID {session.session_id.slice(0, 8)}
                        </div>
                      </button>
                    ))}
                    {sessions.length === 0 && (
                      <div className="rounded-md border border-dashed px-3 py-8 text-center text-sm text-muted-foreground">
                        아직 저장된 세션이 없어요. 먼저 영상을 합쳐주세요.
                      </div>
                    )}
                  </div>
                </ScrollArea>
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle>분할 설정</CardTitle>
                <CardDescription>선택된 세션의 길이를 기준으로 전체 자막을 나누어 각 영상 구간과 맞춰줍니다. 겹치는 자막은 중복 생성하지 않아요.</CardDescription>
              </CardHeader>
              <CardContent className="space-y-6">
                {activeSession ? (
                  <>
                    <section className="space-y-3">
                      <div className="flex items-center justify-between gap-3">
                        <h3 className="text-sm font-semibold">세션 정보</h3>
                        <Button variant="outline" size="sm" onClick={handleExportSession}>
                          세션 내보내기
                        </Button>
                      </div>
                      <div className="text-xs text-muted-foreground">
                        세션 이름: {activeSession.session_name}
                      </div>
                      <div className="rounded-lg border bg-muted/40">
                        <table className="min-w-full text-xs">
                          <thead className="bg-muted">
                            <tr className="text-left">
                              <th className="px-3 py-2">순번</th>
                              <th className="px-3 py-2">파일명</th>
                              <th className="px-3 py-2">길이</th>
                            </tr>
                          </thead>
                          <tbody>
                            {activeSession.items.map((item) => (
                              <tr key={item.index} className="border-b last:border-0">
                                <td className="px-3 py-2 font-medium">{item.index + 1}</td>
                                <td className="px-3 py-2">
                                  <div className="font-medium">{item.source_name}</div>
                                  {item.label && (
                                    <div className="text-[10px] uppercase tracking-wide text-muted-foreground">
                                      라벨: {item.label}
                                    </div>
                                  )}
                                </td>
                                <td className="px-3 py-2">{humanizeMilliseconds(item.duration_ms)}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    </section>

                    <section className="space-y-4">
                      <h3 className="text-sm font-semibold">입력 자막</h3>
                      <div className="space-y-2">
                        <Label>전체 자막 (SRT/VTT)</Label>
                        <div className="flex items-center gap-2">
                          <Input
                            value={splitForm.subtitle_path}
                            onChange={(event) => {
                              const value = event.target.value;
                              handleSplitInput('subtitle_path', value);
                              const parent = dirname(value);
                              if (parent) {
                                handleSplitInput('output_dir', parent);
                              }
                            }}
                            placeholder="합쳐진 자막 파일 경로"
                          />
                          <Button variant="outline" onClick={selectSubtitleFile}>
                            찾기
                          </Button>
                        </div>
                      </div>
                    </section>

                    <section className="space-y-3">
                      <h3 className="text-sm font-semibold">출력 설정</h3>
                      <div className="space-y-2">
                        <Label>출력 폴더</Label>
                        <div className="flex items-center gap-2">
                          <Input
                            value={splitForm.output_dir}
                            onChange={(event) => handleSplitInput('output_dir', event.target.value)}
                            placeholder="저장할 폴더"
                          />
                          <Button variant="outline" onClick={selectOutputDir}>
                            선택
                          </Button>
                        </div>
                      </div>
                      <div className="space-y-1">
                        <Label>메모 (선택)</Label>
                        <Textarea
                          placeholder="필요하다면 기록을 남겨두세요. (저장은 되지 않지만 참고용)"
                          rows={3}
                        />
                      </div>
                    </section>
                  </>
                ) : (
                  <div className="rounded-md border border-dashed px-6 py-12 text-center text-sm text-muted-foreground">
                    왼쪽에서 세션을 선택해주세요.
                  </div>
                )}

                {splitStatus && (
                  <div
                    className={
                      splitStatus.type === 'error'
                        ? 'rounded-md border border-destructive/40 bg-destructive/10 px-4 py-3 text-destructive'
                        : splitStatus.type === 'success'
                        ? 'rounded-md border border-green-500/40 bg-green-500/10 px-4 py-3 text-green-700'
                        : 'rounded-md border border-blue-500/40 bg-blue-500/10 px-4 py-3 text-blue-700'
                    }
                  >
                    <strong className="block text-sm">{splitStatus.title}</strong>
                    {splitStatus.description && (
                      <span className="mt-1 block whitespace-pre-wrap text-xs">{splitStatus.description}</span>
                    )}
                  </div>
                )}

                {splitResult.length > 0 && (
                  <section className="space-y-2">
                    <h3 className="text-sm font-semibold">생성된 파일</h3>
                    <div className="overflow-hidden rounded-lg border">
                      <table className="min-w-full text-xs">
                        <thead className="bg-muted">
                          <tr className="text-left">
                            <th className="px-3 py-2">순번</th>
                            <th className="px-3 py-2">자막 파일</th>
                            <th className="px-3 py-2">레이블</th>
                            <th className="px-3 py-2">길이</th>
                            <th className="px-3 py-2 text-right">열기</th>
                          </tr>
                        </thead>
                        <tbody>
                          {splitResult.map((output) => (
                            <tr key={output.index} className="border-b last:border-0">
                              <td className="px-3 py-2 font-medium">{output.index + 1}</td>
                              <td className="px-3 py-2 break-all">{output.subtitle_path}</td>
                              <td className="px-3 py-2">{output.label ?? '—'}</td>
                              <td className="px-3 py-2">{humanizeMilliseconds(output.duration_ms)}</td>
                              <td className="px-3 py-2">
                                <div className="flex justify-end gap-2">
                                  <Button
                                    size="sm"
                                    variant="outline"
                                    onClick={() => shellOpen(output.subtitle_path)}
                                  >
                                    열기
                                  </Button>
                                </div>
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </section>
                )}
              </CardContent>
              <CardFooter className="flex-col gap-3 sm:flex-row sm:justify-end">
                <div className="flex items-center gap-2">
                  <label className="text-sm">출력 형식:</label>
                  <select
                    value={splitSubtitleFormat}
                    onChange={(e) => setSplitSubtitleFormat(e.target.value as 'srt' | 'vtt' | 'auto')}
                    className="rounded border px-2 py-1 text-sm"
                  >
                    <option value="auto">입력과 동일</option>
                    <option value="srt">SRT</option>
                    <option value="vtt">WebVTT</option>
                  </select>
                </div>
                <Button onClick={handleSplit} disabled={!activeSession || isSplitting}>
                  {isSplitting ? '분할 중…' : '세션 기준으로 자막 분할하기'}
                </Button>
              </CardFooter>
            </Card>
          </div>
        </TabsContent>
      </Tabs>
    </div>
  );
}

export default App;
