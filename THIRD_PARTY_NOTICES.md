# Third-party notices

## Rune UI Framework

VedioNotes `v0.1.0`–`v0.1.3` uses [anomalyco/rune](https://github.com/anomalyco/rune) (pinned rev `5a46d97f3f24d902425a96113798dfad66c4494f`, crates `rune`, `rune-kit`, `rune-theme-opencode`) as its native GPU-accelerated UI engine with CPU software rendering fallback. Please refer to the upstream repository for its applicable license terms.

## Lobe Icons (AI Brand Vector Icons)

Starting in `v0.1.3`, VedioNotes bundles sanitized static SVG brand icons from [lobehub/lobe-icons](https://github.com/lobehub/lobe-icons) (`packages/static-svg/icons/`) under `crates/vedionotes-desktop/assets/brand-icons/` for offline rendering of AI provider, model-family, and transcription engine logos.

Copyright © 2023–present LobeHub. Licensed under the **MIT License**. Upstream source and license text: [lobehub/lobe-icons LICENSE](https://github.com/lobehub/lobe-icons/blob/master/LICENSE).

Additional component icons bundled under `crates/vedionotes-desktop/assets/brand-icons/`:
- `python-color.svg` from [devicons/devicon](https://github.com/devicons/devicon) (MIT License, Copyright © 2015 Konpa).
- `ffmpeg.svg` from [simple-icons/simple-icons](https://github.com/simple-icons/simple-icons) (CC0 1.0 Universal).

## BiliNote

This product's workbench design was informed by [JefferyHcool/BiliNote](https://github.com/JefferyHcool/BiliNote), reviewed at shallow reference commit `6d67e5a76a2c8da1dd73067943d39021ed137c26` (2026-06-23).

BiliNote is licensed under the MIT License, Copyright © 2024 Jeffery Huang. Its repository was used as read-only reference material; no BiliNote runtime or source code was copied into this project.

The applicable license text and source are available in the [BiliNote repository](https://github.com/JefferyHcool/BiliNote).

## Douyin X-Bogus signing

The Rust fallback signer in `crates/vedionotes-core/src/services/douyin_native.rs` is a modified
port of the X-Bogus implementation from
[Evil0ctal/Douyin_TikTok_Download_API](https://github.com/Evil0ctal/Douyin_TikTok_Download_API).
It is used only after the public Douyin share-page route cannot provide media data.

Copyright © 2021 Evil0ctal. Licensed under the Apache License, Version 2.0.
The upstream copyright header, license terms, and source are available in the
[upstream repository](https://github.com/Evil0ctal/Douyin_TikTok_Download_API/blob/main/LICENSE).

## FFmpeg (Release Archives Only — Not Committed to Git)

The `v0.1.0` release archives bundle unmodified FFmpeg **n8.1** LGPL builds from [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds) (formerly `BtbN/FFmpeg-Builds`, immutable release tag **`autobuild-2026-12-22-12-44`**, `n8.1.4-43-gfc652537fd`):

- **Windows x86_64** (`ffmpeg.exe` + dynamically linked `avcodec-62.dll`, `avdevice-62.dll`, `avfilter-11.dll`, `avformat-62.dll`, `avutil-60.dll`, `swresample-6.dll`, `swscale-9.dll`):
  - Source archive: `https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-22-12-44/ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-shared-8.1.zip`
  - Archive SHA-256: `19bcd5be9beb28c6dc9574bf9305c69132b265c23105ad576f5e7e4e95d4883f`
- **Linux x86_64** (static `ffmpeg` executable):
  - Source archive: `https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-22-12-44/ffmpeg-n8.1.4-43-gfc652537fd-linux64-lgpl-8.1.tar.xz`
  - Archive SHA-256: `9d8fd7411b0cced9291438a3d15adad3176ddc1a4ba7b51884d4ce3111e77240`

FFmpeg is invoked strictly as an external subprocess and is not statically or dynamically linked into `VedioNotes`. These builds are licensed under the **GNU Lesser General Public License, Version 3 (LGPL-3.0)**. The full license text is included in the release archives as `binaries/FFMPEG_LICENSE.txt`. Corresponding FFmpeg source code and build scripts are available from [FFmpeg](https://ffmpeg.org/download.html) and [FFmpeg-Builds/FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds).

## yt-dlp (Release Archives Only — Not Committed to Git)

The `v0.1.0` release archives bundle unmodified official PyInstaller-packaged standalone executables from [yt-dlp/yt-dlp](https://github.com/yt-dlp/yt-dlp) release **`2026.12.12`**:

- **Windows x86_64** (packaged at `binaries/yt-dlp-x86_64-pc-windows-msvc.exe`):
  - Source URL: `https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe`
  - SHA-256: `4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6`
- **Linux x86_64** (packaged at `binaries/yt-dlp`):
  - Source URL: `https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux`
  - SHA-256: `57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a`

**License clarification (GPLv3+ combined executable):** While `yt-dlp`'s own source code is released into the public domain under **The Unlicense**, the official PyInstaller-bundled standalone executables (`yt-dlp.exe` and `yt-dlp_linux`) incorporate third-party GPLv3+ licensed components; as stated by upstream `yt-dlp`, the **combined standalone executables are licensed under the GNU General Public License, Version 3 or later (GPLv3+)**. VedioNotes invokes `yt-dlp` strictly as an independent external subprocess (not linked into `VedioNotes`). Release archives include:

- `binaries/YT_DLP_GPLv3.txt` (GNU GPL v3 full text, SHA-256 `8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903`)
- `binaries/YT_DLP_THIRD_PARTY_LICENSES.txt` (upstream `yt-dlp` bundled third-party licenses, SHA-256 `510233b06ab5222b087d3384ac82ee3f369fde9991fb71e08175d88b72383584`)
- `binaries/YT_DLP_UNLICENSE.txt` (`yt-dlp` source Unlicense text, SHA-256 `7e12e5df4bae12cb21581ba157ced20e1986a0508dd10d0e8a4ab9a4cf94e85c`)

Corresponding `yt-dlp` source code is available at [yt-dlp/yt-dlp release 2026.12.12](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12); upstream maintainers also provide bundled third-party source code upon request (`maintainers@yt-dlp.org`). Note: the source repository's `binaries/yt-dlp-x86_64-pc-windows-msvc.exe` (39 KB) is a legacy local `uv` trampoline and is **not** shipped in release archives.

## whisper.cpp

The Windows release archives bundle the Windows x64 CPU `whisper-cli` executable and
runtime DLLs from `ggml-org/whisper.cpp` **v1.8.3**: upstream asset
`whisper-bin-x64.zip`, sidecar `whisper-cli-x86_64-pc-windows-msvc.exe`, and
`ggml-base.dll`, `ggml-cpu.dll`, `ggml.dll`, and `whisper.dll`. `whisper.cpp` is
licensed under the MIT License. The exact pinned source URL and SHA-256 values
are recorded in `binaries/whisper-cli.UPSTREAM.md`.

Copyright (c) 2023 Georgi Gerganov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## sherpa-onnx

SenseVoice CPU transcription uses the optional Windows x64 `sherpa-onnx` non-streaming ASR executable. The application does not bundle this runtime in source control or in the base release archives: it is downloaded only after the user explicitly selects the CPU component in Settings. The production manifest pins runtime version `v1.13.2`, the official GitHub release URL, expected byte length and SHA-256 in `crates/vedionotes-core/src/sensevoice_models.rs`.

`sherpa-onnx` is provided by the k2-fsa project under the Apache License 2.0. Upstream source and license: [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and [Apache-2.0 license text](https://github.com/k2-fsa/sherpa-onnx/blob/master/LICENSE).

## SenseVoice model assets

CPU transcription optionally downloads SenseVoice-compatible ONNX model files and `tokens.txt` from the pinned Hugging Face repository, with a ModelScope mirror used only after the primary model request fails. The int8 and float32 model URLs, tokens URLs, expected lengths and digests are fixed in `crates/vedionotes-core/src/sensevoice_models.rs`; the assets are not bundled and are obtained only by an explicit user action.

The upstream SenseVoice source project is published by FunAudioLLM under the MIT License. The referenced model repository identifies the weights under the FunASR Model License 1.0. Users should review the applicable upstream model card and license before downloading or redistributing model assets:

- [FunAudioLLM/SenseVoice](https://github.com/FunAudioLLM/SenseVoice)
- [SenseVoice source license](https://github.com/FunAudioLLM/SenseVoice/blob/main/LICENSE)
- [Pinned sherpa-onnx SenseVoice model repository](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17)
- [FunASR Model License 1.0](https://www.modelscope.cn/models/iic/SenseVoiceSmall/file/view/master?fileName=LICENSE)

## CipherTalk models.dev catalog snapshot (optional AI provider catalog data)

The derived file `crates/vedionotes-core/assets/models-dev-standard.json.gz` was generated offline from the bundled catalog snapshot at `CipherTalk/electron/assets/models-dev.json` in the locally reviewed CipherTalk source tree.

- CipherTalk project: `ILoveBingLu/CipherTalk`
- CipherTalk license: Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International (CC BY-NC-SA 4.0)
- Reviewed source snapshot SHA-256: `3050E7FD25D6CB1C5E9E067C7AC9224DE123DB9899ABAB7E8377843EC8887F92`
- Derived scope: 116 providers using OpenAI Compatible, OpenAI Responses, Anthropic, or Google protocols; 3,926 associated model records
- Transformation: deterministic filtering, base-URL normalization, and summary-eligibility annotation; no network fetch is performed by the generator or normal application startup

Provider names, model identifiers, capability metadata, documentation URLs, and pricing metadata remain attributable to their respective upstream providers and the models.dev data source. Inclusion in the catalog does not imply endorsement or bundled access credentials. Users remain responsible for provider terms, account eligibility, and API charges.

## CipherTalk Settings design & structure reference

In earlier Tauri releases (prior to `v0.1.0`), the React settings UI selectively ported five pages from [ILoveBingLu/CipherTalk](https://github.com/ILoveBingLu/CipherTalk) at source commit `b5b580c5af7672a729a0c7fc10b8b1511fe6d478`. In `v0.1.0`, the entire desktop UI was rewritten natively in Rust + Rune (`crates/vedionotes-desktop/src/views/settings/`); the five-section settings layout and information architecture remain informed by that earlier adaptation.

License: Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International (CC BY-NC-SA 4.0). Copyright © 2026 ILoveBingLu. The full license text is available at `docs/licenses/CipherTalk-CC-BY-NC-SA-4.0.txt` and at [creativecommons.org/licenses/by-nc-sa/4.0/legalcode](https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode).
