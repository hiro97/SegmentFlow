# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

SegmentFlow is a Tauri-based desktop application for macOS that merges multiple video clips into a single file and later splits merged videos (and their subtitles) back into original segments with frame-accurate timing. The app uses React + TypeScript for the frontend and Rust for the backend, with ffmpeg handling video operations.

## Documentation Structure

### Key Documentation Files
- **README.md** - Comprehensive user and developer documentation (600+ lines, updated 2025-11-11)
  - Professional header with badges (Platform, License, Tauri, React, Rust)
  - Complete table of contents for easy navigation
  - "Why VideoMixer?" section explaining the problem/solution
  - Detailed installation instructions for users and developers
  - Technology stack breakdown with architecture diagram
  - FFmpeg integration details and bundling approach
  - Session management technical documentation
  - Internationalization section
  - Enhanced troubleshooting guide
  - Contributing guidelines

- **USER_MANUAL_KR.md** - Korean language user manual (195 lines)
  - Complete Korean translation of user features
  - Step-by-step instructions
  - UI element descriptions in Korean

- **BUNDLED_FFMPEG.md** - Technical documentation for FFmpeg bundling
  - Download and bundle process
  - Binary locations and fallback strategy

- **CLAUDE.md** - This file, AI assistant guidance for development

### README Sections Overview
1. Header with badges and quick navigation links
2. Table of Contents
3. Why VideoMixer? (problem/solution statement)
4. Key Features (Video Management, Session Management, Subtitle Processing, Technical Excellence)
5. System Requirements (formatted as table)
6. Installation (Users + Developers with detailed prerequisites)
7. User Guide (Merging, Splitting, Session Management)
8. Technology Stack (Frontend/Backend layers with ASCII architecture diagram)
9. FFmpeg Integration (bundling approach and benefits)
10. Session Management (storage architecture and JSON format)
11. Development (Project Structure, Scripts, Architecture, Data Structures)
12. Troubleshooting (Common issues and solutions)
13. Internationalization (Available languages and translations)
14. Contributing (Guidelines and workflow)
15. License (MIT License with full text preview)
16. Acknowledgments (Core technologies and special thanks)
17. Support & Community (Issues, questions, feature requests)
18. Star History Chart

## Development Commands

### Running the Application
```bash
npm run dev          # Start Tauri development server (frontend + backend)
npm run dev:ui       # Start only Vite frontend development server (port 1420)
```

### Building
```bash
npm run build        # Build production macOS DMG (output: src-tauri/target/release/bundle/dmg/)
npm run build:web    # Build frontend only
```

### Code Quality
```bash
npm run lint         # Run ESLint on TypeScript/TSX files
npm run typecheck    # Run TypeScript type checking
```

## Architecture

### Technology Stack
- **Frontend**: React 18 with TypeScript, Vite bundler, Tailwind CSS, shadcn/ui components
- **Backend**: Rust with Tauri framework for native desktop functionality
- **Video Processing**: ffmpeg and ffprobe (bundled with app, no installation required)

### Key Architectural Patterns

1. **IPC Communication**: Frontend communicates with Rust backend via Tauri's `invoke` command system
   - Commands defined in `src-tauri/src/main.rs` with `#[tauri::command]` attribute
   - Frontend invokes commands using `@tauri-apps/api/tauri`

2. **Session Management**:
   - Sessions stored as JSON files in `~/Library/Application Support/com.segmentflow.app/sessions/`
   - Each merge operation creates a session with segment durations tracked in milliseconds
   - Sessions can be exported/imported as `.txt` files containing JSON

3. **Video Operations**:
   - **Merge**: Combines multiple video files losslessly using ffmpeg's concat demuxer
   - **Split**: Divides subtitle files based on stored segment durations from merge sessions
   - Duration probing via ffprobe for accurate timing information

### Core Data Structures

**Frontend (`src/App.tsx`):**
- `VideoItem`: Represents a video file with path, name, duration, and optional numeric suffix
- `MergeSession`: Contains session metadata and array of `SegmentRecord` items
- `SplitOutput`: Result of subtitle splitting operation

**Backend (`src-tauri/src/main.rs`):**
- `SegmentRecord`: Tracks individual video segment metadata including duration_ms
- `MergeSession`: Persisted session data with creation time and output path
- `MergeRequest`/`SplitRequest`: Request DTOs for video operations

### Component Organization
- `src/components/ui/`: Reusable shadcn/ui components (Button, Card, Tabs, etc.)
- `src/lib/utils.ts`: Utility functions including `cn()` for className merging
- UI components follow Radix UI patterns with Tailwind styling

### Design System & Theming

**Color Scheme**: "Midnight Gold" dark mode theme (applied 2025-11-11)
- **Primary**: Golden Yellow (`45 95% 55%` / #f1c60f) - Primary actions, focus states
- **Accent**: Coral-Orange (`10 90% 62%` / #ff6e61) - Accent elements, highlights
- **Secondary**: Warm Amber (`30 88% 58%` / #f39542) - Secondary actions
- **Destructive**: Strong Red (`355 70% 50%` / #d91f33) - Errors, destructive actions
- **Background**: Dark Navy-Gray (`220 20% 10%` / #181b21) - Main background
- **Card/Popover**: Navy variations (`220 18% 14%` / #1f2329) - Surface elements
- **Border**: Navy-Gray (`220 18% 28%`) - Borders and inputs

**Theming System**:
- Colors defined as HSL CSS variables in `src/index.css` under `.dark` class
- Tailwind config (`tailwind.config.ts`) references these variables via `hsl(var(--variable-name))`
- shadcn/ui components automatically use semantic color tokens (primary, accent, destructive, etc.)
- Focus rings use golden yellow (`--ring`) for consistency

### Important Implementation Details

1. **Numeric Suffix Sorting**: Videos are automatically sorted by numeric suffix in filenames (e.g., `clip-1.mp4`, `clip-10.mp4`) using natural comparison algorithm

2. **Subtitle Boundary Handling**: When splitting subtitles, overlapping captions at segment boundaries are deduplicated

3. **FFmpeg Bundling**: App includes ffmpeg/ffprobe binaries in the bundle, falling back to system installation if needed

4. **State Management**: React component state with hooks (no external state management library)

5. **File Selection**: Uses Tauri's dialog API with filters for video files (mp4, mov, mkv, avi, m4v) and subtitles (srt)

## Working with This Codebase

When modifying the frontend:
- Follow existing React patterns with functional components and hooks
- Use Tailwind classes via the `cn()` utility function from `src/lib/utils.ts`
- Maintain TypeScript strict typing for all data structures

When modifying the backend:
- Add new commands in `src-tauri/src/main.rs` with proper error handling using `Result<T, String>`
- Use `anyhow` for error context and `serde` for JSON serialization
- Ensure all filesystem operations use proper path handling

When adding new features:
- Consider both merge and split workflows
- Maintain session compatibility with existing JSON structure
- Test with various video formats and frame rates