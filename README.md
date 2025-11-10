<div align="center">

# 🎬 SegmentFlow

**Frame-Accurate Video Merging and Subtitle Splitting for macOS**

[![Platform](https://img.shields.io/badge/platform-macOS-blue.svg)](https://www.apple.com/macos/)
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-1.5-orange.svg)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-18-61DAFB.svg)](https://react.dev/)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)

SegmentFlow is a powerful macOS desktop application built with Tauri that enables seamless merging of multiple video clips into a single file and precise splitting of merged videos (and their subtitles) back into original segments with frame-accurate timing.

[Features](#-key-features) • [Installation](#-installation) • [User Guide](#-user-guide) • [Development](#️-development) • [Contributing](#-contributing)

</div>

---

## 📑 Table of Contents

- [Why SegmentFlow?](#-why-segmentflow)
- [Key Features](#-key-features)
- [System Requirements](#️-system-requirements)
- [Installation](#-installation)
- [User Guide](#-user-guide)
- [Technology Stack](#-technology-stack)
- [FFmpeg Integration](#-ffmpeg-integration)
- [Session Management](#-session-management)
- [Development](#️-development)
- [Troubleshooting](#-troubleshooting)
- [Contributing](#-contributing)
- [License](#-license)

---

## 💡 Why SegmentFlow?

**The Problem**: Video editors and content creators often need to work with merged video files and their corresponding subtitles. However, splitting merged subtitles back into individual segments while maintaining frame-accurate timing is challenging without the right tools.

**The Solution**: SegmentFlow provides:
- **Zero Re-encoding**: Lossless video merging preserves original quality
- **No Installation Hassles**: FFmpeg bundled - works out of the box
- **Frame-Perfect Accuracy**: Millisecond-precision timing for subtitle splits
- **Session Tracking**: Complete merge history for reliable subtitle splitting
- **Native Performance**: Rust backend ensures fast processing with minimal resources
- **Clean Interface**: Modern, intuitive UI built with React and Tailwind CSS

Perfect for subtitle translators, video editors, content creators, and anyone working with segmented video content.

---

## 🎯 Key Features

### Video Management
- **Smart Sorting**: Automatically sorts video files by numeric suffix (e.g., `clip-1.mp4`, `clip-10.mp4`) using natural comparison
- **Batch Processing**: Select and merge multiple video files at once
- **Order Control**: Preview and adjust video order before merging with intuitive drag controls
- **Lossless Merging**: Combines videos without re-encoding using ffmpeg's concat demuxer
- **Duration Tracking**: Records precise segment durations (millisecond precision) for later splitting

### Session Management
- **Session History**: Maintains a complete history of all merge operations
- **Export/Import**: Save sessions as portable `.txt` files (JSON format) for backup or sharing
- **Persistent Storage**: Sessions stored locally at `~/Library/Application Support/com.segmentflow.app/sessions/`
- **Metadata Preservation**: Tracks creation time, output paths, and segment details

### Subtitle Processing
- **Frame-Accurate Splitting**: Split merged `.srt` subtitle files back into original segments
- **Boundary Handling**: Intelligently manages overlapping captions at segment boundaries
- **Automatic Deduplication**: Removes duplicate subtitles at transition points

### Technical Excellence
- **Built-in FFmpeg**: Bundles ffmpeg/ffprobe binaries - no manual installation needed
- **Cross-Platform Ready**: Built on Tauri for potential Windows/Linux expansion
- **Modern UI**: React 18 + TypeScript with shadcn/ui components and Tailwind CSS
- **Native Performance**: Rust backend for optimal speed and resource usage

## 🖥️ System Requirements

| Requirement | Specification |
|------------|---------------|
| **Operating System** | macOS 10.15 (Catalina) or later |
| **Processor** | Apple Silicon (M1/M2/M3/M4) or Intel |
| **Memory** | 4GB RAM minimum (8GB recommended) |
| **Storage** | 100MB for application + space for video files |
| **Permissions** | File system access for video/subtitle files |

> **Note**: SegmentFlow is currently macOS-only but built on Tauri for potential cross-platform support.

---

## 🚀 Installation

### For Users (Production)
1. Download the latest DMG from [Releases](https://github.com/hiro97/SegmentFlow/releases)
2. Open the DMG and drag SegmentFlow to Applications
3. Launch SegmentFlow from Applications folder
4. Grant necessary permissions when prompted (file system access)

**First Launch:**
- macOS may show "SegmentFlow cannot be opened" - go to System Settings > Privacy & Security and click "Open Anyway"
- Allow file system access for video and subtitle processing

### For Developers

#### Prerequisites
| Requirement | Version | Installation |
|------------|---------|--------------|
| **Node.js** | 18.x or higher | [nodejs.org](https://nodejs.org/) |
| **Rust** | Latest stable | [rustup.rs](https://rustup.rs/) |
| **Xcode CLI Tools** | Latest | `xcode-select --install` |
| **pnpm** (optional) | 8.x or higher | `npm install -g pnpm` |

#### Setup
```bash
# Clone the repository
git clone https://github.com/hiro97/SegmentFlow.git
cd SegmentFlow

# Install dependencies
npm install

# Run in development mode (auto-downloads FFmpeg on first run)
npm run dev

# Build for production (auto-downloads FFmpeg if needed)
npm run build  # Output: src-tauri/target/release/bundle/dmg/
```

**Note**: FFmpeg binaries (130MB each) are automatically downloaded before the first build. No manual setup required!

#### Development Workflow
```bash
# Option 1: Full app development (recommended)
npm run dev          # Auto-downloads FFmpeg + starts Tauri app

# Option 2: Frontend-only development
npm run dev:ui       # Auto-downloads FFmpeg + Vite dev server

# Manual FFmpeg download (optional, automatic on build)
./download-ffmpeg.sh # Downloads Universal Binary (Intel + Apple Silicon)

# Code quality checks
npm run lint         # ESLint
npm run typecheck    # TypeScript validation
```

## 📖 User Guide

### Merging Videos

1. **Select Videos**
   - Click "영상 선택하기" (Select Videos)
   - Choose multiple video files from your system
   - Supported formats: MP4, MOV, MKV, AVI, M4V

2. **Review Order**
   - Videos are automatically sorted by numeric suffix
   - Use up/down arrows to manually adjust order if needed
   - Duration for each clip is displayed

3. **Confirm & Merge**
   - Click "정렬 확인 완료" (Confirm Order) to lock the sequence
   - Click "ffmpeg로 합치기" (Merge with ffmpeg)
   - Choose output filename and location
   - Wait for merge to complete

### Splitting Subtitles

1. **Select Session**
   - Choose a merge session from the history panel
   - Session details show original segments and durations

2. **Load Subtitle File**
   - Select the combined `.srt` file to split
   - Choose output directory for split files

3. **Execute Split**
   - Click "세션 기준으로 자막 분할하기" (Split Subtitles by Session)
   - Individual subtitle files are created for each segment
   - Files are named with segment indices

### Session Management

- **Export**: Save session as `.txt` file for backup
- **Import**: Restore previously exported sessions
- **History**: View all past merge operations with timestamps

---

## 🔧 Technology Stack

SegmentFlow leverages modern technologies for optimal performance and developer experience:

### Frontend Layer
```
React 18.3.1          → Component-based UI framework
TypeScript 5.4.2      → Type-safe JavaScript
Vite 5.1.4            → Fast build tool and dev server
Tailwind CSS 3.4.1    → Utility-first CSS framework
shadcn/ui             → Accessible component library (Radix UI)
Lucide React          → Modern icon library
```

### Backend Layer
```
Rust (Edition 2021)   → Systems programming language
Tauri 1.5.8           → Desktop application framework
tokio                 → Async runtime for Rust
serde/serde_json      → Serialization/deserialization
anyhow                → Flexible error handling
```

### Media Processing
```
FFmpeg                → Video encoding/merging (bundled)
FFprobe               → Duration and metadata extraction (bundled)
```

### UI Components
```
@radix-ui/react-dialog        → Modal dialogs
@radix-ui/react-tabs          → Tab navigation
@radix-ui/react-scroll-area   → Custom scrollbars
@radix-ui/react-label         → Accessible labels
```

### Architecture Pattern
```
┌─────────────────────────────────────┐
│         React Frontend              │
│   (TypeScript + Tailwind CSS)       │
│                                     │
│  ┌─────────────────────────────┐   │
│  │   Components (shadcn/ui)    │   │
│  └─────────────────────────────┘   │
└──────────────┬──────────────────────┘
               │ Tauri IPC (invoke)
               ▼
┌─────────────────────────────────────┐
│         Rust Backend                │
│    (Tauri Commands + Logic)         │
│                                     │
│  ┌──────────┐      ┌────────────┐  │
│  │ Sessions │      │   FFmpeg   │  │
│  │ Storage  │      │ Processing │  │
│  └──────────┘      └────────────┘  │
└─────────────────────────────────────┘
```

---

## 🎞️ FFmpeg Integration

### Bundled Binary Approach

SegmentFlow bundles FFmpeg and FFprobe binaries directly in the application to eliminate installation dependencies:

**How it works:**
1. **Download Phase**: `download-ffmpeg.sh` fetches platform-specific binaries during build
2. **Bundle Phase**: `bundle-ffmpeg.sh` packages binaries into `src-tauri/resources/`
3. **Runtime**: App uses bundled binaries first, falls back to system installation if needed

**Binary Locations:**
- **Downloaded to**: `src-tauri/resources/ffmpeg` and `src-tauri/resources/ffprobe`
- **Runtime Path**: Tauri resolves resource paths automatically
- **Auto-download**: Triggered by `npm run dev` or `npm run build`
- **Fallback**: System PATH (`/usr/local/bin/ffmpeg` via Homebrew if binaries missing)

**Benefits:**
- ✅ Zero user setup required
- ✅ Consistent FFmpeg version across all installations
- ✅ Works offline without external dependencies
- ✅ No Homebrew or manual installation needed

**Operations:**
- **Merge**: Uses `concat` demuxer for lossless file concatenation
- **Probe**: Extracts precise duration metadata (milliseconds)
- **Formats**: Supports MP4, MOV, MKV, AVI, M4V

> See [BUNDLED_FFMPEG.md](BUNDLED_FFMPEG.md) for detailed technical documentation.

---

## 💾 Session Management

### Storage Architecture

All merge operations are automatically tracked in persistent sessions:

**Session Location:**
```
~/Library/Application Support/com.segmentflow.app/sessions/
```

**Session File Format:**
```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "created_at": "2025-11-11T10:30:00Z",
  "output_path": "/Users/username/Videos/merged_output.mp4",
  "segments": [
    {
      "path": "/Users/username/Videos/clip-1.mp4",
      "duration_ms": 45230
    },
    {
      "path": "/Users/username/Videos/clip-2.mp4",
      "duration_ms": 67890
    }
  ]
}
```

**Key Features:**
- **UUID-based IDs**: Each session has a unique identifier
- **Millisecond Precision**: Durations stored as integers (ms) for accuracy
- **Original Paths**: Full file paths preserved for reference
- **Timestamps**: ISO 8601 format for creation time
- **Portability**: Export sessions as `.txt` files for backup/sharing

**Use Cases:**
1. **Subtitle Splitting**: Sessions provide exact timing for frame-accurate splits
2. **Audit Trail**: Track which videos were merged and when
3. **Reproducibility**: Re-import sessions on different machines
4. **Backup**: Export before system migrations or reinstalls

**Session Lifecycle:**
```
1. Select Videos → 2. Merge (FFmpeg) → 3. Save Session → 4. Load for Splitting
```

---

## 🛠️ Development

### Project Structure
```
segmentflow/
├── src/                           # React Frontend (TypeScript)
│   ├── components/
│   │   └── ui/                   # shadcn/ui components (9 components)
│   │       ├── button.tsx        # Button component
│   │       ├── card.tsx          # Card component
│   │       ├── dialog.tsx        # Modal dialog
│   │       ├── label.tsx         # Form label
│   │       ├── scroll-area.tsx   # Custom scrollbar
│   │       ├── tabs.tsx          # Tab navigation
│   │       └── ...               # Other UI primitives
│   ├── hooks/                    # Custom React hooks
│   │   └── use-toast.ts          # Toast notification hook
│   ├── lib/
│   │   └── utils.ts              # Utility functions (cn, etc.)
│   ├── App.tsx                   # Main application component
│   ├── main.tsx                  # React entry point
│   └── index.css                 # Global styles (Tailwind + theme)
│
├── src-tauri/                    # Rust Backend
│   ├── src/
│   │   ├── main.rs               # Tauri commands & FFmpeg logic (35KB)
│   │   └── main_fixed.rs         # Backup version
│   ├── resources/                # Bundled binaries
│   │   ├── ffmpeg                # FFmpeg binary (421KB)
│   │   └── ffprobe               # FFprobe binary (351KB)
│   ├── icons/                    # macOS app icons (various sizes)
│   ├── Cargo.toml                # Rust dependencies
│   └── tauri.conf.json           # Tauri app configuration
│
├── dist/                         # Build output (production)
├── node_modules/                 # npm packages
│
├── download-ffmpeg.sh            # FFmpeg download script
├── bundle-ffmpeg.sh              # FFmpeg bundling script
├── setup-ffmpeg.cjs              # Node.js FFmpeg setup
│
├── CLAUDE.md                     # AI assistant instructions
├── BUNDLED_FFMPEG.md             # FFmpeg bundling docs
├── USER_MANUAL_KR.md             # Korean user manual (195 lines)
│
├── package.json                  # Node.js dependencies & scripts
├── tsconfig.json                 # TypeScript configuration
├── tailwind.config.ts            # Tailwind CSS config
├── vite.config.ts                # Vite bundler config
├── postcss.config.cjs            # PostCSS config
└── index.html                    # HTML entry point
```

**Key Files:**
- `src/App.tsx` (1,127 lines) - Main UI logic, merge/split operations
- `src-tauri/src/main.rs` (34KB) - Backend commands, FFmpeg integration
- `tailwind.config.ts` - "Midnight Gold" dark theme configuration
- `USER_MANUAL_KR.md` - Comprehensive Korean language documentation

### Available Scripts
```bash
npm run dev          # Start development server
npm run dev:ui       # Start frontend only (Vite)
npm run build        # Build production DMG
npm run build:web    # Build frontend only
npm run lint         # Run ESLint
npm run typecheck    # TypeScript type checking
```

### Architecture Overview

#### Frontend (React + TypeScript)
- **State Management**: React hooks (useState, useEffect)
- **Styling**: Tailwind CSS with cn() utility for class merging
- **Components**: shadcn/ui for consistent, accessible UI elements
- **IPC**: Tauri's invoke API for backend communication

#### Backend (Rust + Tauri)
- **Commands**: Exposed via `#[tauri::command]` attribute
- **File Operations**: Async file I/O with tokio
- **Video Processing**: FFmpeg integration for merge/probe operations
- **Error Handling**: Result<T, String> pattern with anyhow for context

### Key Data Structures

```typescript
// Frontend Types
interface VideoItem {
  path: string;
  name: string;
  duration: number;
  numericSuffix?: number;
}

interface MergeSession {
  id: string;
  created_at: string;
  output_path: string;
  segments: SegmentRecord[];
}

// Backend Types (Rust)
struct SegmentRecord {
    path: String,
    duration_ms: u64,
}

struct MergeSession {
    id: String,
    created_at: String,
    output_path: String,
    segments: Vec<SegmentRecord>,
}
```

## 🐛 Troubleshooting

### Common Issues

**FFmpeg not found**
- The app bundles ffmpeg, but may fall back to system installation
- Install via Homebrew: `brew install ffmpeg`
- Restart the application after installation

**Permission denied errors**
- Grant Full Disk Access in System Preferences > Security & Privacy
- Ensure write permissions for `~/Library/Application Support/`

**Subtitle timing issues**
- Enable re-encoding option for videos with variable frame rates
- Ensure source videos have consistent encoding settings

**Large file handling**
- The app processes videos without loading them into memory
- Ensure sufficient disk space for output files

---

## 🌐 Internationalization

SegmentFlow includes comprehensive documentation in multiple languages:

### Available Languages

| Language | Document | Description |
|----------|----------|-------------|
| **English** | [README.md](README.md) | Complete documentation (this file) |
| **한국어 (Korean)** | [USER_MANUAL_KR.md](USER_MANUAL_KR.md) | 사용자 매뉴얼 - 195줄의 상세 가이드 |

### Korean User Manual Highlights
The Korean manual (`USER_MANUAL_KR.md`) provides:
- 📝 Step-by-step instructions in Korean
- 🎯 Screenshots and UI element descriptions
- 💡 Tips and best practices
- ⚠️ Troubleshooting guidance
- 🔧 Technical specifications

Perfect for Korean-speaking users who prefer native language documentation.

**Contributing Translations:**
We welcome translations in other languages! Please see [Contributing](#-contributing) for guidelines.

---

## 🤝 Contributing

Contributions are welcome! Please follow these steps:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

### Development Guidelines
- Follow existing code style and patterns
- Add tests for new functionality
- Update documentation as needed
- Ensure `npm run lint` and `npm run typecheck` pass

---

## 📝 License

This project is licensed under the **MIT License**.

```
MIT License - Copyright (c) 2025 SegmentFlow Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

[See LICENSE file for full terms]
```

> **Note**: LICENSE file should be created in the repository root. See [choosealicense.com/licenses/mit](https://choosealicense.com/licenses/mit/) for the full MIT License text.

---

## 🙏 Acknowledgments

SegmentFlow is built on the shoulders of amazing open-source projects:

### Core Technologies
- **[Tauri](https://tauri.app/)** - Build smaller, faster, and more secure desktop applications with web technologies
- **[FFmpeg](https://ffmpeg.org/)** - The complete, cross-platform solution to record, convert and stream audio and video
- **[Rust](https://www.rust-lang.org/)** - A language empowering everyone to build reliable and efficient software

### Frontend Ecosystem
- **[React](https://react.dev/)** - The library for web and native user interfaces
- **[Vite](https://vitejs.dev/)** - Next generation frontend tooling with blazing fast HMR
- **[Tailwind CSS](https://tailwindcss.com/)** - A utility-first CSS framework for rapid UI development
- **[shadcn/ui](https://ui.shadcn.com/)** - Beautifully designed components built with Radix UI and Tailwind CSS

### Special Thanks
- **Radix UI** - Unstyled, accessible components for building high‑quality design systems
- **Lucide Icons** - Beautiful & consistent icon toolkit
- The entire open-source community for making projects like this possible

---

## 📞 Support & Community

### Getting Help

**For Issues & Bugs:**
- 🐛 [Open an issue](https://github.com/hiro97/SegmentFlow/issues/new) on GitHub Issues
- 📋 Include: OS version, steps to reproduce, screenshots if applicable
- 🔍 Check [existing issues](https://github.com/hiro97/SegmentFlow/issues) first

**For Questions:**
- 💬 Start a [Discussion](https://github.com/hiro97/SegmentFlow/discussions) on GitHub
- 📖 Check the [User Guide](#-user-guide) and [Troubleshooting](#-troubleshooting) sections
- 🇰🇷 Korean speakers: See [USER_MANUAL_KR.md](USER_MANUAL_KR.md)

**For Feature Requests:**
- 💡 Open a [Feature Request](https://github.com/hiro97/SegmentFlow/issues/new?labels=enhancement) with the "enhancement" label
- Describe the use case and expected behavior

### Contact

- 📧 Email: Contact via GitHub Issues
- 🐙 GitHub: [@hiro97](https://github.com/hiro97)

---

## 🌟 Star History

If you find SegmentFlow useful, consider giving it a star on GitHub!

[![Star History Chart](https://api.star-history.com/svg?repos=hiro97/SegmentFlow&type=Date)](https://star-history.com/#hiro97/SegmentFlow&Date)

---

<div align="center">

**Made with ❤️ for video creators, editors, and subtitle translators**

[⬆ Back to Top](#-segmentflow)

</div>