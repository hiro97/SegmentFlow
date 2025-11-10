#!/bin/bash

# Download FFmpeg static binaries for macOS
# Supports both Intel (x86_64) and Apple Silicon (arm64)

set -e

RESOURCES_DIR="src-tauri/resources"
mkdir -p "$RESOURCES_DIR"

echo "Downloading FFmpeg static binaries for macOS..."

# Detect architecture
ARCH=$(uname -m)
echo "Detected architecture: $ARCH"

# Download URL based on architecture
if [ "$ARCH" = "arm64" ]; then
    # Apple Silicon
    FFMPEG_URL="https://evermeet.cx/ffmpeg/ffmpeg-7.1-arm64.zip"
    FFPROBE_URL="https://evermeet.cx/ffmpeg/ffprobe-7.1-arm64.zip"
    ARCH_SUFFIX="-arm64"
elif [ "$ARCH" = "x86_64" ]; then
    # Intel
    FFMPEG_URL="https://evermeet.cx/ffmpeg/ffmpeg-7.1.zip"
    FFPROBE_URL="https://evermeet.cx/ffmpeg/ffprobe-7.1.zip"
    ARCH_SUFFIX="-x86_64"
else
    echo "Unsupported architecture: $ARCH"
    exit 1
fi

# Download and extract ffmpeg
echo "Downloading ffmpeg from $FFMPEG_URL..."
curl -L -o /tmp/ffmpeg.zip "$FFMPEG_URL"
unzip -o /tmp/ffmpeg.zip -d /tmp/
mv /tmp/ffmpeg "$RESOURCES_DIR/ffmpeg$ARCH_SUFFIX"
chmod +x "$RESOURCES_DIR/ffmpeg$ARCH_SUFFIX"
rm /tmp/ffmpeg.zip

# Download and extract ffprobe
echo "Downloading ffprobe from $FFPROBE_URL..."
curl -L -o /tmp/ffprobe.zip "$FFPROBE_URL"
unzip -o /tmp/ffprobe.zip -d /tmp/
mv /tmp/ffprobe "$RESOURCES_DIR/ffprobe$ARCH_SUFFIX"
chmod +x "$RESOURCES_DIR/ffprobe$ARCH_SUFFIX"
rm /tmp/ffprobe.zip

echo "✅ FFmpeg binaries downloaded successfully to $RESOURCES_DIR"
echo ""
echo "Downloaded files:"
ls -lh "$RESOURCES_DIR"

# Create a universal script that detects architecture at runtime
cat > "$RESOURCES_DIR/README.md" << EOF
# Bundled FFmpeg Binaries

This directory contains FFmpeg and FFprobe binaries for macOS.

## Architecture Support
- ffmpeg-arm64, ffprobe-arm64: Apple Silicon (M1/M2/M3)
- ffmpeg-x86_64, ffprobe-x86_64: Intel Macs

The app will automatically use the correct binary based on the system architecture.

## Version
FFmpeg 7.1 from evermeet.cx

## License
FFmpeg is licensed under LGPL/GPL. See https://ffmpeg.org/legal.html for details.
EOF

echo ""
echo "ℹ️  To download binaries for both architectures, run this script on both Intel and Apple Silicon Macs,"
echo "   or manually download both versions from https://evermeet.cx/ffmpeg/"