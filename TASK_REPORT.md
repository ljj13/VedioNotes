# VedioNotes 原生 Rust + Rune 桌面重构与 v0.1.0 正式发布报告（TASK_REPORT）

- **目标版本与分支**：`v0.1.0`（`main` 已通过 fast-forward 完整合入 `opt/build-optimization` `2664a34` 与 `refactor/rune-native` `888dab6` 并发布正式 Release；原开发分支 `opt/build-optimization` 与 `refactor/rune-native` 均保留未删除）
- **参考架构**：`anomalyco/opencode` v2.6.0（SHA `9399e28ed575268f8fedd04d790b7c32c0352b54`）、`anomalyco/opencode-rune`、`anomalyco/rune`
- **固定 Rune 版本**：`https://github.com/anomalyco/rune` rev `5a46d97f3f24d902425a96113798dfad66c4494f`（零 vendored fork、零 `[patch.crates-io]`）
- **统一发行编译参数**：`[profile.release]` 统一采用 `opt-level = "z"`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "symbols"`（`--no-default-features`）；保留 `[profile.release-quick]` 供开发迭代
- **构建与工具链**：`rustc 1.100.0 (0ef1bc386 2026-11-09)`，Ubuntu 24.04 x86_64（4 CPU / 15 GiB RAM）；MSVC 交叉编译 `xwin 0.10.0` + `clang-cl` + `lld-link` + `llvm-rc`；MinGW-w64 `x86_64-w64-mingw32-gcc (GCC) 13-win32` + `GNU windres 2.41.90.20240122`

---

## 1. GitHub 推送、分支合并与发布准备状态

### 1.1 推送与 fast-forward 合并

| 检查项 | 实测结果 |
| --- | --- |
| 远程仓库 `origin` | `https://github.com/ljj13/VedioNotes.git`（fetch & push） |
| 历史 HTTP 403 问题 | 已于重新授权 GitHub 应用读写权限后彻底解决 |
| `refactor/rune-native` 推送 | 已成功推送至 `origin/refactor/rune-native`（原 `888dab6`） |
| 祖先关系检查 | `main (5530d48)` ⊆ `opt/build-optimization (2664a34)` ⊆ `refactor/rune-native (888dab6)` |
| 合并方式 | 纯 **fast-forward** 合并至 `main`（完整保留线性提交历史，无额外 merge commit） |
| 原分支保留 | 本地 `opt/build-optimization` 与本地/远端 `refactor/rune-native` 均保留未删除 |
| 版本一致性 | Workspace `Cargo.toml` 版本为 `0.1.0`；`vedionotes-core` / `vedionotes-desktop` 继承 `version.workspace = true`，`app_update.rs` 与关于页均读取 `CARGO_PKG_VERSION` |

### 1.2 历史离线 Git Bundle 备援记录

在授权恢复前生成的 `vedionotes-refactor-rune-native.bundle`（13 MiB，含 `main`/`opt/build-optimization`/`refactor/rune-native` 至 `888dab6`）已通过 `git bundle verify` 与独立目录克隆校验；现 GitHub 已恢复正常推送与 Release 发布，不再依赖离线 bundle。

---

## 2. 架构、模块化与功能完备度

### 2.1 整体架构与模块拆分

| 维度 | 旧版（Tauri 2 + React + WebView2） | 新版（Rust + Rune Native） |
| --- | --- | --- |
| Workspace | `src/` + `src-tauri/` | `crates/vedionotes-core`（21,734 行，零 UI/Tauri/Rune 依赖）+ `crates/vedionotes-desktop`（37 个 `.rs` 文件，11,469 行 + `build.rs` 90 行） |
| 通信与事件 | 107 个 `#[tauri::command]` JSON IPC | 同进程原生 Rust 类型共享 + `Dispatcher` / `mpsc` / `rune::Waker` + 平台无关 `EventSink` trait |
| 凭据存储 | Windows `keyring` 硬绑定 | Windows 保留 `keyring`（兼容旧凭据）；非 Windows 使用 `rune::credentials::Credentials::system()` |
| 前端与运行时 | `node_modules` 308–321 MB + WebView2 | 彻底移除（0 JS / 0 Node / 0 WebView2） |

已完成超大文件拆分：`state.rs` → `state/{mod,nav,task,library,settings}.rs`、`actions.rs` → `actions/{mod,notes,tasks,settings,capabilities,storage}.rs`、`settings/transcription.rs` → `settings/transcription/{mod,cpu,gpu,online}.rs`、`settings/ai.rs` → `settings/ai/{mod,llm,capabilities,prompts}.rs`。同步修复 `El::pin` 参数顺序（Toast 移至右下角、后台任务胶囊跟随侧栏动态定位左下角）、模型标签滚动裁剪、陈旧笔记闪现及 `LocalModelState::Ready` 类型匹配。

### 2.2 功能补齐对照矩阵（对照旧版 `opt/build-optimization`）

| 功能项 | 实现 | 状态 |
| --- | --- | --- |
| Markdown 外链安全打开 | `Markdown::on_link_tx` + `tx.open_url_then` + `is_safe_external_url`（仅放行 `http`/`https`/`mailto`） | 已补齐并验证 |
| 提示词正文编辑与默认加载 | `settings/ai/prompts.rs`：`update_note_style` + `get_builtin_note_style_default` | 已补齐并验证 |
| 备用转写档与在线 ASR 参数 | `settings/transcription/online.rs`：`set_fallback_transcription_profile`、编辑配置档、语言/超时/并发 | 已补齐并验证 |
| 笔记标签 / 排序 / 筛选 / 语义检索 / 截图预览 | `views/library.rs`：`set_note_tags`、`mark_note_opened`、`LibrarySort`、标签过滤、`index_note`/`semantic_search`、`ImageCache::file` + `SurfaceFit::Fill` | 已补齐并验证（截图加载待含图样本真机验收） |
| 大模型目录搜索与自定义配置档 | `settings/ai/llm.rs`：3,926 模型搜索、`base_url_override`、可点击 `discovered_models`、`save_summary_profile` | 已补齐并验证 |
| 凭据显式查看与安全复制 | `reveal_summary_profile_credential` / `reveal_tts_credential`；切换页面自动清空；`copy_secret(..., 30s)` | 已补齐 |
| QA 联网检索卡片 | `views/qa.rs`：显式调用 `web_search` 并展示可点击外链结果 | 已补齐并验证 |
| 结果页复制正文 / TTS / 配图 | `views/result.rs`：`tx.copy`、`synthesize_speech`、`generate_note_image` + `tx.open_path` | 已补齐 |
| 本地智能体受控运行 | `settings/ai/capabilities.rs`：`run_local_agent` 测试与输出 | 已补齐 |
| 任务搜索 / 导出恢复默认 / 缓存明细 / 日志大小 / 迁移取消 / 更新外链 / 旧凭据提示 | `tasks.rs`、`data.rs`、`about.rs`、`settings/mod.rs` | 已补齐 |
| 全局危险操作确认弹窗 | `ConfirmAction` 覆盖删除笔记/配置档/模型/CUDA/SenseVoice/风格/Cookie、全部清缓存与清空日志 | 已补齐并验证 |
| Windows 图标嵌入 | `crates/vedionotes-desktop/build.rs`（MSVC `llvm-rc` & GNU `windres` 嵌入 `icons/icon.ico`） | 已补齐并校验 `.rsrc` |
| 默认启动页差异 | 旧版默认 `'create'`，新版默认 `Route::Home` 概览页（可一键直达新建） | 保留优化设计 |

---

## 3. GPU 加速与 CPU 回退完整性核验（正式版 `--no-default-features`）

针对依赖与特性裁剪（移除 `chrono`、`serde_json`、`rune` 默认 `devtools`/`json`/`ico`/`layer-effects`/显式 `uber-shaders`、`rune-kit` 的 `menu`/`shell-layout`/`table`，启用 `rune-theme-opencode/slim-web-icons`），通过 `cargo tree`、二进制符号及真实运行日志完成核验：

| 检查项 | Linux x86_64 正式版 | Windows MSVC 正式版 | Windows GNU 正式版 |
| --- | --- | --- | --- |
| `rune` 实际启用特性 | `a11y-tree,accessibility,animated-icons,app-drag,cpu-boot,css-grid,dbus,desktop-shell,full-runtime,gles,icons,jpeg,json,memory-inspect,native-file-dialog,partial-damage,png,retained-paint,svg,svg-raster,terminal-grid,text-edit,text-full,text-selection,uber-shaders,virtual-list,webp,x11` | 与左侧相同（无 Linux 专属 `gles`） | 与 MSVC 一致（`cfg(windows)`） |
| 开发工具隔离 | `rune-preview` 已完全移除（`cargo tree -i rune-preview` 无匹配） | 已移除 | 已移除 |
| GPU 硬件渲染后端 | 含完整 `rune-gpu/src/vulkan/*`（实例/分配器/交换链/描述符/流水线缓存/`vulkan_icd/discovery.rs`）及 `gles` | 含完整 `rune-gpu/src/dx12/*`（`d3d12.dll` / `dxgi.dll` / `dcomp.dll` DirectComposition / DXGI 交换链） | 含完整 `rune-gpu/src/dx12/*`（`d3d12.dll` / `dxgi.dll` / `dcomp.dll`） |
| CPU 软件回退 | `cpu-boot` 启用；`Xvfb` 实测启动 stderr 输出：`the window stays on the CPU renderer: no GPU adapter available` | `cpu-boot`（`CpuPainter`）与 DXGI `WARP` 软件适配器回退均保留 | `cpu-boot`（`rune-cpu-boot/src/raster/surface.rs`、`CpuPainter`）与 `WARP` 均保留 |

**核验结论**：此前依赖与特性裁剪**未误删**任何 GPU 硬件加速或 CPU 软件渲染回退能力（`layer-effects` 仅用于阴影/模糊，本应用未使用；24 张截图已确认圆角、边框、遮罩、语法高亮正常渲染）。

重复依赖审计（`--no-default-features -d`）：仅剩 3 组上游传递小依赖重复（`base64` `0.22.1`/`0.23.1`、`getrandom` `0.2.17`/`0.4.4`、`hashbrown` `0.14.5`/`0.17.2`）。

---

## 4. Windows MSVC 与 MinGW-w64 GNU 同参数公平对比及三平台发行产物

### 4.1 统一 Release 参数公平对比（`opt-level="z"`, `lto="fat"`, `codegen-units=1`, `panic="abort"`, `strip="symbols"`）

| 对比维度 | Windows MSVC (`x86_64-pc-windows-msvc`) | Windows MinGW-w64 GNU (`x86_64-pc-windows-gnu`) | Linux x86_64 (`x86_64-unknown-linux-gnu`) |
| --- | --- | --- | --- |
| 产物文件名 | `VedioNotes.exe` | `VedioNotes.exe` | `VedioNotes` |
| 二进制总大小 | **`25,133,568 B` (23.97 MiB)** | `25,953,792 B` (24.75 MiB)（仅多 `+820,224 B` / `+3.26%`） | `30,023,552 B` (28.63 MiB) |
| `.text` 代码段 | `0x130d8f6`（`19,978,486 B` / 19.05 MiB） | `0x133cd58`（`20,172,120 B` / 19.24 MiB） | ELF64 x86-64 stripped |
| PE / ELF 节数 | 7 sections | 11 sections（含独立 `.xdata`/`.idata`/`.CRT`） | — |
| 编译耗时（本机 4 CPU） | `7m 41s`（461s，注：含等待前次锁） | `8m 44s`（524s，干净完成） | `9m 12s`（553s，干净完成） |
| 图标资源 `.rsrc` | `61,952 B`（`0xf1d0`），类型 `[3, 14]`（`RT_ICON`、`RT_GROUP_ICON`） | `61,952 B`（`0xf1d0`），类型 `[3, 14]`（`RT_ICON`、`RT_GROUP_ICON`） | 外部 `icons/icon.png` |
| CRT / 基础运行库 | `VCRUNTIME140.dll` + 8 个 `api-ms-win-crt-*` (UCRT) | **`msvcrt.dll`**（无 `VCRUNTIME140.dll` 依赖） | `libc.so.6`、`libm.so.6`、`libgcc_s.so.1` |
| Win32 / 系统 DLL | `advapi32`, `bcrypt`, `bcryptprimitives`, `combase`, `dwmapi`, `gdi32`, `imm32`, `iphlpapi`, `KERNEL32`, `ntdll`, `ole32`, `oleaut32`, `shell32`, `shlwapi`, `uiautomationcore`, `user32`, `uxtheme`, `ws2_32` | 与左侧同组系统 DLL（`kernel32.dll`/`KERNEL32.dll` 大小写并存）；**均无 `WebView2Loader.dll`** | 运行时 `dlopen` X11/Wayland/xkbcommon/Vulkan/D-Bus |
| 兼容性与定位 | Windows 官方 ABI，体积最小（省 0.78 MiB），适合与 MSVC 编译的 sidecar/DLL 一致分发 | 纯开源 GCC 交叉工具链可复现，免 `VCRUNTIME140.dll` 与 `xwin` SDK 授权依赖；两条构建链**均保留维护** | 原生 Linux 桌面与无头 CI |

对比上一阶段（`s` + `thin`）与旧版基线：
- 旧版 Tauri `main` (`5530d48`)：`VedioNotes.exe` `21,235,200 B`（20.25 MiB）+ 外部 WebView2 + `147.5 MiB` `.lib` + `1.57 MiB` `.dll` + `321 MB` `node_modules`。
- 旧版优化 `opt/build-optimization` (`2664a34`)：`VedioNotes.exe` `8,104,448 B`（7.73 MiB）+ 外部 WebView2 + `308 MB` `node_modules`。
- Rune `70decc7` (`s`+`thin`)：Linux `40.95 MiB` / MSVC `32.17 MiB`（无图标）。
- Rune 本轮裁剪后 (`s`+`thin`)：Linux `37.48 MiB` / MSVC `30.70 MiB` / GNU `32.36 MiB`。
- Rune 最终版 (`z`+`fat`)：**Linux `28.63 MiB`（-26.7%）/ MSVC `23.97 MiB`（-25.5%）/ GNU `24.75 MiB`（-23.5% vs `s`+`thin`）**。

### 4.2 发行产物 SHA-256 与配套资源检查

| 平台二进制 | 字节数 | SHA-256 |
| --- | --- | --- |
| `VedioNotes.exe`（Windows x86_64 MSVC） | `25,133,568` | `47f28acba81ee86006576c67d8b41f94fe0c35ff6d841316fca902baf3df06df` |
| `VedioNotes.exe`（Windows x86_64 GNU） | `25,953,792` | `8f9d114a7ff702e8dd8e53fecc387e6cf06b796d5411d5e4fd043d9e35ae8ee7` |
| `VedioNotes`（Linux x86_64） | `30,023,552` | `de4af8693c6e709431d999add1a211913b85cca8f0e9bff5f11e0d15bfb8289b` |

发行包配套资源（经 `resolve_sidecar_binary` 代码核验，大型二进制**未提交**至 Git 仓库，仅由 [`.github/workflows/release.yml`](.github/workflows/release.yml) 下载校验并打包进 Release 产物）：
- **Windows 两套发行包**（`VedioNotes-0.1.0-windows-x86_64-msvc.zip` / `VedioNotes-0.1.0-windows-x86_64-gnu.zip`）内置：
  - `VedioNotes.exe`
  - `binaries/ffmpeg.exe` + 7 个 LGPL 动态库（`avcodec-62.dll`、`avdevice-62.dll`、`avfilter-11.dll`、`avformat-62.dll`、`avutil-60.dll`、`swresample-6.dll`、`swscale-9.dll`）+ `binaries/FFMPEG_LICENSE.txt`（来源：`FFmpeg-Builds/FFmpeg-Builds` `autobuild-2026-12-22-12-44` `n8.1.4-43-gfc652537fd`，GNU LGPL v3）
  - `binaries/yt-dlp-x86_64-pc-windows-msvc.exe`（来源：`yt-dlp/yt-dlp` `2026.12.12` 官方 PyInstaller 独立版 `yt-dlp.exe`；源码为 Unlicense，独立可执行文件合并许可为 **GPLv3+**，随包附 `YT_DLP_GPLv3.txt`、`YT_DLP_THIRD_PARTY_LICENSES.txt`、`YT_DLP_UNLICENSE.txt`；**已发现并替换**仓库中历史残留的 39 KB `uv` 本地路径启动器）
  - `binaries/whisper-cli-x86_64-pc-windows-msvc.exe`、`whisper.dll`、`ggml.dll`、`ggml-base.dll`、`ggml-cpu.dll`、`whisper-cli.UPSTREAM.md`（来源：`ggml-org/whisper.cpp` `v1.8.3`，MIT）
  - `binaries/SIDECARS_MANIFEST.md`、`icons/icon.{ico,png}`、`docs/licenses/CipherTalk-CC-BY-NC-SA-4.0.txt`、`README.md`、`THIRD_PARTY_NOTICES.md`、`RUN_NOTES.txt` 与包内 `SHA256SUMS.txt`
- **Linux 发行包**（`VedioNotes-0.1.0-linux-x86_64.tar.gz`）内置：
  - `VedioNotes`（+x）
  - `binaries/ffmpeg`（+x，来源：`FFmpeg-Builds/FFmpeg-Builds` `autobuild-2026-12-22-12-44` 静态构建，GNU LGPL v3）+ `binaries/FFMPEG_LICENSE.txt`
  - `binaries/yt-dlp`（+x，来源：`yt-dlp/yt-dlp` `2026.12.12` 官方 PyInstaller 独立版 `yt-dlp_linux`，合并许可 **GPLv3+**，随包附 `YT_DLP_GPLv3.txt`、`YT_DLP_THIRD_PARTY_LICENSES.txt`、`YT_DLP_UNLICENSE.txt`）
  - `binaries/SIDECARS_MANIFEST.md`、`icons/icon.png`、`docs/licenses/CipherTalk-CC-BY-NC-SA-4.0.txt`、`README.md`、`THIRD_PARTY_NOTICES.md`、`RUN_NOTES.txt` 与 `SHA256SUMS.txt`
- **剩余外部运行库提醒**：
  - **Windows**：MSVC 版 `VedioNotes.exe` 及两套包内置的 `whisper-cli`（MSVC 编译）依赖官方 **Microsoft Visual C++ 2015–2022 Redistributable (x64)**（`VCRUNTIME140.dll` / `VCRUNTIME140_1.dll` / `MSVCP140.dll` / `VCOMP140.DLL`）；GNU 主程序本身仅链接 `msvcrt.dll`，但调用 `whisper-cli` 时仍需该运行库。
  - **Linux**：官方 `whisper.cpp` `v1.8.3` 未提供 Linux 预编译二进制，需本地 Whisper 时请自行安装或编译 `whisper-cli` 并加入 `PATH`；凭据持久化需要 D-Bus Secret Service（`gnome-keyring` / `kwallet`）。

---

## 5. 测试、性能与界面截图合集

### 5.1 测试与性能摘要

- **单元测试（模拟 / 逻辑）**：`cargo test -p vedionotes-core --lib` → **14 passed, 0 failed, 1 ignored**（外网抖音用例）。
- **无头 UI / 交互测试（`rune::Runtime`）**：`cargo test -p vedionotes-desktop --features tooling` → **14 passed, 0 failed**（`0.75s`，0 warnings），覆盖中文 IME、1,000 行虚拟列表节点边界、提示词原地编辑、标签编辑与排序、备用转写档切换、确认弹窗、116 服务商 / 3,926 模型搜索、QA 联网结果卡片、外链协议安全校验、HiDPI 1x/2x 与 960×640。
- **无头脚本回归（`--script` + `--tree`）**：8 步脚本 156 帧通过（首帧 `63.38 ms`、p50 **`0.537 ms`**、p95 `5.470 ms`、静止帧 `0.008 ms`），4 项断言均为 `True`；`tooling` 版 5 次无头启动中位数 **`273.2 ms`**、峰值 RSS `76.55 MiB`。
- **正式版 Live X11（`Xvfb`，`z`+`fat`）**：空闲 RSS **`71,460 kB` (69.79 MiB)**，VmHWM **`72,424 kB` (70.73 MiB)**，11 线程，3 秒空闲 CPU **`0 ticks` (0.00%)**。
- **未验证边界**：硬件 GPU（Vulkan/DX12/Metal）帧率、Windows 真机运行（IMM32/TSF、`IFileDialog`、Credential Manager 旧凭据读写、托盘/拖放）、macOS 原生编译、真实外网下载与推理 API 调用。

### 5.2 全部 24 张界面截图合集

> 实际目录包含 `library-light.png`（1×）与 `library-light-2x.png`（2×），共计 **24 张**截图（非此前口头估算的 23 张）。已同步提供可直接预览的轮播截图合集 Artifact（`screenshot_gallery.md`）以及支持离线分类筛选/灯箱放大的 `vedionotes-screenshots-24.zip`。

| 概览（深色） | 概览（浅色） | 概览（窄屏 960×640） |
| --- | --- | --- |
| ![概览深色](screenshots/default.png) | ![概览浅色](screenshots/home-light.png) | ![窄屏概览](screenshots/home-narrow.png) |

| 新建提炼 | 提炼进度（含回退提示） | 提炼结果（Markdown/代码） |
| --- | --- | --- |
| ![新建提炼](screenshots/create-dark.png) | ![提炼进度](screenshots/progress-dark.png) | ![提炼结果](screenshots/result-dark.png) |

| 错误恢复 | 笔记库（深色） | 笔记库（浅色 1×） |
| --- | --- | --- |
| ![错误恢复](screenshots/error-dark.png) | ![笔记库深色](screenshots/library-dark.png) | ![笔记库浅色1x](screenshots/library-light.png) |

| 笔记库（浅色 2× HiDPI） | 标签编辑与筛选 | 全局删除确认弹窗 |
| --- | --- | --- |
| ![笔记库浅色2x](screenshots/library-light-2x.png) | ![标签编辑](screenshots/library-tags-dark.png) | ![确认弹窗](screenshots/confirm-modal-dark.png) |

| 同篇问答（基础） | 同篇问答（联网检索卡片） | 任务记录（搜索+虚拟滚动） |
| --- | --- | --- |
| ![同篇问答](screenshots/qa-dark.png) | ![联网检索](screenshots/qa-websearch-dark.png) | ![任务记录](screenshots/tasks-dark.png) |

| 设置 - 外观 | 设置 - 语音转文字 GPU | 设置 - 在线 ASR 与备用档 |
| --- | --- | --- |
| ![外观](screenshots/settings-appearance.png) | ![语音转文字GPU](screenshots/settings-transcription.png) | ![备用转写档](screenshots/settings-transcription-online.png) |

| 设置 - AI 目录与模型搜索 | 设置 - 提示词正文编辑 | 提示词编辑（窄屏 960×640） |
| --- | --- | --- |
| ![AI目录](screenshots/settings-ai.png) | ![提示词编辑](screenshots/settings-ai-prompts.png) | ![窄屏提示词](screenshots/prompts-narrow.png) |

| 设置 - 数据管理 | 设置 - 关于与更新 | `--script` 回归终态 |
| --- | --- | --- |
| ![数据管理](screenshots/settings-data.png) | ![关于](screenshots/settings-about.png) | ![脚本终态](screenshots/script-final.png) |

---

## 6. 遗留事项与下一轮审查建议

1. **Windows 真机与 GPU 验收**：在 Windows 10/11 真机完成 DX12 / WARP / CpuPainter、IMM32/TSF 输入法、`IFileDialog`、Credential Manager 旧凭据读写、随包 `ffmpeg.exe`/`yt-dlp`/`whisper-cli` 端到端链路与真实截图加载验证。
2. **Linux `whisper-cli` 预编译包**：如需 Linux 开箱即用本地 Whisper 转写，后续可在 CI 中以基线 x86_64 指令集构建并随包发布 `whisper-cli`。
3. **流式 token 输出与视觉细化**：后续可在 `vedionotes-core` `EventSink` 开放 delta 回调实现实时逐字流式总结；视觉层面建议统一侧栏 SVG 图标、微调浅色模式分割线对比度与高密度表单窄屏换行。
4. **macOS 与 WebAssembly**：暂待 Apple 环境补齐编译/签名验证；WASM 需后续拆分纯协议层并替换 `rusqlite`/多线 `tokio`/本地 sidecar。
5. **仓库历史文件清理（可选）**：仓库内 `binaries/yt-dlp-x86_64-pc-windows-msvc.exe`（39 KB `uv` 启动器）未随 Release 分发，后续可在确认后从源码树移除。
