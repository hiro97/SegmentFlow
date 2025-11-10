#!/bin/bash

# Bundle FFmpeg binaries and dependencies for macOS

set -e

RESOURCES_DIR="src-tauri/resources"
mkdir -p "$RESOURCES_DIR"

echo "Bundling FFmpeg from local installation..."

# Check if ffmpeg is installed
if ! command -v ffmpeg &> /dev/null; then
    echo "❌ ffmpeg not found. Please install it first with: brew install ffmpeg"
    exit 1
fi

if ! command -v ffprobe &> /dev/null; then
    echo "❌ ffprobe not found. Please install it first with: brew install ffmpeg"
    exit 1
fi

# Get paths
FFMPEG_PATH=$(which ffmpeg)
FFPROBE_PATH=$(which ffprobe)

echo "Found ffmpeg at: $FFMPEG_PATH"
echo "Found ffprobe at: $FFPROBE_PATH"

# Copy binaries
cp "$FFMPEG_PATH" "$RESOURCES_DIR/ffmpeg"
cp "$FFPROBE_PATH" "$RESOURCES_DIR/ffprobe"

# Make them executable
chmod +x "$RESOURCES_DIR/ffmpeg"
chmod +x "$RESOURCES_DIR/ffprobe"

echo "✅ FFmpeg binaries bundled successfully"
echo ""
echo "Bundled files:"
ls -lh "$RESOURCES_DIR"

# Create README
cat > "$RESOURCES_DIR/README.md" << EOF
# Bundled FFmpeg Binaries

This directory contains FFmpeg and FFprobe binaries bundled with the application.

## Important Notes
- These binaries are copied from the local Homebrew installation
- They are dynamically linked and may have dependencies
- For production, consider using static builds or universal binaries

## Build Instructions
To update these binaries:
1. Install ffmpeg: \`brew install ffmpeg\`
2. Run: \`./bundle-ffmpeg.sh\`
EOF

echo ""
echo "⚠️  Note: These binaries are dynamically linked and may not work on all systems."
echo "   For production builds, consider using static FFmpeg builds."