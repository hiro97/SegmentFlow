#!/usr/bin/env node

// Setup script to download FFmpeg static binaries for macOS
// Uses ffbinaries package to download platform-specific binaries

const https = require('https');
const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

const RESOURCES_DIR = path.join(__dirname, 'src-tauri', 'resources');

// Ensure resources directory exists
if (!fs.existsSync(RESOURCES_DIR)) {
  fs.mkdirSync(RESOURCES_DIR, { recursive: true });
}

// FFmpeg static build URLs for macOS (from ffbinaries.com)
const FFMPEG_URLS = {
  'darwin-arm64': {
    ffmpeg: 'https://github.com/ffbinaries/ffbinaries-prebuilt/releases/download/v6.1/ffmpeg-6.1-macos-arm64.zip',
    ffprobe: 'https://github.com/ffbinaries/ffbinaries-prebuilt/releases/download/v6.1/ffprobe-6.1-macos-arm64.zip'
  },
  'darwin-x64': {
    ffmpeg: 'https://github.com/ffbinaries/ffbinaries-prebuilt/releases/download/v6.1/ffmpeg-6.1-macos-64.zip',
    ffprobe: 'https://github.com/ffbinaries/ffbinaries-prebuilt/releases/download/v6.1/ffprobe-6.1-macos-64.zip'
  }
};

async function downloadFile(url, destPath) {
  return new Promise((resolve, reject) => {
    const file = fs.createWriteStream(destPath);
    https.get(url, (response) => {
      if (response.statusCode === 302 || response.statusCode === 301) {
        // Handle redirect
        https.get(response.headers.location, (res) => {
          res.pipe(file);
          file.on('finish', () => {
            file.close();
            resolve();
          });
        }).on('error', reject);
      } else {
        response.pipe(file);
        file.on('finish', () => {
          file.close();
          resolve();
        });
      }
    }).on('error', reject);
  });
}

async function setupFFmpeg() {
  console.log('Setting up FFmpeg static binaries for macOS...\n');

  // Detect platform
  const platform = process.platform;
  const arch = process.arch;

  if (platform !== 'darwin') {
    console.error('This script is for macOS only. Detected platform:', platform);
    process.exit(1);
  }

  const platformKey = arch === 'arm64' ? 'darwin-arm64' : 'darwin-x64';
  const urls = FFMPEG_URLS[platformKey];

  if (!urls) {
    console.error('Unsupported architecture:', arch);
    process.exit(1);
  }

  console.log(`Platform: ${platform} (${arch})`);
  console.log(`Downloading from ffbinaries.com...\n`);

  try {
    // Download and extract ffmpeg
    console.log('Downloading ffmpeg...');
    const ffmpegZip = path.join(RESOURCES_DIR, 'ffmpeg.zip');
    await downloadFile(urls.ffmpeg, ffmpegZip);
    execSync(`unzip -o "${ffmpegZip}" -d "${RESOURCES_DIR}"`, { stdio: 'inherit' });
    fs.unlinkSync(ffmpegZip);

    // Download and extract ffprobe
    console.log('Downloading ffprobe...');
    const ffprobeZip = path.join(RESOURCES_DIR, 'ffprobe.zip');
    await downloadFile(urls.ffprobe, ffprobeZip);
    execSync(`unzip -o "${ffprobeZip}" -d "${RESOURCES_DIR}"`, { stdio: 'inherit' });
    fs.unlinkSync(ffprobeZip);

    // Make binaries executable
    fs.chmodSync(path.join(RESOURCES_DIR, 'ffmpeg'), '755');
    fs.chmodSync(path.join(RESOURCES_DIR, 'ffprobe'), '755');

    console.log('\n✅ FFmpeg setup complete!');
    console.log('\nBundled binaries:');
    console.log('  -', path.join(RESOURCES_DIR, 'ffmpeg'));
    console.log('  -', path.join(RESOURCES_DIR, 'ffprobe'));

  } catch (error) {
    console.error('❌ Error setting up FFmpeg:', error.message);
    process.exit(1);
  }
}

// Alternative: Use local ffmpeg if download fails
async function setupFromLocal() {
  console.log('\nTrying to copy from local installation...');

  try {
    const ffmpegPath = execSync('which ffmpeg', { encoding: 'utf8' }).trim();
    const ffprobePath = execSync('which ffprobe', { encoding: 'utf8' }).trim();

    if (ffmpegPath && ffprobePath) {
      console.log('Found local ffmpeg at:', ffmpegPath);
      console.log('Found local ffprobe at:', ffprobePath);

      // Copy binaries
      fs.copyFileSync(ffmpegPath, path.join(RESOURCES_DIR, 'ffmpeg'));
      fs.copyFileSync(ffprobePath, path.join(RESOURCES_DIR, 'ffprobe'));

      // Make executable
      fs.chmodSync(path.join(RESOURCES_DIR, 'ffmpeg'), '755');
      fs.chmodSync(path.join(RESOURCES_DIR, 'ffprobe'), '755');

      console.log('\n✅ Successfully copied local FFmpeg binaries');
      console.log('\n⚠️  Note: These are dynamically linked binaries and may not work on all systems.');
      console.log('   For better compatibility, use static builds.');
    } else {
      throw new Error('FFmpeg not found locally');
    }
  } catch (error) {
    console.error('❌ Could not copy local FFmpeg:', error.message);
    console.log('\nPlease install FFmpeg first:');
    console.log('  brew install ffmpeg');
  }
}

// Main execution
setupFFmpeg().catch(async (error) => {
  console.error('\n⚠️  Failed to download static binaries:', error.message);
  await setupFromLocal();
});