# Quark

Make videos smaller without making them look worse. Free, open source and fully offline.

- Compress by quality or to an exact file size
- Compare before and after with a slider
- Trim, resize and convert to MP4, MKV, WebM or GIF
- Extract audio to MP3, M4A or WAV
- Your original video is never changed

## Install

1. Download the latest `-setup.exe` from [Releases](../../releases/latest).
2. Run it. If Windows shows "Windows protected your PC", choose **More info**, then **Run anyway**. The warning appears because the app has no paid certificate.

Works on 64-bit Windows 10 and 11.

## Which settings should I use?

| I want to | Choose |
|---|---|
| Keep it looking the same | High quality |
| Save space on most videos | Balanced |
| Fit an email or upload limit | Target size |
| Share with someone on an old device | "Plays everywhere" |

Always compress from the original video. Compressing the same video repeatedly makes it look worse each time.

## Build it yourself

You need Node.js 22.12+, Rust, and Visual Studio Build Tools with C++.

    npm install
    npm run setup
    npm run tauri icon assets/icon.svg
    npm run tauri dev

GitHub Actions also builds an installer on every push to `main`.

See [BUILD.md](BUILD.md) for the architecture and design.

## Licence

GPL-3.0-or-later. Uses [FFmpeg](https://ffmpeg.org). See [THIRD_PARTY.md](THIRD_PARTY.md).
