#!/bin/bash

# Download FFmpeg static binaries for macOS and create Universal Binaries
# Supports both Intel (x86_64) and Apple Silicon (arm64)

set -e

RESOURCES_DIR="src-tauri/resources"
TEMP_DIR="/tmp/ffmpeg-download"

mkdir -p "$RESOURCES_DIR"
mkdir -p "$TEMP_DIR"

echo "🎬 Downloading FFmpeg static binaries for macOS..."
echo "📦 Creating Universal Binaries (Intel + Apple Silicon)..."
echo ""

# FFmpeg 8.0 URLs from osxexperts.net (static builds with all dependencies included)
FFMPEG_ARM64_URL="https://www.osxexperts.net/ffmpeg80arm.zip"
FFMPEG_X86_64_URL="https://www.osxexperts.net/ffmpeg80intel.zip"
FFPROBE_ARM64_URL="https://www.osxexperts.net/ffprobe80arm.zip"
FFPROBE_X86_64_URL="https://www.osxexperts.net/ffprobe80intel.zip"

# Download ARM64 ffmpeg
echo "⬇️  Downloading ffmpeg (Apple Silicon)..."
curl -L -o "$TEMP_DIR/ffmpeg-arm64.zip" "$FFMPEG_ARM64_URL"
unzip -q -o "$TEMP_DIR/ffmpeg-arm64.zip" -d "$TEMP_DIR/"
mv "$TEMP_DIR/ffmpeg" "$TEMP_DIR/ffmpeg-arm64"

# Download x86_64 ffmpeg
echo "⬇️  Downloading ffmpeg (Intel)..."
curl -L -o "$TEMP_DIR/ffmpeg-x86_64.zip" "$FFMPEG_X86_64_URL"
unzip -q -o "$TEMP_DIR/ffmpeg-x86_64.zip" -d "$TEMP_DIR/"
mv "$TEMP_DIR/ffmpeg" "$TEMP_DIR/ffmpeg-x86_64"

# Download ARM64 ffprobe
echo "⬇️  Downloading ffprobe (Apple Silicon)..."
curl -L -o "$TEMP_DIR/ffprobe-arm64.zip" "$FFPROBE_ARM64_URL"
unzip -q -o "$TEMP_DIR/ffprobe-arm64.zip" -d "$TEMP_DIR/"
mv "$TEMP_DIR/ffprobe" "$TEMP_DIR/ffprobe-arm64"

# Download x86_64 ffprobe
echo "⬇️  Downloading ffprobe (Intel)..."
curl -L -o "$TEMP_DIR/ffprobe-x86_64.zip" "$FFPROBE_X86_64_URL"
unzip -q -o "$TEMP_DIR/ffprobe-x86_64.zip" -d "$TEMP_DIR/"
mv "$TEMP_DIR/ffprobe" "$TEMP_DIR/ffprobe-x86_64"

echo ""
echo "🔨 Creating Universal Binaries..."

# Create Universal Binary for ffmpeg
lipo -create "$TEMP_DIR/ffmpeg-arm64" "$TEMP_DIR/ffmpeg-x86_64" \
     -output "$RESOURCES_DIR/ffmpeg"

# Create Universal Binary for ffprobe
lipo -create "$TEMP_DIR/ffprobe-arm64" "$TEMP_DIR/ffprobe-x86_64" \
     -output "$RESOURCES_DIR/ffprobe"

# Set executable permissions
chmod +x "$RESOURCES_DIR/ffmpeg"
chmod +x "$RESOURCES_DIR/ffprobe"

# Code sign with adhoc signature (required for macOS Gatekeeper)
echo "🔏 Signing binaries..."
codesign --sign - --force --deep "$RESOURCES_DIR/ffmpeg" 2>/dev/null || echo "⚠️  Warning: codesign failed (not critical)"
codesign --sign - --force --deep "$RESOURCES_DIR/ffprobe" 2>/dev/null || echo "⚠️  Warning: codesign failed (not critical)"

# Cleanup
rm -rf "$TEMP_DIR"

echo ""
echo "✅ FFmpeg Universal Binaries created successfully!"
echo ""
echo "📊 Binary Information:"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
ls -lh "$RESOURCES_DIR/ffmpeg" "$RESOURCES_DIR/ffprobe"
echo ""
echo "Architectures:"
lipo -info "$RESOURCES_DIR/ffmpeg"
lipo -info "$RESOURCES_DIR/ffprobe"
echo ""
echo "🔍 Verifying Static Linkage (no Homebrew dependencies):"
otool -L "$RESOURCES_DIR/ffmpeg" | grep -E "(homebrew|opt)" && echo "❌ ERROR: Found Homebrew dependencies!" || echo "✅ Clean - No Homebrew dependencies"
echo ""

# Create README
cat > "$RESOURCES_DIR/README.md" << EOF
# Bundled FFmpeg Binaries

This directory contains **Universal FFmpeg and FFprobe binaries** for macOS.

## Architecture Support
These are Universal Binaries that work on both:
- ✅ **Apple Silicon** (M1/M2/M3/M4) - arm64
- ✅ **Intel Macs** - x86_64

## Binary Type
- **Static builds** with all dependencies compiled in
- No external libraries required (Homebrew-free)
- File size: ~100MB+ per binary (vs 400KB for dynamic builds)

## Version
- FFmpeg 8.0
- Source: https://www.osxexperts.net/ (static builds)

## Verification
Run \`lipo -info ffmpeg\` to verify Universal Binary:
\`\`\`
Architectures in the fat file: ffmpeg are: x86_64 arm64
\`\`\`

Run \`otool -L ffmpeg\` to verify static linkage (no /opt/homebrew paths).

## License
FFmpeg is licensed under LGPL/GPL. See https://ffmpeg.org/legal.html
EOF

echo "📝 Created $RESOURCES_DIR/README.md"
echo ""
echo "🎉 All done! Your app now includes FFmpeg binaries that will work on any Mac."