# VedioNotes v0.1.6 优化核对与验证报告

本次在接手时的未提交工作区上续做。按 `../codex-task-v016.md` 定范围，对照 `../VedioNotes-UI-review.html` 的六组建议与验收条件，参考 `DESIGN_PLAN.md`、`IMPLEMENTATION_REPORT.md`，逐项核对工作区差异、实际事件路径和测试。保留既有改动。v0.1.6 是本轮目标，工作区包版本仍为接手时的 **0.1.5**。本轮没有提交、推送或修改版本号。

## 1. 逐项核对

| 优先级与项目 | 接手时 | 最终状态与实现 |
| --- | --- | --- |
| P0 首页首次引导 | 已有首篇卡片、输入区、配置分流和最近记录 | **完成**。只有首页快照确认零笔记、零任务才进入引导。主页和新建页共用链接、文件与风格。只缺总结时一步进入模型服务，转写按 CPU、Whisper 或在线模式选页。选文件时保留原链接，清除文件后可继续用链接。已有记录从首页快照取最近笔记和任务，不受列表筛选影响。读取失败显示错误，后台可用时允许重试。 |
| P0 就绪状态与前置检查 | 已有三行检查和按钮、Enter 共用校验，风格及仅保存凭据的等待状态不完整 | **完成**。统一首页、侧栏、新建与提交的判断。校验来源、运行中任务、在线档、所选本地模型、运行时、词表、总结凭据、启用风格和保存状态。凭据响应带检查编号。已知阻塞禁用开始键，Enter 也不能派发任务。资源或凭据状态未知显示待检查，后端最终校验。风格修复页可直接选用可用风格，保留有效草稿，识别旧风格 ID，并按启动时风格显示结果。 |
| P0 音频与配图 | 已按任务、类型和请求编号隔离，但筛选任务可能让附件关联丢失 | **完成**。任务记录保留完整集合，仅在显示时筛选。以任务记录的 `note_id` 关联笔记，不按当前选中行猜测归属。两类生成分别显示进度、打开入口和失败重试，拒绝过期事件。A 发起、切至 B、A 晚返回、再回 A 的回归已通过。关联保留在应用会话内。 |
| P0 语义检索 | 已具备独立请求编号、提交文本和失败重试 | **完成**。保留请求编号、查询文本、当前输入和忙碌状态联合校验。区分待提交、检索中、零命中、失败、命中。编辑、更换模式或清除筛选使旧请求失效。后台刷新笔记库时不再把语义问题当成全文查询。测试含 A→B→A 和过期失败。 |
| P1 CPU / GPU 设置 | CPU 已合并两行模型选择与详情，外部检测默认折叠。Whisper 选择和就绪判断仍可能不一致 | **完成**。CPU 仅展开所选行，区分已安装、已选择待下载、缺组件和当前启用。Whisper 对照后端首个启用的本地配置档和对应已校验模型，保存中不标当前启用。下载结束清理进度，CUDA 与 CPU 回退说明分开。外部资源按需展开，缺少可选环境作中性提示。保留只读解除引用和托管删除确认。 |
| P1 模型服务 | 已有固定栏、折叠参数和筛选。模型行有重复收藏按钮，启动时可能未加载生效配置档 | **完成**。底栏独立于滚动表单，显示当前模型、修改或保存状态和保存并启用。窄窗使用可折叠服务商选择器。首次按生效配置档加载本地缓存，不主动联网。地址、协议和凭据变更使旧测试结果失效，连接结果紧邻凭据输入。修复自定义服务商定义与凭据写入顺序。每个模型仅一个收藏键，支持收藏、最近启用、能力和文本组合筛选。 |
| P1 笔记库自适应与专注阅读 | 三档已实现。基线测试无法定位第 9 行，专注时仍显示元信息和截图 | **完成**。≥1280 逻辑点默认三栏，保留用户折叠偏好。960–1279 自动图标导航。低于 960 列表和正文单栏切换。焦点使用 Rune 实际虚拟行键。返回保留选中、标签、列表偏移和焦点。专注隐藏导航、列表、正文外工具、来源、标签、附件和截图，可由按钮或 Esc 退出。宽表格使用 Rune Markdown 的内部横向滚动。 |
| P2 全局命令面板 | 有弹层、过滤和点击跳转，缺原生 Command 键处理、自动聚焦与键盘执行 | **完成**。应用内默认 Ctrl+K 或标题栏搜索图标打开。兼容原生命令键和带修饰键文本事件，支持中文输入、上下选择、回车执行、Esc 与点外关闭。使用 Rune 模态焦点限制，与侧栏共用跳转、返回页和临时凭据清理。无运行任务时隐藏进度命令。 |
| P2 快捷键管理 | 仅静态展示，恢复默认只弹提示 | **完成**。设置 → 外观与界面 → 快捷键 → 管理，可录入、停用、恢复三组全局快捷键。支持 Ctrl 或 ⌘ 加字母、逗号及可选 Shift，提示冲突，保留常用编辑组合和 Esc。修改写入外观偏好。 |
| P2 骨架加载 | 只有首页占位 | **完成**。首页、笔记列表、正文、任务、语义检索、模型列表共用静态占位。保留加载说明，进入成功、零命中或错误后撤下占位。无闪烁动效，适配减少动画偏好。 |

### 等价实现和范围边界

- **降级**。专注模式切换时依据可滚动范围的相对进度恢复正文。重排后无法保证同一个字落在原像素位置。长文往返误差小于 2 逻辑点的用例已通过。普通列表按实际滚动偏移恢复。
- **范围说明**。最近模型按服务商保存最多 10 个去重的最近启用 ID，筛选范围是该服务商当前可见模型集合。附件仍由核心生成独立文件，未增加跨重启附件索引。快捷键仅在本应用窗口内生效。
- **兼容性**。服务商设置新增 `favoriteModels`、`recentModels`，外观新增 `shortcuts`，均带 serde 默认值，旧配置可读取。保留原数据库结构和偏好版本。未引入新依赖，沿用锁定 Rune 的虚拟行、焦点、弹层、滚动和文本输入接口。

## 2. 文件清单

以下区分本轮实际写入和上轮已存在的改动，便于在未提交的混合工作区中复核。

| 路径前缀 | 本轮写入文件 | 用途 |
| --- | --- | --- |
| `crates/vedionotes-core/src/` | `data_management.rs` | 外观快捷键默认值及配置落盘、回读测试 |
| `crates/vedionotes-desktop/src/` | `main.rs`、`tick.rs`、`theme.rs`、`scenes.rs` | 原生按键、事件归并、骨架样式、演示场景 |
| 同上 | `actions/settings.rs`、`actions/tasks.rs` | 设置保存、任务记录完整刷新 |
| 同上 | `state/mod.rs`、`state/settings.rs`、`state/task.rs`、新增 `state/shortcuts.rs` | 就绪、风格兼容、启动快照、快捷键绑定 |
| 同上 | `views/mod.rs`、`views/home.rs`、`views/create.rs`、`views/library.rs`、`views/result.rs`、`views/tasks.rs`、新增 `views/palette.rs` | 导航、入口、阅读、附件、加载与命令面板 |
| 同上 | `views/settings/appearance.rs`、`views/settings/ai/llm.rs`、`views/settings/ai/prompts.rs`、`views/settings/transcription/gpu.rs` | 快捷键、服务商表单、模型列表、风格修复、Whisper |
| 同上 | `views/tests.rs` | 接手时已有的未跟踪测试文件，续补真实点击、键盘、晚返回及布局测试 |
| 仓库根目录 | `V016_REPORT.md` | 本报告 |

以下文件已有差异，本轮沿用并核对，没有覆盖。

- 核心 `crates/vedionotes-core/src/` 下的 `commands.rs`、`model_services.rs`，包括收藏、最近模型、激活记录和兼容性测试。
- 桌面 `crates/vedionotes-desktop/src/` 下的 `actions/capabilities.rs`、`actions/mod.rs`、`events.rs`、`icons.rs`、`state/library.rs`、`views/error.rs`、`views/progress.rs`、`views/qa.rs`。
- 桌面 `crates/vedionotes-desktop/src/views/settings/` 下的 `mod.rs`、`about.rs`、`data.rs`、`resource_widgets.rs`、`ai/mod.rs`、`ai/capabilities.rs`、`transcription/cpu.rs`、`transcription/online.rs`。
- 接手前已改的 `.github/workflows/release.yml`、`Cargo.toml`、`Cargo.lock` 和已有未跟踪文档均保留。

## 3. 验证与原文

在 Linux 工作区使用已锁定的 Cargo 依赖，离线构建。临时目录和字体缓存放在 `target/v016-tmp/` 下，未写入用户配置目录。代码检查、测试和截图均在本会话实际执行。

### 接手基线与分组回归

基线 `cargo test --locked -p vedionotes-desktop` 发现虚拟行键错误。Rune 的行标识由 `virtual_rows` 指定，内部的 `lib-item-*` 不是最终可定位键。统一使用 `lib-row-*` 后保留了偏移和焦点断言。

```text
missing lib-item-9
test result: FAILED. 44 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.44s
```

中间新增的两项测试曾因场景选取失败。附件重试需要已启用语音合成的样例，改用含该能力的场景。Whisper 测试改用已注册的 GPU 场景。两项均在最终套件中通过。

P0 依次运行 `cargo check --workspace`、`cargo test --locked -p vedionotes-desktop`。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.09s
    Finished `test` profile [unoptimized + debuginfo] target(s) in 7.44s
test result: ok. 47 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.82s
```

P1 重跑上述两条命令，另跑 `cargo test --locked -p vedionotes-core --lib model_services`。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.60s
    Finished `test` profile [unoptimized + debuginfo] target(s) in 8.39s
test result: ok. 50 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.23s
    Finished `test` profile [unoptimized + debuginfo] target(s) in 22.21s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 33 filtered out; finished in 0.03s
```

P2 重跑工作区检查和桌面测试。随后又增加风格兼容、启动快照、修复导航及宽表格回归，最终结果见下一节。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.33s
    Finished `test` profile [unoptimized + debuginfo] target(s) in 25.65s
test result: ok. 54 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.60s
```

### 最终工作区与桌面验证

`cargo check --workspace` 退出码 0，零 error、零 warning。最后独立复跑的完整输出如下。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.14s
```

`cargo test --locked -p vedionotes-desktop` 退出码 0。以下保留全部桌面用例及结果原文。

```text
running 58 tests
test brand_icons::tests::all_bundled_lobe_icons_have_valid_view_boxes ... ok
test brand_icons::tests::transcription_engine_icons_resolve ... ok
test brand_icons::tests::preset_and_model_icons_are_distinguished ... ok
test tests::close_guard_defers_exit_when_task_is_running ... ok
test tests::create_view_rejects_unsupported_url_and_accepts_drop_file ... ok
test tests::duplicate_toasts_merge_with_count_badge ... ok
test tests::create_view_selects_style_and_starts_task ... ok
test tests::candidate_disappears_on_add_and_reenters_on_dereference ... ok
test tests::middle_ellipsis_preserves_prefix_and_filename ... ok
test tests::library_tags_editor_and_sort_tabs_update_state ... ok
test tests::model_services_search_and_virtual_list_scale_beyond_old_caps ... ok
test tests::library_virtual_list_search_and_two_step_delete ... ok
test tests::model_services_tts_warning_and_zero_static_dump ... ok
test tests::provider_discovery_discards_stale_responses_on_rapid_switch ... ok
test tests::hidpi_and_narrow_viewport_render_cleanly ... ok
test tests::online_asr_fallback_selector_clears_and_sets_fallback ... ok
test tests::prompt_editor_modifies_builtin_style_body_in_place ... ok
test tests::qa_web_search_results_and_unsafe_link_guard ... ok
test tests::sensevoice_failed_save_restores_previous_task_model ... ok
test tests::sensevoice_float32_preferred_but_not_enabled_when_missing ... ok
test tests::result_markdown_renders_with_selectable_nodes ... ok
test tests::settings_appearance_switches_theme_and_density ... ok
test tests::sensevoice_row_and_detail_require_verified_components_and_cpu_mode ... ok
test tests::sidebar_toggle_stays_at_fixed_coordinates_and_never_jumps ... ok
test tests::tasks_virtual_list_bounds_mounted_nodes_for_large_history ... ok
test tests::transition_curves_are_zero_overshoot_ease_out_with_exact_durations ... ok
test theme::contrast_tests::controls_and_semantic_text_are_legible ... ok
test theme::contrast_tests::primary_press_is_immediate_and_follows_motion_preference ... ok
test views::only_matching_opening_heading_is_hidden ... ok
test tests::settings_vertical_rail_switches_all_sections ... ok
test views::tests::attachments_survive_task_filters_and_failed_retries_stay_local ... ok
test tests::sidebar_navigation_switches_all_primary_views ... ok
test tests::standalone_resources_page_is_removed_and_integrated_in_four_pages ... ok
test views::tests::first_note_repairs_summary_and_preserves_draft ... ok
test views::tests::empty_results_never_fall_back_to_normal_rows ... ok
test views::tests::late_attachment_follows_its_own_task_and_kind ... ok
test views::tests::focus_reading_restores_scroll_after_reflow ... ok
test views::tests::legacy_styles_can_be_reused_and_missing_styles_can_be_repaired ... ok
test views::tests::home_recent_notes_survive_library_filtering ... ok
test views::tests::loading_placeholders_yield_to_errors_results_and_content ... ok
test views::tests::minimum_window_task_and_recovery_actions_are_reachable ... ok
test views::tests::library_breakpoints_and_back_preserve_list_position ... ok
test views::tests::model_favorites_recent_and_capability_filters_share_the_same_rows ... ok
test views::tests::missing_transcription_routes_to_the_selected_engine_and_returns_to_draft ... ok
test views::tests::narrow_reader_keeps_wide_table_inside_body ... ok
test views::tests::narrow_provider_picker_and_add_form_preserve_edits ... ok
test views::tests::pending_saves_and_stale_credential_checks_do_not_enable_start ... ok
test views::tests::native_commands_search_navigate_and_return_without_touching_draft ... ok
test views::tests::result_retains_the_style_chosen_when_starting ... ok
test views::tests::provider_form_restores_active_profile_and_ignores_old_connection_results ... ok
test views::tests::model_save_bar_stays_outside_the_scrolling_form ... ok
test views::tests::semantic_results_match_submission_and_late_failures_are_ignored ... ok
test views::tests::settings_exit_via_palette_and_modal_priority_match_sidebar_navigation ... ok
test views::tests::shortcut_recording_detects_conflicts_disables_and_resets_bindings ... ok
test views::tests::system_theme_and_keyboard_focus_follow_the_environment ... ok
test views::tests::whisper_readiness_uses_the_enabled_profile_and_verified_model ... ok
test views::tests::start_and_enter_share_source_profile_style_and_save_guards ... ok
test views::tests::check_scene_layouts_at_supported_breakpoints ... ok

test result: ok. 58 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.20s
```

`cargo check --locked -p vedionotes-desktop --no-default-features` 和 `cargo build --locked -p vedionotes-desktop` 均退出 0，完成行依次如下。`git diff --check` 退出 0，无输出。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.28s
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.44s
```

### 核心库补充验证

`cargo test --locked -p vedionotes-core --lib` 退出码 101。3 项既有服务商发现测试在 `crates/vedionotes-core/src/providers/discovery.rs:342` 尝试绑定本机临时端口 `127.0.0.1:0` 时被当前沙箱拒绝，尚未执行请求断言。没有更改这些测试或其生产实现。原始失败段如下。

```text
failures:

---- providers::discovery::tests::discovery_handles_401_404_500_and_malformed_json stdout ----

thread 'providers::discovery::tests::discovery_handles_401_404_500_and_malformed_json' (665) panicked at crates/vedionotes-core/src/providers/discovery.rs:342:63:
called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- providers::discovery::tests::google_discovery_strips_prefix_and_reads_methods stdout ----

thread 'providers::discovery::tests::google_discovery_strips_prefix_and_reads_methods' (666) panicked at crates/vedionotes-core/src/providers/discovery.rs:342:63:
called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }

---- providers::discovery::tests::openai_discovery_paginates_and_classifies_mimo_tts stdout ----

thread 'providers::discovery::tests::openai_discovery_paginates_and_classifies_mimo_tts' (667) panicked at crates/vedionotes-core/src/providers/discovery.rs:342:63:
called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }


failures:
    providers::discovery::tests::discovery_handles_401_404_500_and_malformed_json
    providers::discovery::tests::google_discovery_strips_prefix_and_reads_methods
    providers::discovery::tests::openai_discovery_paginates_and_classifies_mimo_tts

test result: FAILED. 38 passed; 3 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.12s

error: test failed, to rerun pass `-p vedionotes-core --lib`
```

`cargo test --locked -p vedionotes-core --lib -- --skip providers::discovery::tests` 退出码 0，仅过滤上述 3 项。另有 1 项在线下载测试带原有忽略标记。摘录新增兼容性用例与最后统计。

```text
test data_management::appearance_tests::legacy_appearance_and_shortcut_overrides_round_trip ... ok
test model_services::tests::model_filters_accept_legacy_settings_and_bound_recent_ids ... ok
test services::douyin_native::tests::live_downloads_public_douyin_audio_without_hanging ... ignored, requires live Douyin network access
test result: ok. 38 passed; 0 failed; 1 ignored; 0 measured; 3 filtered out; finished in 0.12s
```

### 无头界面与交互验证

- `check_scene_layouts_at_supported_breakpoints` 对 51 个注册场景逐一运行 860×560 @1、960×640 @1.25、1280×800 @2、1440×900 @1，共 204 次布局检查，未检出溢出警告。各场景使用其设定的深浅主题，未穷举主题与缩放的全部组合。
- 另用实际构建的 `target/debug/VedioNotes --list-scenes --json` 核对注册数，用 `--scene`、`--size`、`--scale`、`--snap` 和 `--tree` 渲染下表。逐个读取 PNG 尺寸及元素树 warnings。输出在构建临时目录，不替换仓库旧截图。
- 960×640 模型服务表单滚动区结束于 y=586，固定栏从 y=586 开始，保存按钮 y=598–628。无头测试滚动后再次定位并真实点击。860×560 命令面板位于 (190, 62)，宽 480、高 335。首次检查发现快捷键重置按钮在 1280×800 首屏下缘，已把管理区移到字体说明前。复测 y=664.5–694.5，已补可见范围断言。

```text
home-first-use 960x640 @1.25 1200x800 warnings=0
create-dark 1280x800 @1 1280x800 warnings=0
library-dark 860x560 @1 860x560 warnings=0
settings-transcription-cpu-float32 1280x800 @1 1280x800 warnings=0
settings-transcription 960x640 @1.25 1200x800 warnings=0
settings-ai-openai-profiles 960x640 @1.25 1200x800 warnings=0
result-light 1440x900 @1 1440x900 warnings=0
palette-dark 860x560 @1 860x560 warnings=0
shortcuts-light 1280x800 @2 2560x1600 warnings=0
library-semantic-error 960x640 @1 960x640 warnings=0
```

## 4. 遗留风险与跳过项

- **跳过实机验收**。当前环境只有 Linux 无头验证，未操作 Windows 真机上的输入法、真实文件拖放、超长路径、系统凭据库、原生文件对话框和 GPU 合成。中文输入、焦点、键盘和按钮命中已用 Rune 合成事件覆盖。
- **跳过外部服务与资源操作**。未使用真实凭据、调用付费模型、下载大型模型或执行删除。附件及检索使用合成结果事件验证归属和时序，尚需真实服务确认网络及文件可用性。上述 3 项端口测试需在允许本地监听的环境复跑。
- **状态边界**。附件会话关联依赖成功写入的任务与历史笔记对应关系。缺少可靠关联时库内不展示该附件。未检验重启后恢复附件，也没有把附件路径写入历史数据库。未知凭据或资源状态仍可能在后端校验时失败。
- **工具链**。当前稳定工具链缺少 rustfmt 组件，未自动格式化。已检查差异空白和编译警告。
