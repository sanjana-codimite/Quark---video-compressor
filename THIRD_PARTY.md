# Third-party software

Quark is licensed under GPL-3.0-or-later. It includes or uses the work of the projects below.

## FFmpeg 9.1

Quark runs `ffmpeg.exe` and `ffprobe.exe` as separate programs to read and write videos.

| | |
|---|---|
| Licence | GNU General Public License, version 3 |
| Built by | [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) |
| Exact download | [ffmpeg-9.1-full_build-shared.zip](https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-full_build-shared.zip) |
| SHA-256 | `d010a19b78d5eae62dca8d4c7f195acd56dae8ed6fb85f72821edd9437da2898` |
| Source commit | <https://github.com/FFmpeg/FFmpeg/commit/74e4393595> |
| Project | <https://ffmpeg.org> |

The full licence text is installed with the app as `ffmpeg/LICENSE.txt`.

Main libraries inside this build of FFmpeg:

| Library | Used for | Licence |
|---|---|---|
| [x264](https://www.videolan.org/developers/x264.html) | H.264 video | GPL-2.0-or-later |
| [x265](https://bitbucket.org/multicoreware/x265_git) | H.265 video | GPL-2.0-or-later |
| [SVT-AV1](https://gitlab.com/AOMediaCodec/SVT-AV1) | AV1 video | BSD-3-Clause-Clear, with the AOM Patent License 1.0 |
| [Opus](https://opus-codec.org) | Opus audio | BSD-3-Clause |
| [LAME](https://lame.sourceforge.io) | MP3 audio | LGPL-2.0-or-later |
| [zimg](https://github.com/sekrit-twc/zimg) | HDR to SDR conversion | WTFPL |

## Interface

| Project | Used for | Licence |
|---|---|---|
| [Inter](https://rsms.me/inter/) | Font | SIL Open Font License 1.1 |
| [Lucide](https://lucide.dev) | Icons | ISC |
| [React](https://react.dev) | Interface | MIT |
| [Zustand](https://github.com/pmndrs/zustand) | Interface state | MIT |
| [Tailwind CSS](https://tailwindcss.com) | Styling | MIT |

## App shell

| Project | Used for | Licence |
|---|---|---|
| [Tauri](https://tauri.app) | Window, installer and app framework | MIT or Apache-2.0 |
| [Tokio](https://tokio.rs) | Running FFmpeg in the background | MIT |

## If you share Quark

Anyone who shares this app must also make the matching source code available, including the source code of FFmpeg. The links above point to the exact version that is used.

H.264 and H.265 are covered by patents in some countries.
