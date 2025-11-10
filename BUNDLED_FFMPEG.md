# Bundled FFmpeg Setup

VideoMixer now includes FFmpeg binaries directly in the app bundle, eliminating the need for users to install FFmpeg separately.

## How It Works

1. **Bundled Binaries**: FFmpeg and FFprobe binaries are included in `src-tauri/resources/`
2. **Automatic Detection**: The app looks for bundled binaries first, then falls back to system installations
3. **No Dependencies**: Users don't need Homebrew or any other package manager

## Setup for Development

To set up bundled FFmpeg for development:

```bash
# Copy your local FFmpeg binaries (requires ffmpeg installed via brew)
cp $(which ffmpeg) src-tauri/resources/ffmpeg
cp $(which ffprobe) src-tauri/resources/ffprobe
chmod +x src-tauri/resources/*
```

## Building for Distribution

When you build the app with `npm run build`:
1. FFmpeg binaries are automatically included in the `.app` bundle
2. The app will use these bundled binaries on the user's machine
3. No external dependencies are required

## Binary Resolution Order

The app looks for FFmpeg in this order:
1. **Bundled** - Inside the app bundle (`../Resources/` on macOS)
2. **Development** - In `src-tauri/resources/` (debug builds only)
3. **System** - Standard system paths (`/usr/local/bin`, `/opt/homebrew/bin`, etc.)
4. **Auto-install** - Via Homebrew if available (fallback only)

## Benefits

- **Zero Setup**: Users can run the app immediately after installation
- **Consistency**: All users get the same FFmpeg version
- **Reliability**: No dependency on system configuration
- **Smaller Package**: Only includes necessary binaries, not full FFmpeg installation

## Notes for Different Architectures

Currently, the bundled binaries are for the architecture they were built on:
- Apple Silicon (M1/M2/M3): ARM64 binaries
- Intel Macs: x86_64 binaries

For universal support, you would need to include both architectures and detect at runtime, or build universal binaries.

## Updating FFmpeg

To update the bundled FFmpeg version:
1. Install the new version locally: `brew upgrade ffmpeg`
2. Copy the new binaries: Run the setup commands above
3. Test thoroughly before releasing

## Troubleshooting

If the app can't find FFmpeg:
1. Check that binaries exist in `src-tauri/resources/`
2. Ensure they have execute permissions: `chmod +x src-tauri/resources/*`
3. Check the console for `[VideoMixer]` debug messages showing which FFmpeg is being used