# VedioNotes 原生 Rust + Rune 桌面重构与完善报告（TASK_REPORT）

- **目标分支**：`refactor/rune-native`（基于优化基线 `opt/build-optimization` `2664a34` 创建；`main` `5530d48` 与 `opt/build-optimization` 均保持未修改；暂不合并 `main`，不发布正式 Release）
- **参考架构**：`anomalyco/opencode` v2.6.0（SHA `9399e28ed575268f8fedd04d790b7c32c0352b54`）、`anomalyco/opencode-rune`、`anomalyco/rune`
- **固定 Rune 版本**：`https://github.com/anomalyco/rune` rev `5a46d97f3f24d902425a96113798dfad66c4494f`（零 vendored fork、零 `[patch.crates-io]`）
- **构建与工具链**：`rustc 1.100.0 (0ef1bc386 2026-11-09)`，Ubuntu 24.04 x86_64（4 CPU / 15 GiB RAM），MSVC 交叉编译 `xwin 0.10.0`（`/home/antigravity/.xwin-sdk`）+ `clang-cl` + `lld-link` + `llvm-rc`，MinGW-w64 `x86_64-w64-mingw32-gcc (GCC) 13-win32` + `GNU windres 2.41.90.20240122`
- **Git 推送状态**：本地已完成提交；本云环境 GitHub 插件代理对 `git push` 返回 HTTP 403（`Permission to ljj13/VedioNotes.git denied to ljj13`，详见第 6 节说明），未绕过任何访问控制。

---

## 1. 架构重构与代码质量优化

### 1.1 整体架构对照

| 维度 | 旧版（Tauri 2 + React + WebView2） | 新版（Rust + Rune Native） |
| --- | --- | --- |
| Workspace 结构 | `src/` (React/TS/Vite) + `src-tauri/` | Cargo workspace：`crates/vedionotes-core` + `crates/vedionotes-desktop` |
| UI 技术栈 | React、TypeScript、Vite、Tailwind CSS、HeroUI、Framer Motion（90 个文件，含 880 行 `bridge.ts`） | 纯 Rust + Rune + `rune-kit` + `rune-theme-opencode`（37 个 `.rs` 文件，11,469 行 + `build.rs` 90 行） |
| 渲染管线 | WebView2 / Chromium | 原生 GPU（Vulkan / DX12 / Metal / GLES），无 GPU 自动回退 `CpuPainter` |
| 前后端通信 | 107 个 `#[tauri::command]` + JSON 序列化 | 同进程原生 Rust 类型共享 + `Dispatcher` / `mpsc` / `rune::Waker` |
| 事件总线 | `AppHandle::emit` | 平台无关 `EventSink` trait（`RuneEventSink` / `NoopEventSink` / `RecordingEventSink`） |
| 凭据存储 | Windows `keyring` 硬绑定 | Windows 保留 `keyring`（兼容既有凭据键）；非 Windows 使用 `rune::credentials::Credentials::system()`（无头测试自动切内存库） |
| 网络 TLS | `reqwest` 默认后端 | `reqwest 0.12`（`default-features = false` + `rustls-tls`），统一连接池 |
| 前端产物与依赖 | `node_modules` 308–321 MB + `dist/` 1.5 MB + 客户端 WebView2 | 彻底移除（0 JS / 0 Node / 0 WebView2） |

### 1.2 本轮模块化拆分与代码治理

针对上一里程碑的超大文件与重复逻辑进行了全面重构：

| 原文件 | 原行数 | 拆分后模块 | 改进内容 |
| --- | --- | --- | --- |
| `src/state.rs` | 727 | `state/{mod,nav,task,library,settings}.rs` | 新增 `ConfirmAction` 全局确认弹窗状态、提示词编辑、备用转写档、ASR 参数、模型搜索、自定义总结配置档、临时密钥显示（切换页面自动清空）、标签编辑/排序/语义检索、截图异步 `ImageCache`（无 `Clone` 拆分字段借用）、任务检索及存储迁移状态 |
| `src/actions.rs` | 1,009 | `actions/{mod,notes,tasks,settings,capabilities,storage}.rs` | 抽离 `finish_capability_save` 消除 6 处重复代码；补齐 `update_note_style`、`get_builtin_note_style_default`、`set_fallback_transcription_profile`、`save_summary_profile`、`set_note_tags`、`mark_note_opened`、`restore_export_preferences`、`has_profile_credential`、`reveal_summary_profile_credential`、`reveal_tts_credential`、`index_note`、`semantic_search`、`web_search`、`synthesize_speech`、`generate_note_image`、`run_local_agent`、`get_legacy_storage_migration`、`cancel_storage_migration`、`complete_migration` 等全部后端直连调用 |
| `src/views/settings/transcription.rs` | 727 | `settings/transcription/{mod,cpu,gpu,online}.rs` | 拆分三类转写面板；补充备用转写档选择、现有配置档编辑、`OnlineTranscriptionOptions`（语言/超时/并发）及删除确认弹窗 |
| `src/views/settings/ai.rs` | 658 | `settings/ai/{mod,llm,capabilities,prompts}.rs` | 拆分大模型目录/已存配置档/自定义编辑器、扩展能力面板与提示词管理；修复 `format!("{:?}")` 状态字符串判断（改为直接匹配 `LocalModelState::Ready`） |

其他缺陷修复与健壮性提升：
- **修复 `El::pin` 定位参数顺序错误**：Rune 的 `pin` 参数顺序为 `(left, top, right, bottom)`，原 Toast 停靠在右上角会遮挡设置顶栏标签栏；已修正为右下角 `pin(None, None, Some(16.0), Some(16.0))`，并将后台任务胶囊动态锚定至侧栏右侧底部 `pin(Some(sidebar_w + 16.0), None, None, Some(16.0))`。
- **修复模型标签滚动容器溢出**：`ai/llm.rs` 中模型芯片滚动区补充 `.h(148.0).min_h(0.0).clip_rounded(t.r_sm())`，消除第 5 行芯片溢入下方 `Base URL` 输入框的问题。
- **消除陈旧笔记闪现与重复逻辑**：`views/home.rs` 点击最近笔记复用 `views::library::select_library_note`（同步清理旧正文、预加载截图并调用 `mark_note_opened`）。
- **敏感信息生命周期保护**：切换离开 `Settings`、`SettingsTab` 或 `AiSubTab` 时调用 `clear_transient_secrets()` / `clear_revealed_secret()`；密钥复制支持 `tx.copy_secret(..., 30s)` 自动清空剪贴板。

### 1.3 可复现构建脚本与 Windows 图标嵌入

- 新增可复现构建脚本（已在 [.gitignore](.gitignore) 中放行 `!/scripts/build-*.sh`）：
  - [scripts/build-linux.sh](scripts/build-linux.sh)（默认 `--release --no-default-features`，可选 `--tooling` / `--debug`）
  - [scripts/build-windows-msvc.sh](scripts/build-windows-msvc.sh)（`clang-cl` + `lld-link` + `llvm-rc` + `xwin`）
  - [scripts/build-windows-gnu.sh](scripts/build-windows-gnu.sh)（`x86_64-w64-mingw32-gcc` + `windres`）
- 新增 [crates/vedionotes-desktop/build.rs](crates/vedionotes-desktop/build.rs)（零额外 build 依赖 crate）：
  - 自动写入 `VIDEO_DISTILLER_RUST_VERSION`（供「关于」页展示真实编译器版本）；
  - 在 Windows `msvc` 与 `gnu` 目标下自动将 [icons/icon.ico](icons/icon.ico)（61,481 B）编译为原生 Win32 `ICON` 资源（`RT_ICON` + `RT_GROUP_ICON`）。

---

## 2. 全量功能对照矩阵（对照旧版 `opt/build-optimization`）

| 功能模块 | 旧版前端 (`bridge.ts`) | 新版 Rune 实现 | 状态 |
| --- | --- | --- | --- |
| Markdown 外链安全打开 | `SafeMarkdown` + shell open | `rune_kit::Markdown::on_link_tx` + `tx.open_url_then` + `is_safe_external_url`（仅放行 `http`/`https`/`mailto`） | **已补齐并验证** |
| 提示词正文编辑与加载默认 | `update_note_style` / `get_builtin_note_style_default` | `settings/ai/prompts.rs` 内联编辑内置与自定义风格名称/描述/正文，支持加载与恢复内置默认 | **已补齐并验证** |
| 备用转写档选择器 | `set_fallback_transcription_profile` | `settings/transcription/online.rs` 支持设置、展示与清除备用转写配置档 | **已补齐并验证** |
| 在线 ASR 配置档编辑与参数 | `OnlineTranscriptionOptions` | 支持编辑已有配置档、识别语言（Auto/Zh/En/Ja/Ko/Yue）、超时（5–300s）、并发（1–10） | **已补齐** |
| 笔记标签编辑 / 筛选 / 排序 | `set_note_tags` / `LibrarySort` / `mark_note_opened` | `views/library.rs` 支持逗号分隔标签编辑、标签筛选按钮、最新/最近打开/标题排序及打开记录更新 | **已补齐并验证** |
| 笔记截图异步预览 | 截图列表与打开 | `ImageCache::file` + `El::pixels_fit(SurfaceFit::Fill)` 异步解码预览 + `tx.open_path` 打开原图 | **已补齐（待真机含截图样本验证）** |
| 大模型目录与自定义配置档 | 116 服务商 / 3,926 模型 / `save_summary_profile` | 增加模型搜索（不再截断前 12 项）、`base_url_override`、可点击 `discovered_models`、自定义与既有总结配置档管理 | **已补齐并验证** |
| 凭据显式查看与安全复制 | `reveal_summary_profile_credential` / `reveal_tts_credential` | 仅手动点击触发内存临时展示，切换页面自动清空，复制使用 30s 自动清空剪贴板 | **已补齐** |
| 语义检索与向量索引 | `index_note` / `semantic_search` | 笔记库支持一键建立向量索引与全文/语义检索切换（受 `capability_status.vector` 门控） | **已补齐** |
| 同篇问答联网检索 | `web_search` | `views/qa.rs` 显式调用 `web_search` 并渲染可点击外链结果卡片（受 `capability_status.web_search` 门控） | **已补齐并验证** |
| 结果页 TTS / 配图 / 复制正文 | `synthesize_speech` / `generate_note_image` | `views/result.rs` 支持 `tx.copy` 复制正文，按配置状态显示朗读摘要/生成配图与打开产出文件 | **已补齐** |
| 本地智能体受控执行 | `run_local_agent` | `settings/ai/capabilities.rs` 提供测试提示词执行与输出展示 | **已补齐** |
| 任务记录搜索与刷新 | `list_task_records(query)` | `views/tasks.rs` 新增关键词搜索框与刷新按钮，结合虚拟滚动列表 | **已补齐** |
| 数据管理增强 | `restore_export_preferences` / 缓存分类 / 日志大小 / 旧数据迁移 / 取消 | `settings/data.rs` 支持导出恢复默认、附带诊断日志开关、4 类缓存明细、日志字节与修改时间、存储迁移类别选择、旧数据检测、进度条与取消 | **已补齐** |
| 旧版单一 API Key 迁移提示 | `get_migration_state` / `complete_migration` | `settings/mod.rs` 检测到需迁移时显示顶部提示条，支持迁移或忽略 | **已补齐** |
| 关于页打开更新下载页 | `update_info.release_url` | `settings/about.rs` 有新版时显示「打开下载页」按钮并经安全外链打开 | **已补齐** |
| 危险操作二次确认 | 删除/清理确认 | 全局 `ConfirmAction` 模态弹窗覆盖删除笔记/配置档/模型/CUDA/SenseVoice/风格/Cookie、清理全部缓存及清空日志 | **已补齐并验证** |
| Windows 图标嵌入 | Tauri bundle icon | `build.rs` 同时兼容 MSVC `llvm-rc` 与 GNU `windres` 嵌入 `icons/icon.ico` | **已补齐并校验 `.rsrc`** |
| 默认启动页差异说明 | 旧版默认 `'create'` | 新版默认 `Route::Home` 概览仪表盘（可一键直达新建/笔记库/任务/设置） | 保留优化设计 |

---

## 3. 依赖审计、体积优化与性能实测

### 3.1 Rust 依赖与 Feature 裁剪结果

1. **移除无用直接依赖**：从 `crates/vedionotes-desktop/Cargo.toml` 移除未使用的 `chrono` 与 `serde_json`。
2. **正式构建隔离开发工具链**：从根 `Cargo.toml` 默认 `rune.features` 移除 `devtools`、`json`、`ico`、`layer-effects` 与显式 `uber-shaders`（`desktop-shell` 内含渲染必需项）。`cargo tree --offline -p vedionotes-desktop --no-default-features -i rune-preview` 确认正式版**完全移除了 `rune-preview`**。
3. **裁剪 `rune-kit` 冗余组件**：移除未使用的 `menu`、`shell-layout`、`table`（保留 `markdown`、`syntax`）。
4. **启用 `rune-theme-opencode` `slim-web-icons`**：本应用仅使用 `FONTS` 与 `kit(dark)`，开启该特性无损剥离未使用的文件图标与扩展服务商图标包。
5. **重复依赖审计**（`cargo tree --offline -p vedionotes-desktop --no-default-features -d --edges normal`）：仅剩 3 组上游传递小依赖重复（`base64` `0.22.1`/`0.23.1`、`getrandom` `0.2.17`/`0.4.4`、`hashbrown` `0.14.5`/`0.17.2`），无异常多版本膨胀。
6. **主题静态资产构成**（参考 `rune-theme-opencode` 源目录）：嵌入字体 `assets/fonts` `1.2M`（Inter + IBM Plex Mono）、`theme.json` `92K`、基础图标模块（`app_icons.rs` `76K`、`icons.rs` `60K` 等）。未做 vendored fork，保持上游固定版本。

### 3.2 优化前后构建体积与耗时对比

| 产物 / 指标 | 旧版 Tauri `main` (`5530d48`) | 旧版优化 `opt/build-optimization` (`2664a34`) | Rune 上一里程碑 `70decc7` (`s` + `thin`) | Rune 本轮裁剪后 (`s` + `thin`) | **Rune 最终版 (`z` + `fat`)** |
| --- | --- | --- | --- | --- | --- |
| Windows MSVC `VedioNotes.exe` | `21,235,200 B` (20.25 MiB) + WebView2 | `8,104,448 B` (7.73 MiB) + WebView2 | `33,735,680 B` (32.17 MiB，无图标) | `32,188,416 B` (30.70 MiB，含图标) | **`25,133,568 B` (23.97 MiB，含图标)** |
| Windows MinGW GNU `VedioNotes.exe` | — | — | 未验证（缺少 MinGW） | **`33,930,752 B` (32.36 MiB，含图标)** | 未按 `z`+`fat` 重编（见注） |
| Linux Shipping (`--no-default-features`) | 不支持 | 不支持 | `40,954,048 B` (39.06 MiB) | `39,304,512 B` (37.48 MiB) | **`30,023,552 B` (28.63 MiB)** |
| Linux Tooling (`--features tooling`) | 不支持 | 不支持 | `43,208,064 B` (41.21 MiB) | `42,429,824 B` (40.46 MiB) | — |
| 冗余副产物 / `node_modules` | `.lib` 147.5 MiB + `.dll` 1.57 MiB + `node_modules` 321 MB | `node_modules` 308 MB + WebView2 | **0 B** | **0 B** | **0 B** |
| 构建耗时 | ~5m 40s + Vite 8.87s | ~4m 20s + Vite 7.54s | MSVC 7m 01s / Linux 5m 52s | MSVC 5m 52s / GNU 6m 15s / Linux 5m 38s | Linux 9m 12s / MSVC 7m 41s |

> **关键收益**：基于 `opt-level = "z"` + `lto = "fat"` A/B 实测，Linux 正式版较 `70decc7` **缩减 `10.42 MiB`（-26.7%）**；Windows MSVC 正式版较 `70decc7` **缩减 `8.20 MiB`（-25.5%）** 且新增了 `61,481 B` 图标资源与全部补齐功能，单文件体积仅比旧版 Tauri `main` 多 `3.72 MiB`，同时彻底移除了 150–300+ MB 的 WebView2/Chromium 与 149 MB 冗余副产物。根 `Cargo.toml` 已采纳 `opt-level = "z"` + `lto = "fat"`，并保留 `[profile.release-quick]` 供开发快速迭代。
> 注：MinGW-w64 GNU 构建已以 `opt-level = "s"` + `lto = "thin"` 完整验证成功（退出码 `0`、11 sections、`.rsrc` `61,952 B` 资源类型 `[3, 14]`、导入 `msvcrt.dll` / `imm32.dll` / `uiautomationcore.dll` / `dwmapi.dll` / `uxtheme.dll` / `shell32.dll` / `bcrypt.dll`，无 `VCRUNTIME140.dll` 与 `WebView2Loader.dll`）；未在切换 `z`+`fat` 后重复耗时重编 GNU 目标。

### 3.3 跨平台产物校验

- **Linux (`target/release/VedioNotes`)**：`ldd` 仅硬链接 `libc.so.6`、`libm.so.6`、`libgcc_s.so.1`。
- **Windows MSVC (`target/x86_64-pc-windows-msvc/release/VedioNotes.exe`)**：`PE32+ executable (GUI) x86-64, for MS Windows, 7 sections`；`.rsrc` 偏移 `24999424`、大小 `61952 B`、根资源类型 `[3, 14]`（`RT_ICON`、`RT_GROUP_ICON`）；`llvm-objdump-18 -p` 确认**无 `WebView2Loader.dll` 导入**。
- **Windows GNU (`target/x86_64-pc-windows-gnu/release/VedioNotes.exe`)**：`PE32+ executable (GUI) x86-64 (stripped to external PDB), for MS Windows, 11 sections`；`.rsrc` 大小 `61952 B`、根资源类型 `[3, 14]`。

### 3.4 运行时性能实测（Linux x86_64，无 GPU，自动回退 `CpuPainter`）

| 指标 | 上一里程碑 (`70decc7`) | 本轮 `s` + `thin` | **本轮最终 `z` + `fat`** | 测试方式 |
| --- | --- | --- | --- | --- |
| Live X11（`Xvfb`）空闲 RSS | `75.94 MiB` | `77,340 kB` (75.53 MiB) | **`71,460 kB` (69.79 MiB)** | `xvfb-run -a -s "-screen 0 1280x800x24"`（11 线程） |
| Live X11 VmHWM | `77.7 MiB` | `78,124 kB` (76.29 MiB) | **`72,424 kB` (70.73 MiB)** | `/proc/<pid>/status` |
| Live X11 3 秒空闲 CPU | `0.00%` | `0 ticks` (`0.00%`) | **`0 ticks` (`0.00%`)** | `/proc/<pid>/stat` |
| 无头启动至首帧+PNG（5 次中位数） | `252.2 ms` | `273.2 ms`（`[270.6, 273.2, 276.7, 278.0, 264.7]`） | 未测（正式版不含 `--snap`） | `tooling` 版 `--scene default --size 1280x800 --scale 1 --snap` |
| 无头启动峰值 RSS | `77.11 MiB` | `76.55 MiB` | — | `ru_maxrss`（`tooling` 版） |
| 156 帧 `--script` 交互帧耗时 | 132 帧 p50 `0.653 ms` | 首帧 `63.38 ms`；均值 `2.982 ms`；**p50 `0.537 ms`**；p95 `5.470 ms`；静止帧 `0.008 ms` | — | 8 步脚本回归（`tooling` 版） |

> 明确区分：以上运行内存与 CPU 指标均为 Linux 无 GPU 软件渲染实测；因云环境无 Windows 桌面与 WebView2 运行时，未虚构旧版 Tauri 运行时数据。

### 3.5 云环境磁盘与内存占用

- 系统磁盘：已用 `23G / 98G (25%)`，可用 `71G`
- 系统内存：已用 `1.3Gi / 15Gi`，可用 `14Gi`
- 主要目录占用：`/home/antigravity/ljj13/VedioNotes` `11G`（含 `target/` Linux + MSVC + GNU 多目标产物缓存与 `screenshots/` `3.5M`）、`/home/antigravity/.xwin-sdk` `631M`、`/home/antigravity/ref/rune` `459M`、`/home/antigravity/ref/opencode-rune` `129M`

---

## 4. 测试与验证区分（严格区分模拟 / 无头 / 真实系统）

| 验证类别 | 执行项 | 结果 |
| --- | --- | --- |
| **单元测试（模拟 / 逻辑）** | `cargo test -p vedionotes-core --lib` | **14 passed, 0 failed, 1 ignored**（`live_downloads_public_douyin_audio_without_hanging` 需外网抖音，保持忽略） |
| **无头 UI 与交互测试（`rune::Runtime`）** | `cargo test -p vedionotes-desktop --features tooling`（含中文 IME、1,000 行虚拟列表节点边界、提示词原地编辑、标签编辑与排序、备用转写档切换、确认弹窗、116 服务商 / 3,926 模型搜索、QA 联网结果与外链安全协议校验、HiDPI 1x/2x 与 960×640） | **14 passed, 0 failed**（`0.75s`，0 warnings） |
| **无 tooling 编译检查** | `cargo check -p vedionotes-desktop --no-default-features` | **通过**（`1.63s`，0 warnings） |
| **无头脚本回归（`--script` + `--tree`）** | 8 步 JSON 脚本（`lib-tags-edit` → `lib-tags-save` → `lib-del-btn` → `confirm-modal-cancel` → `nav-settings` → `settings-tabs-2` → `ai-subtabs-7` → `sidebar-theme-btn`） | **156 帧通过**；断言 `笔记风格与提示词管理`、`ai-subtabs-7`、`新增自定义风格`、`已更新笔记标签` 全部为 `True` |
| **Live X11 系统运行（`Xvfb`）** | 实际启动正式版 Linux 二进制并采样 3 秒空闲内存/CPU | **通过**（RSS `69.79 MiB`，CPU `0.00%`） |
| **跨平台交叉编译与 PE 结构验证** | Windows x64 MSVC（`z`+`fat`）与 MinGW-w64 GNU（`s`+`thin`） | **双工具链均编译成功**，`.rsrc` `[3, 14]` 图标嵌入验证通过 |
| **未在真实桌面/外部服务验证项** | 硬件 GPU（Vulkan/DX12/Metal）帧率、Windows 真机运行（IMM32/TSF、`IFileDialog`、Credential Manager 旧凭据读写、系统拖放与托盘）、macOS 原生编译、真实外网音视频下载/FFmpeg 截图/whisper.cpp/SenseVoice/LLM API 调用、Linux D-Bus Secret Service daemon | **未实测**（诚实记录，不作虚假通过） |

---

## 5. 新版界面截图（23 张，`CpuPainter` 无头生成）

### 核心工作区与新增交互状态
| 概览（深色） | 概览（浅色） | 新建提炼 |
| --- | --- | --- |
| ![概览深色](screenshots/default.png) | ![概览浅色](screenshots/home-light.png) | ![新建提炼](screenshots/create-dark.png) |

| 提炼进度（含回退提示） | 提炼结果（Markdown/表格/代码/复制） | 笔记库（深色） |
| --- | --- | --- |
| ![提炼进度](screenshots/progress-dark.png) | ![提炼结果](screenshots/result-dark.png) | ![笔记库深色](screenshots/library-dark.png) |

| 笔记库（浅色 2× HiDPI） | 笔记标签编辑与筛选 | 全局删除确认弹窗 |
| --- | --- | --- |
| ![笔记库浅色2x](screenshots/library-light-2x.png) | ![标签编辑](screenshots/library-tags-dark.png) | ![确认弹窗](screenshots/confirm-modal-dark.png) |

| 同篇问答（基础） | 同篇问答（联网检索结果卡片） | 任务记录（搜索 + 虚拟滚动） |
| --- | --- | --- |
| ![同篇问答](screenshots/qa-dark.png) | ![联网检索](screenshots/qa-websearch-dark.png) | ![任务记录](screenshots/tasks-dark.png) |

| 错误恢复 | 窄屏 960×640 概览 | 窄屏 960×640 提示词编辑 |
| --- | --- | --- |
| ![错误恢复](screenshots/error-dark.png) | ![窄屏概览](screenshots/home-narrow.png) | ![窄屏提示词](screenshots/prompts-narrow.png) |

### 设置中心与脚本回归终态
| 外观 | 语音转文字（GPU/CUDA） | 语音转文字（在线 + 备用转写档） |
| --- | --- | --- |
| ![外观设置](screenshots/settings-appearance.png) | ![语音转文字GPU](screenshots/settings-transcription.png) | ![备用转写档](screenshots/settings-transcription-online.png) |

| AI 接入（模型搜索 + 裁剪修复） | AI 接入（提示词正文编辑） | 数据管理 |
| --- | --- | --- |
| ![AI接入](screenshots/settings-ai.png) | ![提示词编辑](screenshots/settings-ai-prompts.png) | ![数据管理](screenshots/settings-data.png) |

| 关于与检查更新 | `--script` 回归终态（Toast 右下角修复） |
| --- | --- |
| ![关于](screenshots/settings-about.png) | ![脚本回归](screenshots/script-final.png) |

---

## 6. 遗留问题与后续建议

1. **Git 推送受限（环境权限）**：当前云环境 GitHub 插件代理对 `git push -u origin refactor/rune-native` 返回 HTTP 403（`remote: Permission to ljj13/VedioNotes.git denied to ljj13`；`gh api repos/ljj13/VedioNotes` 可读且显示 `push: true`，但代理下发的写入令牌无 `git-receive-pack` 写权限）。请在本地终端或具备写权限的环境执行：
   ```bash
   git push -u origin refactor/rune-native
   ```
2. **真机与硬件 GPU 验收**：仍需在 Windows 真机（含真实 `ffmpeg` sidecar）验收 Vulkan/DX12 渲染、IMM32 中文候选框、原生文件对话框、真实 Credential Manager 读写旧版凭据、高 DPI 多屏缩放及真实截图预览加载效果。
3. **流式 token 逐字输出**：UI 已支持流式 Markdown 渲染，但 `vedionotes-core` 的 LLM 总结客户端目前按完整响应落盘返回；后续可在 `EventSink` 增加 delta 回调实现实时逐字流式展示。
4. **外部 sidecar 与 macOS**：`binaries/` 仅包含原有 Windows `yt-dlp` 与 `whisper-cli` DLL/EXE（不含 `ffmpeg`）；macOS 仍待在 Apple 环境补齐原生编译、签名与 `.icns` 打包验证。
5. **GNU 终态重编与 `vedionotes-desktop` 模块粒度**：`scripts/build-windows-gnu.sh` 已验证 `opt-level = "s"` + `lto = "thin"` 通过；如有需要可在生产 CI 中再按 `z`+`fat` 执行一次 GNU 对比。`views/library.rs`（806 行）与 `views/settings/data.rs`（657 行）后续可按子区域继续拆细。
