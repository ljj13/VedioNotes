# VedioNotes 原生 Rust + Rune 桌面重构报告（TASK_REPORT）

- **目标分支**：`refactor/rune-native`（基于优化基线 `opt/build-optimization` `2664a34` 创建；原始基线 `main` `5530d48` 与优化基线 `opt/build-optimization` 均保持原样未修改）
- **参考架构**：`anomalyco/opencode` v2.6.0（SHA `9399e28ed575268f8fedd04d790b7c32c0352b54`）、`anomalyco/opencode-rune`、`anomalyco/rune`
- **固定 Rune 版本**：`https://github.com/anomalyco/rune` rev `5a46d97f3f24d902425a96113798dfad66c4494f`（零 vendored fork、零 `[patch.crates-io]`）
- **编译器环境**：`rustc 1.100.0 (0ef1bc386 2026-11-09)`，Ubuntu 24.04 x86_64（4 CPU / 15 GiB RAM），交叉编译 Sysroot `xwin 0.10.0`（`/home/antigravity/.xwin-sdk`）

---

## 1. 架构变化

### 1.1 重构前后对照

| 维度 | 旧版（Tauri 2 + React + WebView2） | 新版（Rust + Rune Native） |
| --- | --- | --- |
| Workspace 结构 | `src/` (React/TS/Vite) + `src-tauri/` | Cargo workspace：`crates/vedionotes-core` + `crates/vedionotes-desktop` |
| UI 技术栈 | React、TypeScript、Vite、Tailwind CSS、HeroUI、Framer Motion（90 个文件，含 880 行 `bridge.ts`） | 纯 Rust + Rune + `rune-kit` + `rune-theme-opencode`（22 个文件，8,027 行） |
| 渲染管线 | WebView2 / Chromium | 原生 GPU（Vulkan / DX12 / Metal / GLES），无 GPU 自动回退 `CpuPainter` |
| 前后端通信 | Tauri IPC 命令（107 个 `#[tauri::command]`）+ JSON 序列化 | 同进程原生 Rust 类型共享 + `Dispatcher` / `mpsc` / `rune::Waker` |
| 事件总线 | `AppHandle::emit` | 平台无关 `EventSink` trait（`RuneEventSink` / `NoopEventSink` / `RecordingEventSink`） |
| 凭据存储 | Windows `keyring` 硬绑定 | Windows 保留 `keyring`（兼容既有凭据键）；非 Windows 使用 `rune::credentials::Credentials::system()`（无头测试自动切内存库） |
| 网络 TLS | `reqwest` 默认后端 | `reqwest 0.12`（`default-features = false` + `rustls-tls`），统一连接池 |
| 前端产物与依赖 | `node_modules` 308–321 MB + `dist/` 1.5 MB + 客户端 WebView2 | 彻底移除（0 JS / 0 Node / 0 WebView2） |

### 1.2 核心解耦设计

1. **`crates/vedionotes-core`（21,734 行，零 UI / 零 Tauri / 零 Rune 依赖）**
   - `events.rs`：`EventSink` trait 替代 Tauri 事件发射。
   - `lib.rs`：`BackendRuntime`、`bootstrap_runtime`、`bootstrap_runtime_at` 与跨平台 `resolve_sidecar_binary`。
   - `commands.rs`：移除全部 107 个 `#[tauri::command]` 与 `State<'_, T>` 耦合，补充 `list_history_conversation` 供问答页读取历史对话。
   - `app_update.rs`：以 `tokio::task::spawn_blocking` + `OnceLock<reqwest::blocking::Client>` 替代 Tauri 异步运行时。
   - `services/{media,download,bilibili_native}.rs`：移除硬编码 `G:\Environments\ffmpeg\bin\ffmpeg.exe`，统一使用跨平台 sidecar 解析。
   - `history_store.rs`：补充 `history_screenshots_history_id_idx` 与 `history_conversation_turns_history_id_idx` 外键索引。
   - Windows 专属依赖（`keyring`、`winreg`、`windows-sys`）全部收敛至 `[target.'cfg(windows)'.dependencies]`。
2. **`crates/vedionotes-desktop`（8,027 行，参考 OpenCode v2.6.0）**
   - `theme.rs`：OpenCode / Zed / Linear 视觉规范（暗色 / 浅色分层中性色、低饱和强调色、0.5–1px 发丝边框、舒适/紧凑密度、中英文等宽与无衬线字体栈），并提供不截断中文标签的自适应 `segmented_tabs` 组件。
   - `state.rs`：按领域拆分的 `AppState`（`NavState`、`TaskFlowState`、`LibraryState`、`QaState`、`SettingsState`、`RuntimeHandle`）。
   - `actions.rs`：可克隆 `Dispatcher`，在 Tokio worker / blocking 线程池内直接调用 `vedionotes_core::commands::*`。
   - `tick.rs`：4 阶段 `poll`（事件摄取 → 计时派生 → 联动刷新 → Toast 过期），空闲期零重绘。
   - `events.rs`：`RuneEventSink` 与 `RuneCredentialBackend` 跨平台适配。
   - `scenes.rs`：15 个中文演示场景，支撑 `--list-scenes` / `--snap` / `--tree` / `--script` 无头回归。
3. **跨平台与未来扩展（macOS / WebAssembly）**
   - Linux：独立编译、运行、调试、无头测试；`ldd` 仅硬链接 `libc.so.6` / `libm.so.6` / `libgcc_s.so.1`（X11/Wayland/xkbcommon/Vulkan 均由 Rune 运行时 `dlopen`）。
   - Windows：`x86_64-pc-windows-msvc` 已通过 `xwin` + `clang-cl` + `lld-link` 验证交叉编译（更新 `/home/antigravity/build-windows.sh` 指向新 workspace）；PE 导入表包含 `imm32.dll`、`uiautomationcore.dll`、`dwmapi.dll`、`uxtheme.dll`、`shell32.dll`、`bcrypt.dll`，**无 `WebView2Loader.dll`**。
   - macOS：核心 crate 无 Windows 强绑定；`RuneCredentialBackend` 已对接 Keychain，打开路径适配 `open`；待在 macOS 环境补充原生编译验证与图标打包。
   - WebAssembly：UI 与业务已通过 `EventSink` 与 `CredentialBackend` trait 隔离，但 `vedionotes-core` 依赖 `rusqlite`、`tokio` 多线程、`reqwest::blocking` 与本地进程 sidecar（FFmpeg/whisper.cpp/yt-dlp），未来支持 WASM 需拆分纯协议/模型层并为存储与网络引入条件编译后端。

### 1.3 GNU 工具链（`x86_64-pc-windows-gnu`）兼容性评估

- 当前云环境未安装 `x86_64-w64-mingw32-gcc`、`x86_64-w64-mingw32-dlltool` 与 `x86_64-w64-mingw32-as`（仅存在宿主机 `/usr/bin/as`），且 `rustup target list --installed` 仅安装 `x86_64-unknown-linux-gnu` 与 `x86_64-pc-windows-msvc`。
- 依据 `anomalyco/rune` 官方 `README.md` 说明：`x86_64-pc-windows-gnu` 构建依赖 `dlltool` 生成 Windows 导入库，而 rustup 自带的 `rust-mingw` 因缺少配套 `as` 无法独立运行（`rust-lang/rust#140704`），需在 Windows/MSYS2 或交叉环境中额外提供 `mingw-w64` 的 `dlltool` 与 `as`（如 `C:\msys64\ucrt64\bin` 或 `RUSTFLAGS=-Cdlltool=...`）。
- 结论：现阶段推荐继续以 `x86_64-pc-windows-msvc` 作为生产构建目标。

---

## 2. 功能迁移情况

| 功能模块 | 状态 | 实现说明 |
| --- | --- | --- |
| 概览仪表盘（KPI / 管线 / 最近笔记 / 最近任务） | 已迁移 | `views/home.rs`，支持直达笔记正文、任务列表与设置 |
| 新建提炼（链接解析 / 本地文件 / 拖放 / 风格 / 截图开关） | 已迁移 | `views/create.rs`，调用 `classify_platform_url`、`tx.open_file`、`on_drop_files` 与 `start_distillation` |
| 提炼进度（四阶段步进 / 遥测 / 回退提示 / 取消） | 已迁移 | `views/progress.rs`，`cancel_distillation` 与后台悬浮胶囊 `bg-task-pill` |
| 提炼结果（Markdown / GFM 表格 / 代码高亮 / 导出 / 另存为） | 已迁移 | `views/result.rs`，基于 `rune_kit::Markdown`（可选中复制），`export_note` + 原生 `tx.save_file` |
| 笔记库（搜索 / 收藏筛选 / 虚拟列表 / 重命名 / 导出 / 二次确认删除） | 已迁移 | `views/library.rs`，`El::virtual_rows` + 中文 IME 搜索 + `rename_note` / `set_note_favorite` / `delete_history` |
| 同篇问答（限定单篇上下文 / Markdown 回复 / 联网开关） | 已迁移 | `views/qa.rs`，加载并持久化 `list_history_conversation` / `ask_history_note` |
| 任务记录（状态筛选 / 虚拟列表 / 重试 / 打开笔记） | 已迁移 | `views/tasks.rs`，`El::virtual_rows` + `retry_task_record` |
| 错误恢复页 | 已迁移 | `views/error.rs`，展示脱敏错误码、建议及日志跳转 |
| 设置 - 外观（系统/浅色/深色、紧凑密度、减少动画、折叠侧边栏） | 已迁移 | `views/settings/appearance.rs`，即时切换并持久化至偏好存储 |
| 设置 - 语音转文字（SenseVoice CPU / Whisper GPU+CUDA / 在线 ASR & 腾讯云） | 已迁移 | `views/settings/transcription.rs`，含下载/取消/删除/量化切换/语言偏好/计算策略/配置档测试与启用 |
| 设置 - AI 接入（116 服务商 / 3,926 模型目录 + 6 项扩展能力 + 提示词 CRUD） | 已迁移 | `views/settings/ai.rs`，支持目录搜索、模型选择、发现模型、连接测试、API Key 安全保存、Vector/Rerank/WebSearch/TTS/Image/LocalAgent 保存测试、提示词创建/启停/恢复默认/删除 |
| 设置 - 数据管理（导出目录/格式/偏好、Cookie 存在状态、缓存清理、脱敏日志、存储迁移） | 已迁移 | `views/settings/data.rs`，含原生 `tx.open_folder`、分平台 Cookie CRUD（不回显原文）、分类缓存清理、日志查看/分级/清空、便携存储规划与迁移 |
| 设置 - 关于（版本/组件状态/目录打开/检查更新） | 已迁移 | `views/settings/about.rs`，真实调用 `check_for_update`、`open_*_directory` 与 `open_documentation` |
| 首次存储初始化弹窗 | 已迁移 | `views/mod.rs`，支持原生 `tx.open_folder` 与 `initialize_storage_layout` |
| 中文字体渲染、中文 IME、选择复制、Markdown、长列表虚拟化、拖放、高 DPI | 已验证（无头） | 见第 4 节与第 5 节 |

### 既有用户数据与凭据兼容
- 保留原 app ID `com.local.videodistiller`、SQLite schema（仅新增幂等索引）、`preferences.json` / `profiles.json` / `capabilities.json` / `storage-layout.json` 序列化字段与 Windows `keyring` 服务名。

---

## 3. 构建结果与性能对比

### 3.1 构建结果汇总

| 产物 / 指标 | 旧版 Tauri `main` (`5530d48`) | 旧版优化 `opt/build-optimization` (`2664a34`) | 新版 Rune (`refactor/rune-native`) |
| --- | --- | --- | --- |
| Windows `VedioNotes.exe` | `21,235,200 B` (20.25 MiB) + 外部 WebView2 | `8,104,448 B` (7.73 MiB) + 外部 WebView2 | `33,735,680 B` (32.17 MiB，零 WebView2) |
| 冗余副产物 | `video_distiller_lib.lib` 147.5 MiB + `.dll` 1.57 MiB + `.pdb` 1.8 MB | 仍含 Tauri/WebView2 运行时依赖 | **0**（仅单文件 `VedioNotes.exe`） |
| 前端 `node_modules` / `dist` | 321 MB / 1.5 MB | 308 MB / 1.5 MB | **已移除（0 B）** |
| Linux Shipping (`--no-default-features`) | 不支持（无 Linux 构建链路） | 不支持 | **`40,954,048 B` (39.06 MiB)**（stripped, thin LTO） |
| Linux Tooling (`--features tooling`) | 不支持 | 不支持 | **`43,208,064 B` (41.21 MiB)**（含 `--snap`/`--tree`/`--script`） |
| Windows Release 冷编译耗时 | ~5m 40s（Rust）+ 8.87s（Vite） | ~4m 20s（Rust）+ 7.54s（Vite） | **7m 01s (422s)**（含完整 GUI/渲染引擎/文本引擎） |
| Linux Release 编译耗时 | — | — | 冷编 7m 43s；增量 2m 38s；精简重编 5m 52s |

> 说明：新版单文件体积包含原生 GPU/CPU 渲染管线、文本排版引擎、语法高亮、`Inter`/`IBM Plex Mono`/`OpenCode` 嵌入字体、SQLite 与 `rustls`，但彻底消除了客户端 150–300+ MB 的 WebView2/Chromium 运行时依赖以及 149 MB 的旧版 `.lib`/`.dll` 副产物。

### 3.2 运行时实测性能（Linux x86_64，无 GPU，自动回退 `CpuPainter`）

| 指标 | 实测数值 | 测试条件 |
| --- | --- | --- |
| 无头启动至首帧+PNG 输出（5 次） | `[253.8, 249.0, 250.1, 252.6, 252.2] ms`，中位数 **`252.2 ms`** | `target/release/VedioNotes --scene default --size 1280x800 --scale 1 --snap` |
| 峰值 RSS（`ru_maxrss`） | **`77.11 MiB`** | 无头启动渲染 1280×800 |
| Live X11（`Xvfb`）常驻 RSS / VmHWM | **`75.94 MiB`**（`tooling` 版 `77.1 MiB`，VmHWM `77.7 MiB`，11 线程） | `xvfb-run -a -s "-screen 0 1280x800x24"` |
| Live X11 空闲 Delta CPU（3 秒） | **`0.00%`**（RSS 75.94 → 75.94 MiB，无漂移） | `/proc/<pid>/stat` 采样 |
| 交互动画帧耗时（132 帧 `--script`，软渲染） | 首帧 `37.00 ms`；均值 `3.450 ms`；**p50 `0.653 ms`**；p95 `5.048 ms`；静止帧 `0.008 ms`（窗口静止不重绘） | `--script` 导航 + IME + 切标签 + 主题切换 |

> 未做跨平台对比声明：因云环境无 Windows 桌面与 WebView2 运行时，无法直接实测旧版 Tauri `VedioNotes.exe` 的启动耗时与内存占用，因此不虚构旧版运行时数值。

### 3.3 云环境磁盘与内存占用

- 系统磁盘：已用 `16G / 98G (17%)`，可用 `78G`
- 系统内存：已用 `710Mi / 15Gi`，可用 `14Gi`
- 主要目录占用：
  - `/home/antigravity/ljj13/VedioNotes`：`4.8G`（含 `target/` 多目标构建缓存与 `screenshots/` `2.5M`）
  - `/home/antigravity/.xwin-sdk`：`631M`
  - `/home/antigravity/ref/rune`：`459M`
  - `/home/antigravity/ref/opencode-rune`：`129M`

---

## 4. 测试结果与验证过程

### 4.1 自动化单元测试

- `cargo test -p vedionotes-core --lib`：**14 passed, 0 failed, 1 ignored**（`live_downloads_public_douyin_audio_without_hanging` 需外网抖音访问，保持忽略）
- `cargo test -p vedionotes-desktop --features tooling`：**9 passed, 0 failed**（0 warnings）
  - `sidebar_navigation_switches_all_primary_views`
  - `create_view_selects_style_and_starts_task`
  - `create_view_rejects_unsupported_url_and_accepts_drop_file`
  - `library_virtual_list_search_and_two_step_delete`（驱动真实 `Ime::Enabled` → `Ime::Preedit("huiyi")` → `Ime::Commit("会议纪要")` 中文输入法流程）
  - `tasks_virtual_list_bounds_mounted_nodes_for_large_history`（1,000 条任务验证 `El::virtual_rows` 仅挂载可视区域行，`a11y.nodes.len() < 400`）
  - `settings_appearance_switches_theme_and_density`
  - `catalog_loads_all_116_providers_and_3926_models_in_ai_scene`
  - `result_markdown_renders_with_selectable_nodes`
  - `hidpi_and_narrow_viewport_render_cleanly`（`1280x800@1x`、`1280x800@2x`、`960x640@1x`）

### 4.2 无头脚本回归与问题修复记录

通过 `--snap`、`--tree`、`--script` 实际运行并逐张审视 PNG 后，主动发现并修复了以下真实问题：
1. **虚拟列表缺少滚动父容器**：首次测试报错 `virtual stack ... is not inside a scroll viewport`，修复 `library.rs` 与 `tasks.rs`，将 `virtual_rows` 包裹在父级 `.scroll(ScrollSpec::default())` 内，并改为闭包内动态读取筛选结果以防陈旧快照。
2. **`rune_kit::SegmentedControl` 中文标签严重截断**：首轮截图发现设置顶栏（`外... | 语... | A...`）、AI 接入 8 个子标签（塌陷为极窄条）、语音转写标签、计算策略、导出格式及任务筛选全部出现裁切/截断。已统一替换为自适应宽度的 [`segmented_tabs`](crates/vedionotes-desktop/src/theme.rs#L418-L471)（带 `role="tablist"` / `role="tab"` / `a11y_selected`）。
3. **输入框默认 280px 导致截断/溢出**：首轮截图发现 `create-dark` URL 输入框裁切尾部、`library-dark` 搜索框略微溢出 284px 侧栏、`qa-dark` 提问框过窄、数据管理页占位符截断。已为全站全部 `TextInput` / `TextArea` 补齐 `.width(None)`，并给服务商列表加上定高滚动容器（`max_h(440.0)`）。
4. **`--script` 端到端交互验证**：连续执行 7 步 JSON 脚本（`nav-笔记库` → `library-search-box` → IME 提交 `"会议纪要"` → `nav-settings` → `settings-tabs-2` → `ai-subtabs-7` → `sidebar-theme-btn`），132 帧零错误，`script-tree.json` 断言 `"笔记风格与提示词管理"` / `"新增自定义风格"` / `"ai-subtabs-7"` 全部为 `True`。

---

## 5. 界面截图

所有截图均由云环境 Release 二进制通过 `--snap --settle` 在 `CpuPainter` 软件渲染模式下实际生成（1280×800@1x / 2x / 960×640@1x）：

### 核心工作区（深色 / 浅色 / 高 DPI / 窄屏）
| 概览（深色） | 概览（浅色） | 新建提炼 |
| --- | --- | --- |
| ![概览深色](screenshots/default.png) | ![概览浅色](screenshots/home-light.png) | ![新建提炼](screenshots/create-dark.png) |

| 提炼进度（含回退提示） | 提炼结果（Markdown/表格/代码高亮） | 笔记库（深色） |
| --- | --- | --- |
| ![提炼进度](screenshots/progress-dark.png) | ![提炼结果](screenshots/result-dark.png) | ![笔记库深色](screenshots/library-dark.png) |

| 笔记库（浅色 2× HiDPI） | 同篇问答 | 任务记录（虚拟滚动） |
| --- | --- | --- |
| ![笔记库浅色2x](screenshots/library-light-2x.png) | ![同篇问答](screenshots/qa-dark.png) | ![任务记录](screenshots/tasks-dark.png) |

| 错误恢复 | 窄屏 960×640 适配 | `--script` 交互回归终态 |
| --- | --- | --- |
| ![错误恢复](screenshots/error-dark.png) | ![窄屏](screenshots/home-narrow.png) | ![脚本回归](screenshots/script-final.png) |

### 设置中心
| 外观 | 语音转文字（GPU/CUDA） | AI 接入（116 服务商 / 3,926 模型） |
| --- | --- | --- |
| ![外观设置](screenshots/settings-appearance.png) | ![语音转文字](screenshots/settings-transcription.png) | ![AI接入](screenshots/settings-ai.png) |

| 数据管理 | 关于与检查更新 |
| --- | --- |
| ![数据管理](screenshots/settings-data.png) | ![关于](screenshots/settings-about.png) |

---

## 6. 遗留问题与未验证边界

1. **未在真实桌面硬件 / Windows 真机验证的项目**：
   - 云环境无 Vulkan GPU 与 `/dev/dri`，因此**未实测硬件 GPU（Vulkan / DX12 / Metal）加速帧率与显存**（已实测 `CpuPainter` 自动回退）。
   - **未在 Windows 真机运行 `VedioNotes.exe`**：Windows IMM32/TSF 候选框跟随、原生 `IFileDialog`、Windows Credential Manager 读写旧凭据、高 DPI 多屏缩放及真实托盘/拖放仍待真机验收。
   - **未连接真实在线服务与本地大模型**：未执行真实抖音/Bilibili/YouTube 下载、FFmpeg 截图、whisper.cpp/CUDA/SenseVoice 推理下载或外部 LLM API 调用。
   - Linux 下未启动 D-Bus Secret Service daemon，因此真实持久化凭据写入依赖运行环境的 `gnome-keyring`/`kwallet`。
2. **相对旧版前端可继续打磨的细粒度交互**：
   - `result.rs` 与 `library.rs` 中的 Markdown 链接目前通过 Toast 提示 URL（`rune_kit::Markdown::on_link` 回调签名不暴露 `&mut Tx`，后续可挂接系统打开器）。
   - `settings/ai.rs` 提示词管理已支持创建、启停、恢复默认、删除，尚未提供既有提示词正文的在线编辑表单；`settings/transcription.rs` 尚未提供备用在线转写档下拉选择器。
   - 笔记标签（`set_note_tags`）内联编辑、结果页关键截图画廊预览、结果页 TTS 朗读 / AI 配图直达按钮、Windows 可执行文件图标资源（`icons/icon.ico` 在 `build.rs` 嵌入）与流式 token 逐字输出（需 `vedionotes-core` 层开放流式回调）可作为后续增量迭代。
3. **二进制体积进一步优化空间**：
   - 当前根 `Cargo.toml` 中 `rune` 依赖默认包含 `"devtools"` 特性；将其移入 `tooling` feature 并按需裁剪未使用的图像解码器（如 `ico`/`webp`）可进一步缩减 Release 产物约数 MiB。
4. **外部 sidecar 分发**：
   - `binaries/` 目录仍仅包含原有 Windows `yt-dlp` 与 `whisper-cli` DLL/EXE（不含 `ffmpeg`）；Linux 运行如需媒体处理，需由系统 `PATH` 提供 `ffmpeg` 与 `yt-dlp`。
