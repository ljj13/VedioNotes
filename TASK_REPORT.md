# VedioNotes 原生 Rust + Rune 桌面重构与 v0.1.2 发行报告（TASK_REPORT）

- **当前版本**：`v0.1.2`（基于 `v0.1.1` `876a1a4` 继续演进；保留 `v0.1.0` / `v0.1.1` 标签及 `opt/build-optimization` / `refactor/rune-native` 历史分支不变）
- **参考架构**：`anomalyco/opencode` v2.6.0（SHA `9399e28ed575268f8fedd04d790b7c32c0352b54`）、`anomalyco/opencode-rune`、`anomalyco/rune`、Cherry Studio 模型服务管理交互
- **固定 Rune 版本**：`https://github.com/anomalyco/rune` rev `5a46d97f3f24d902425a96113798dfad66c4494f`
- **统一发行编译参数**：`[profile.release]` `opt-level = "z"`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "symbols"`（`--no-default-features`）
- **构建与发布**：三平台正式产物由 GitHub Actions [`.github/workflows/release.yml`](.github/workflows/release.yml) 自动构建（Windows MSVC 原生 runner、Windows MinGW-w64 GNU、Linux x86_64 GNU）

---

## 0. v0.1.2 Windows 真机反馈三项重点修复与重构

### 0.1 全面优化过渡动画（消除弹簧回弹与内容晃动）

- **根因**：`theme::ui_anim()` 使用欠阻尼弹簧 `Spring::new(0.24, 0.92)`，且 `main.rs`、`views/mod.rs`、`appearance.rs` 调用裸 `tx.animated()`（未指定 `tx.motion_curve(...)`），与 `.animated_width(...)` 叠加触发了整窗默认弹簧布局插值。
- **修复**：统一改为无过冲 `Curve::tween_proportional(duration, Easing::EASE_OUT)`（`Blend::Proportional`，`Velocity::Zero`，中途反向按剩余距离等比缩放、无回拉无堆叠）：
  - 侧边栏展开/收起：**150 ms**（`sidebar_anim`）
  - 页面切换：**100 ms**（`page_anim`）
  - 悬停反馈：**80 ms**（`hover_anim`）
  - 弹窗：**150 ms**（`modal_anim`）
  - 开关：**120 ms**（`switch_anim`）
  - 窗口拖动、缩放与手动拖动侧边栏宽度实时 1:1 跟随鼠标；完整保留「减少动画」瞬时切换。
- **逐帧实测验证（`--script` + `--tree-at`）**：
  - 完整折叠：`216.0 → 160.28 → 113.83 → 77.61 → 52.0`（零过冲 < `52.0`）
  - 完整展开：`52.0 → 107.72 → 173.72 → 216.0`（零过冲 > `216.0`）
  - 中途反向：`216.0 → 160.28 → 113.83 → 94.28 → 122.94 → 148.38 → 189.70 → 204.50 → 213.86 → 216.0`（严格落在 `[52.0, 216.0]`，无回拉无抖动）。

### 0.2 修复 SenseVoice Float32 未安装无法选择 & 设置页错误吞没审计

- **根因**：`commands::set_sensevoice_model` 无条件调用 `ready_sensevoice_paths` 前置校验，`tick.rs` 的 `SenseVoiceStatusLoaded` 静默吞掉了 `Err`；`download_sensevoice` 下载 Float32 后还会覆盖已启用的 Int8。
- **修复**：
  - 彻底解耦三种状态：**查看/待选版本**（`sensevoice_preview_model`，未安装也可自由切换 `Int8` / `Float32`）、**各版本独立安装/校验状态**（显示体积 `228 MB` / `894 MB`、安装状态、SHA-256 校验状态、下载/取消/校验/删除按钮，支持双版本共存）、**当前启用版本**（仅启用或执行推理时校验完整性，切换失败保留原可用配置并显示明确错误横幅与 Toast）。
  - 下载新版本时若原启用版本已就绪，不再静默覆盖 `selection.json`。
  - 全面排查并修复 `tick.rs` 中静默吞错的 `if let Ok(...)`（覆盖 `SenseVoiceStatusLoaded`、`CudaStatusLoaded`、`LocalModelsLoaded`、`CatalogLoaded`、`CapabilitiesLoaded`、`CacheUsageLoaded`、`LogsLoaded`、`AboutLoaded`、`LegacyStorageMigrationLoaded`），并移除 `cpu.rs` / `gpu.rs` / `online.rs` 中保存完成前的乐观假成功提示。

### 0.3 重构 AI 服务商与模型管理系统（「模型服务」，参考 Cherry Studio）

- **移除 3,926 静态模型目录依赖**：新增 [`vedionotes-core/src/model_services.rs`](crates/vedionotes-core/src/model_services.rs) 与 [`providers/discovery.rs`](crates/vedionotes-core/src/providers/discovery.rs)；仅保留轻量服务商预设（名称、徽标、协议类型、默认 Base URL，无固定模型列表），支持添加/删除自定义服务商。`provider_catalog.rs` 精简为协议枚举兼容层。
- **多协议实时模型发现**：支持 OpenAI Compatible、OpenAI Responses、Anthropic Messages（`x-api-key` + `anthropic-version`）、Google Gemini（`x-goog-api-key` + `models/` 前缀剥离 + `supportedGenerationMethods`）；支持分页（上限 10 页）、连接/请求超时（10s/25s）、取消、响应大小限制（4 MiB）、并发去重及快速切换时的过期响应丢弃（`request_id`）。
- **24 小时隔离持久化缓存（`model_service_cache.json`）**：
  - 缓存键 = `sha256(provider_id + protocol + normalized_base_url + sha256(api_key))`，**绝不保存明文 API Key**。
  - 有缓存立即展示、过期后台异步刷新；提供手动刷新与更新时间；请求失败保留上次成功缓存。
  - 手动添加的模型与手动修正的能力标签独立保存，自动刷新**绝不覆盖**。
- **模型能力分类与 `mimo-v2-tts` 拦截**：区分 `文本对话` / `多模态` / `Embedding` / `Rerank` / `TTS` / `ASR` / `图像生成` / `未知`（支持点击能力徽标手动修正）。默认模型自动选择严格跳过 TTS/ASR/Embedding/Rerank/ImageGen；总结激活前拦截不兼容模型并在界面展示自动换行警告横幅。
- **旧配置兼容与界面升级**：自动迁移旧版 `summary_profiles`（无需用户重配）；修复 `ProviderServiceSetting::default()` 默认 `enabled: true`；支持先填 API Key + Base URL **直接保存凭据或获取模型**（无需先选模型）；优先展示已配置服务商，支持搜索、收藏、排序、启停与虚拟滚动。

### 0.4 v0.1.2 测试与构建结果

- `cargo test -p vedionotes-core --lib`：**21 passed, 0 failed, 1 ignored**（含多协议分页发现、401/404/500/畸形 JSON、`mimo-v2-tts` 分类与拦截、缓存隔离与故障保留、手动模型保留、旧配置迁移）。
- `cargo test -p vedionotes-desktop --features tooling`：**20 passed, 0 failed**（含 EaseOut 无过冲曲线单调性测试、Float32 未安装自由切换测试、动态虚拟搜索、TTS 警告横幅、`request_id` 过期响应丢弃）。
- `cargo check -p vedionotes-desktop --no-default-features` & `release-quick`：**通过，0 warnings**。
- `Cargo.lock` 已同步至 `0.1.2`。

> **真机验证边界**：以上动画逐帧采样、交互回归与截图均在 Linux 无头环境完成；Windows 10/11 物理机上的 60/120Hz 体感顺滑度、DX12 渲染、自绘标题栏拖动/缩放及真实在线 API 连通性仍待用户在 Windows 真机复核。

---

## 0.5 v0.1.1 桌面窗口与 UI/UX 全面精修摘要（历史记录）

### 0.1 实机反馈根因排查与修复

1. **双击左上角 Windows 窗口图标导致应用退出**：
   - **真实原因**：`v0.1.0` 使用 Windows 默认系统标题栏（含 `WS_SYSMENU`），左上角应用图标区域属于 Win32 非客户区 `HTSYSMENU`，双击会直接触发系统命令 `WM_SYSCOMMAND → SC_CLOSE` 退出进程。
   - **修复方案**：启用 Rune 原生一体化自绘标题栏 `App::titlebar(Titlebar::new(38.0))`，并将左上角品牌区域（官方裁切 Logo + `VedioNotes` 字样）显式标记为 `.no_window_drag()`，彻底移除图标上的 `HTSYSMENU`；空白标题栏保留 `.window_drag()`，支持原生拖动、双击最大化/还原、右键与 `Alt+Space` 系统菜单。
2. **侧边栏展开/收起按钮位置跳动**：
   - **修复方案**：统一为标题栏内固定坐标的单个切换按钮 `sidebar-toggle-btn`，仅在 `PANEL_LEFT_CLOSE` / `PANEL_LEFT_OPEN` 图标与提示文本（`折叠侧边栏 (Ctrl+B)` / `展开侧边栏 (Ctrl+B)`）之间切换，无论侧边栏展开或折叠，屏幕坐标严格保持不变（已通过自动化测试断言坐标一致）。
3. **一体化自定义标题栏与原生窗口控制按钮**：
   - 标题栏高度 `38pt`，背景与侧边栏融合，使用 `cx.chrome_insets()` 预留 `insets.trailing` 给 Rune 原生 Windows 窗口控制按钮（最小化 / 最大化 / 关闭、红色悬停、Windows 11 Snap Layouts），**不重复绘制**窗口按钮。
   - 支持窗口边缘缩放、拖动、`Alt+F4`、`Alt+Space`、高 DPI 及多显示器适配（注：Windows 真机原生窗口交互仍需实机验证）。
4. **后台任务运行时的退出保护**：
   - 接入 `on_close_request` → `decide_close`：有任务运行时返回 `CloseResponse::Defer` 并弹出 `ConfirmAction::QuitWithRunningTask` 二次确认对话框（“继续运行” / “中止任务并退出”）；空闲时直接关闭。

### 0.2 整体视觉与交互精修

- **正式 Logo 与品牌净化**：使用裁切自 `icons/128x128.png` 的 48×48 RGBA 位图（`crates/vedionotes-desktop/assets/logo-48x48.rgba`，首帧零延迟），移除左上角 `Rune Native` 技术栈字样。
- **统一矢量图标体系**：新增 `crates/vedionotes-desktop/src/icons.rs`（Lucide 风格 24×24 描边 SVG），全面替换侧边栏 `H`/`+`/`L`/`Q`/`T`/`S` 等字母占位图标，并应用于工具栏、搜索框与设置导航。
- **可调宽与记忆化侧边栏**：新增 4px 拖动分割条（`176..=320px`，`Cursor::ResizeColumn`），折叠状态与宽度持久化至 `AppearancePreferences`（`sidebar_collapsed` / `sidebar_width`），支持悬停提示、`Ctrl+B`（`Cmd+B`）快捷键与弹簧动效（尊重「减少动画」设置）。
- **快捷键**：`Ctrl+B` 切换侧边栏、`Ctrl+,` 打开设置、`Esc` 关闭弹窗 / 更多菜单 / 标签或重命名编辑器。
- **设置页重构**：用左侧分组垂直导航（`通用` / `语音转文字` / `AI 接入`，宽度 `200px`，零省略截断）替换原有的多层横向标签栏，保留原有测试 key 兼容。
- **移除列表人为上限**：移除 `settings/ai/llm.rs` 中的 `.take(60)` 服务商、`.take(24)` 模型、`.take(20)` 发现模型限制以及 `library.rs` 中的 `.take(6)` 标签筛选上限，统一使用 Rune `virtual_rows` 支持全部匹配结果流畅滚动。
- **Notion 风格阅读器与操作整合**：居中 `max_w(780.0)` 无厚重边框阅读画布，优化中文排版、标题层级、引用条、代码块与表格样式；去除重复的三重标题与重复 URL（复制/导出仍保留完整原始 Markdown）；将密集按钮收敛为图标工具栏 + `lib-more-menu` 更多菜单。
- **文案与枚举清理**：全面替换用户可见的英文内部状态/枚举与开发字样（`{:?}`、`detailed`/`academic`/`meeting_minutes`/`tutorial`、`completed`/`quota_exhausted`、`Online`、`ready`/`model_required`、`download_rate_limited`、`（虚拟滚动列表）`、`Rune Native (GPU ... CpuPainter)` 等）。

### 0.3 v0.1.1 测试、构建与截图验证

- **静态检查**：`cargo check --workspace` 与 `cargo check -p vedionotes-desktop --no-default-features` 均通过（**0 warnings**）；`Cargo.lock` 中 `vedionotes-core` / `vedionotes-desktop` 已同步为 `0.1.1`（兼容 CI `--locked`）。
- **核心单元测试（`vedionotes-core`）**：**14 passed, 0 failed, 1 ignored**（需外网的抖音用例）。
- **无头 UI / 交互测试（`vedionotes-desktop --features tooling`）**：**18 passed, 0 failed**（`0.87s`），新增固定切换按钮坐标测试、后台任务退出确认 `Defer`/`Close` 测试、垂直设置导航测试以及超越第 60 项的虚拟目录测试。
- **无头渲染截图（Linux `CpuPainter`）**：已重新生成 **29 张**新版 v0.1.1 截图（含历史 `script-final.png` 共 30 张，覆盖亮色/暗色、侧边栏展开/折叠、窄屏 `960×640`、宽屏 `1440×900`、`2×` HiDPI、更多菜单及退出确认弹窗），并逐批人工检视。
- **重要说明（诚实边界）**：Linux 无头截图与自动化测试**不能代替**真实 Windows 10/11 原生窗口验收。DX12 硬件渲染、自绘标题栏拖动与边缘缩放、双击图标不退出、双击空白处最大化/还原、`Alt+Space` / `Alt+F4`、Windows 11 Snap Layouts、多显示器高 DPI、IMM32/TSF 中文输入法及真实侧边栏/文件拖放行为均需在 Windows 真机完成最终验证。

---

## 1. GitHub 推送、分支合并与发布准备状态（v0.1.0 基线记录）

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

### 5.2 全部 30 张界面截图合集（29 张 v0.1.1 新版 + `script-final.png`）

> 实际目录包含 **29 张**新版 v0.1.1 无头渲染截图（含 `1×`、`2×` HiDPI、窄屏 `960×640`、宽屏 `1440×900`、侧边栏展开/折叠、更多菜单及退出确认弹窗）以及历史 `script-final.png`（共 30 张）。以下截图均由 Linux `CpuPainter` 无头生成，**不能代替真实 Windows 原生窗口行为验证**。

| 概览（深色） | 概览（浅色） | 概览（窄屏 960×640） |
| --- | --- | --- |
| ![概览深色](screenshots/default.png) | ![概览浅色](screenshots/home-light.png) | ![窄屏概览](screenshots/home-narrow.png) |

| 概览（折叠侧边栏深色） | 概览（折叠侧边栏浅色） | 概览（宽屏 1440×900 深色） |
| --- | --- | --- |
| ![折叠深色](screenshots/home-collapsed-dark.png) | ![折叠浅色](screenshots/home-collapsed-light.png) | ![宽屏深色](screenshots/home-wide-dark.png) |

| 概览（宽屏 1440×900 浅色） | 笔记库（更多菜单） | 后台任务退出确认弹窗 |
| --- | --- | --- |
| ![宽屏浅色](screenshots/home-wide-light.png) | ![更多菜单](screenshots/library-more-menu-dark.png) | ![退出确认](screenshots/quit-confirm-dark.png) |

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
