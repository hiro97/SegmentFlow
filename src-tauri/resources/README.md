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
Run `lipo -info ffmpeg` to verify Universal Binary:
```
Architectures in the fat file: ffmpeg are: x86_64 arm64
```

Run `otool -L ffmpeg` to verify static linkage (no /opt/homebrew paths).

## License
FFmpeg is licensed under LGPL/GPL. See https://ffmpeg.org/legal.html
