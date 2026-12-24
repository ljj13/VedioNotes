# VedioNotes

一个基于 **Rust + Rune** 的原生 GPU 加速桌面应用（支持 CPU 软件渲染回退），用于将本地音视频或抖音、Bilibili、YouTube 链接整理为可检索的结构化核心提炼笔记。

自 `v0.1.0` 起，VedioNotes 已完成从 Tauri 2 + React + TypeScript + WebView2 到原生 Rust + Rune 架构的全面重构：零 Node.js、零 WebView2、零 JS 运行时，界面与后端同进程共享 Rust 类型。

## 核心功能

- **多源输入**：原生文件选择或拖放本地音视频（保留完整路径），或粘贴抖音、Bilibili、YouTube 链接。
- **字幕优先策略**：对 Bilibili / YouTube 优先获取可用的带时间字幕；无字幕或解析失败时再提取/下载音频并交给所选转写档。
- **本地与云端语音转写**：
  - 本地 CPU：`SenseVoice`（按需下载 `sherpa-onnx` `v1.13.2` + int8/float32 模型，含 SHA-256 校验与续传）
  - 本地 GPU / CPU：`whisper.cpp` `v1.8.3`（Windows 包内置 CPU 运行组件；NVIDIA 可在设置中按需下载官方 CUDA 12.4 运行时；支持 `tiny`/`base`/`small`/`medium`/`large-v3-turbo`）
  - 在线 ASR：腾讯云极速版、MiMo ASR、自定义 OpenAI 兼容转写；支持设置备用转写档（腾讯云额度不足时自动切换并重试一次）及语言/超时/并发参数。
- **AI 接入与笔记生成**：
  - 「模型服务」动态服务商管理（参考 Cherry Studio）：内置轻量协议预设（OpenAI Compatible、OpenAI Responses、Anthropic Messages、Google Gemini）与自定义服务商，支持先填 API Key / Base URL 直接拉取实时模型列表。
  - 24 小时隔离持久化模型缓存（按服务商/协议/Base URL/凭据摘要隔离，不存明文密钥），支持手动刷新、失败保留旧缓存、分页、超时取消与手动添加模型。
  - 模型能力自动分类（对话 / 多模态 / Embedding / Rerank / TTS / ASR / 图像生成 / 未知），支持手动修正，默认自动跳过 `mimo-v2-tts` 等非文本总结模型。
  - 支持 9 种笔记风格与提示词正文原地编辑 / 恢复默认。
  - 支持向量与重排（语义检索）、联网检索（同篇问答显式启用）、TTS 语音合成、笔记配图、受控本地智能体运行。
- **笔记库、Markdown 与同篇问答**：
  - SQLite 持久化历史记录、标签编辑与过滤、排序、关键词与语义检索、异步关键截图预览。
  - 原生 Markdown 渲染（支持语法高亮、代码复制与外链安全校验打开）。
  - 同篇笔记内 AI 问答（仅使用当前笔记 Markdown 与转写上下文，不跨笔记泄漏），支持显式开启联网检索结果卡片。
- **外观、窗口、任务与数据管理**：
  - OpenCode / Zed / Linear / VS Code 风格原生一体化界面：自绘 38pt 标题栏融合主题、固定位置侧边栏切换按钮、无过冲 `EaseOut` 平滑过渡动画（侧边栏 150ms、页面 100ms、悬停 80ms、弹窗 150ms、开关 120ms）、可拖动调整宽度与折叠记忆、统一矢量图标体系、浅色 / 深色 / 跟随系统主题、紧凑密度、减少动画、后台任务退出确认与高 DPI 缩放。
  - 常用快捷键：`Ctrl+B` 折叠/展开侧边栏、`Ctrl+,` 打开设置、`Esc` 关闭弹窗与菜单。
  - 设置页采用左侧分组垂直导航；SenseVoice `Int8` 与 `Float32` 可同时安装。点击版本即可保存首选模型，未安装时显示「已选择 · 待下载」。在 CPU 模式下，所选模型、运行时和词表全部校验通过后自动启用；笔记阅读器采用 Notion 风格排版与图标工具栏 + 更多菜单。
  - 独立任务记录页（搜索、刷新、长列表流畅滚动、重试与取消）。
  - 支持 Markdown / HTML / 纯文本三格式导出、默认目录与导出偏好恢复、按类别清理缓存、64 KiB 尾部日志查看与清空、旧版数据/凭据迁移与危险操作二次确认。
  - 凭据安全存储：Windows 沿用凭据管理器（兼容旧凭据）；Linux 使用系统 Secret Service（D-Bus）。
  - 内置手动检查 GitHub Releases 更新（支持安全打开 `release_url`）。

## 平台支持与安装

| 平台 | 发行包 | 说明 |
| --- | --- | --- |
| Windows x86_64 (MSVC) | `VedioNotes-0.1.2-windows-x86_64-msvc.zip` | 官方 MSVC ABI，体积最小；与内置 `whisper-cli` 编译链一致 |
| Windows x86_64 (GNU) | `VedioNotes-0.1.2-windows-x86_64-gnu.zip` | MinGW-w64 GNU 构建；主程序仅链接 `msvcrt.dll`，不依赖 `VCRUNTIME140.dll`（使用内置 `whisper-cli` 时仍需 VC++ 运行库） |
| Linux x86_64 | `VedioNotes-0.1.2-linux-x86_64.tar.gz` | 原生 x86_64 二进制（X11/Wayland 运行时按需加载，无 GPU 时自动回退 CPU 软件渲染） |

### 解压即用说明

1. 从 [GitHub Releases](https://github.com/ljj13/VedioNotes/releases/latest) 下载对应平台压缩包及 `SHA256SUMS.txt` 并校验摘要。
2. 解压至任意可写目录（Windows 建议避免 `Program Files` 受限目录）。
3. 发行包内 `binaries/` 目录已随包提供：
   - **Windows**：`ffmpeg.exe` 及 LGPL v3 动态库（`BtbN/FFmpeg-Builds` `n8.1`）、独立版 `yt-dlp-x86_64-pc-windows-msvc.exe`（`2026.12.12`）、`whisper-cli-x86_64-pc-windows-msvc.exe` 及 `whisper.dll` / `ggml*.dll`（`v1.8.3` CPU）。
   - **Linux**：静态链接 `ffmpeg`（`BtbN/FFmpeg-Builds` `n8.1` LGPL v3）、独立版 `yt-dlp`（`2026.12.12`）。`whisper-cli` 可按需通过系统包管理器安装或从 `ggml-org/whisper.cpp` 编译后加入 `PATH`。
4. **Windows 运行库提醒**：MSVC 版 `VedioNotes.exe` 及两套 Windows 包内附的 `whisper-cli`（MSVC 编译）依赖 [Microsoft Visual C++ 2015–2022 Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe)（`VCRUNTIME140.dll` / `MSVCP140.dll` / `VCOMP140.DLL`）；若系统尚未安装请先安装。
5. **Linux 运行环境提醒**：需要 glibc x86_64 环境及 X11（或 XWayland）显示环境；凭据持久化需要 D-Bus Secret Service（如 `gnome-keyring` 或 `kwallet`）。
6. 直接运行 `VedioNotes.exe`（Windows）或 `./VedioNotes`（Linux）。

## 快速使用

1. 启动应用，从左侧导航进入「设置」。
2. 在「语音转文字」中选择 CPU（SenseVoice）、GPU（whisper.cpp）或在线转写模式；按需下载本地模型或配置云端 API Key。
3. 在「AI 接入」中选择服务商与模型，填写凭据并点击「保存并启用」。
4. 返回「新建提炼」，拖入本地音视频或粘贴抖音、Bilibili、YouTube 链接，选择笔记风格并按需勾选关键截图。
5. 点击「开始提炼」，完成后可在结果页复制、另存为或调用 TTS / 配图；历史笔记可在「笔记库」中检索、编辑标签及发起同篇问答。

## 支持格式与数据边界

- **本地视频**：`.mp4`、`.mov`、`.mkv`、`.webm`
- **本地音频**：`.mp3`、`.m4a`、`.wav`、`.aac`、`.flac`、`.ogg`、`.opus`
- **在线链接**：抖音、Bilibili、YouTube（可选在「设置 → 数据管理」中手动配置平台 Cookie，仅存系统凭据库，匿名失败后才启用）
- **配置与数据隔离**：配置档 JSON 不包含任何 API Key 或 Cookie；日志采用脱敏 JSONL 格式（2 MiB 轮换），不记录密钥、Cookie、签名 URL 或转写正文。
- **渲染后端**：Windows 使用 DX12（无硬件 GPU 时回退 WARP / `CpuPainter`）；Linux 使用 Vulkan / GLES（无 GPU 时自动回退 CPU 渲染）。
- **外部链接安全**：仅允许打开 `http` / `https` / `mailto` 协议链接。

## 架构概览

```text
VedioNotes/
├── Cargo.toml                     # Workspace（固定 Rune rev，profile.release: opt-level="z", lto="fat"）
├── crates/
│   ├── vedionotes-core/           # 平台无关核心后端（零 UI/Tauri/Rune 依赖）
│   │   ├── assets/                # 压缩内置 models-dev-standard.json.gz
│   │   └── src/                   # commands、providers、services、SQLite 存储、凭据抽象、更新检查
│   └── vedionotes-desktop/        # 原生 Rust + Rune 桌面端（37 个 .rs 文件）
│       ├── build.rs               # Windows icon.ico 资源嵌入（llvm-rc / windres）与 rustc 版本注入
│       └── src/
│           ├── state/             # 应用状态拆分（mod/nav/task/library/settings）
│           ├── actions/           # 异步动作拆分（mod/notes/tasks/settings/capabilities/storage）
│           ├── views/             # 概览/新建/进度/结果/错误/笔记库/问答/任务/设置（外观/转写/AI/数据/关于）
│           ├── events.rs          # 同进程 EventSink 桥接
│           ├── icons.rs           # 统一矢量 SVG 图标与官方 Logo 位图
│           ├── scenes.rs          # 无头场景与回归数据（tooling 特性）
│           └── theme.rs           # 主题令牌（浅色/深色/跟随系统）
├── scripts/
│   ├── build-linux.sh             # Linux 原生构建脚本
│   ├── build-windows-msvc.sh      # Windows MSVC 交叉编译脚本（clang-cl + lld-link + xwin）
│   └── build-windows-gnu.sh       # Windows MinGW-w64 GNU 交叉编译脚本
├── binaries/                      # Windows whisper.cpp v1.8.3 CPU 组件与清单（不含大型 FFmpeg/yt-dlp）
├── icons/                         # 应用图标（icon.ico / icon.png）
├── screenshots/                   # 无头渲染验证截图（29 张 v0.1.1 新版 + script-final.png）
├── docs/licenses/                 # 第三方许可证文本
├── THIRD_PARTY_NOTICES.md         # 第三方组件来源与许可声明
└── TASK_REPORT.md                 # 重构、优化、验证与发布工程报告
```

> 固定 Rune 依赖：`https://github.com/anomalyco/rune` rev `5a46d97f3f24d902425a96113798dfad66c4494f`（无 vendored fork，无 `[patch.crates-io]`）。

## 从源码构建

### 环境要求

- Rust 工具链（本版使用 `rustc 1.100.0` 验证）
- 仓库不提交大型预编译二进制文件（FFmpeg、独立版 `yt-dlp`）。源码运行或自行打包时，请将官方 `ffmpeg` / `yt-dlp` 放入 `binaries/` 或系统 `PATH`（注：仓库内 `binaries/yt-dlp-x86_64-pc-windows-msvc.exe` 为历史开发机残留的 39 KB `uv` 启动器，请勿直接分发，应替换为官方独立版 `yt-dlp.exe`）。

### 构建命令

```bash
# Linux 原生正式发行版（不含 tooling 开发工具）
./scripts/build-linux.sh

# Linux 带无头测试与截图工具
./scripts/build-linux.sh --tooling

# Windows x86_64 MSVC 交叉编译（需 clang-cl、lld-link、llvm-lib、llvm-rc 及 xwin sysroot）
./scripts/build-windows-msvc.sh

# Windows x86_64 MinGW-w64 GNU 交叉编译（需 mingw-w64 及 x86_64-pc-windows-gnu target）
./scripts/build-windows-gnu.sh
```

### 运行测试

```bash
# 核心后端单元测试
cargo test -p vedionotes-core --lib

# 桌面端无头 UI 与交互回归测试
cargo test -p vedionotes-desktop --features tooling
```

## 已知限制

- Linux 发行包未预置 `whisper-cli`（`ggml-org/whisper.cpp` 官方未提供 Linux 预编译二进制），如需本地 Whisper 请自行安装或编译后放入 `PATH`。
- 发行构建在 Linux 云环境交叉编译并完成无头渲染、`Xvfb`、PE/ELF 静态校验与 DLL/符号审计；**Windows 10/11 真机运行、硬件 GPU（DX12/Vulkan/Metal）、真实 IMM32/TSF 中文输入法、`IFileDialog`、Credential Manager 旧凭据迁移、macOS 原生编译及真实外网下载/LLM API 端到端链路**仍待真机进一步验收。
- 当前版本不含逐帧视觉分析、跨笔记 RAG、浏览器扩展、快手支持或原始媒体归档。

## 第三方声明

详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。包括 `anomalyco/rune`（UI 引擎）、`FFmpeg-Builds/FFmpeg-Builds`（FFmpeg n8.1，GNU LGPL v3）、`yt-dlp`（2026.12.12，源码为 Unlicense，官方 PyInstaller 独立可执行文件合并许可为 **GPLv3+**）、`whisper.cpp`（v1.8.3，MIT）、`sherpa-onnx`（按需下载，Apache-2.0）、`Evil0ctal/Douyin_TikTok_Download_API`（Apache-2.0 改写移植）、`JefferyHcool/BiliNote`（MIT 只读参考）以及 `ILoveBingLu/CipherTalk`（CC BY-NC-SA 4.0，`models-dev-standard.json.gz` 与设置结构参考）。

## 自动构建与发布

推送 `v*` 标签（或在 Actions 中手动触发 `workflow_dispatch` 并指定已有标签）将自动运行 [`.github/workflows/release.yml`](.github/workflows/release.yml)，在 GitHub Hosted Runner 上并行构建 Windows MSVC、Windows MinGW-w64 GNU、Linux x86_64 发行包，下载并校验固定版本的 FFmpeg / yt-dlp / whisper-cli 与许可证文本，生成 `SHA256SUMS.txt`，上传至 GitHub Release 并在发布后重新下载校验摘要。
