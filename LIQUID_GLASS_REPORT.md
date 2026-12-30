# VedioNotes · Liquid Glass 验收记录

基线为 `9f5c965`，项目版本保持 `0.1.6`，Rune 固定在 `5a46d97f3f24d902425a96113798dfad66c4494f`。本次仅改工作区，未提交、推送或发布。

**本机验证到软件 Vulkan 着色器输出。** Linux 没有可用硬件适配器。通过测试专用入口，在 SwiftShader 上实际执行 Rune 的背景采样、模糊和折射，产出 [五级对照](screenshots/liquid-glass/software-vulkan/comparison.png) 与 [7 秒演示](screenshots/liquid-glass/software-vulkan/glass-lab.mp4)。正常应用仍按能力降级。硬件 GPU 性能、驱动兼容性及显存稳定性待测。

两项检查、无默认特性 release 构建、桌面测试及差异检查通过。原样工作区测试有 3 个既有本地端口权限失败，过滤这三项后 107 个用例通过。下文保留原始输出及复验步骤。

## 文件与职责

| 路径 | 改动 |
| --- | --- |
| `Cargo.toml`、`Cargo.lock`、`crates/vedionotes-desktop/Cargo.toml` | 启用 Rune 图层效果，锁定同源依赖，macOS 启用 Metal |
| `crates/vedionotes-core/src/data_management.rs` | `GlassQuality`、`AppearancePreferences` 的默认值、旧配置反序列化和保存往返测试 |
| `.gitignore`、`scripts/glass-verify.py` | 将复验脚本纳入交付，区分硬件与软件证据，编码 PNG 和可选 MP4 |
| `screenshots/liquid-glass/` | 本次离线渲染产物，按后端分目录 |
| `LIQUID_GLASS_REPORT.md` | 本报告 |

以下路径均相对 `crates/vedionotes-desktop/src/`。

| 路径 | 改动 |
| --- | --- |
| `glass/capabilities.rs`、`glass/material.rs` | 窗口能力和无障碍优先级，五组光学参数，效果槽数据打包与解码 |
| `glass/mod.rs`、`glass/renderer.rs` | 表面封装、底图、对比度、分段合成、管线缓存及失败回退 |
| `glass/lab.rs`、`glass/verify.rs`、`glass/tests.rs` | 验证图、开关和时间线，离线像素检查、性能采集、布局与交互测试 |
| `main.rs`、`scenes.rs`、`tick.rs` | 注册合成器及 glass-lab 场景，独立实验入口和按需唤醒 |
| `state/mod.rs`、`state/nav.rs`、`actions/settings.rs` | 应用状态与外观偏好读写，不改变服务商配置或凭据存储 |
| `theme.rs` | 窗口材质模式、交互反馈和缓动曲线 |
| `views/mod.rs`、`views/palette.rs` | 工作区底图与安全区、侧栏、标题栏、搜索胶囊、命令面板、Toast、确认和初始化弹窗 |
| `views/home.rs`、`views/create.rs` | 首次使用卡片、流程概览和拖放区，保留前置检查与拖入高亮 |
| `views/library.rs` | Thin 列表、阅读工具栏、更多菜单，保留虚拟列表、阅读定位与专注模式 |
| `views/result.rs`、`views/error.rs` | 可滚动顶部安全区 |
| `views/settings/mod.rs`、`views/settings/ai/llm.rs`、`views/settings/appearance.rs` | 分类栏、模型服务固定保存栏、窄屏服务商选择、快捷键弹窗和外观设置 |

## Rune 依赖与实现

- `rune` 新增 `layer-effects`，带入 `rune-render-fx` 和内置图层着色器。新增直接依赖 `rune-fx` 提供 `Fx::lens`、`LensParams`、`FxRenderer`，`rune-gpu` 提供后端、设备、纹理用途和错误作用域。均来自 `https://github.com/anomalyco/rune` 的上述修订，关闭默认功能。锁文件还解析了 Rune 的 `rune-media-av`、`rune-media-surface` 条目，未接入新的业务媒体链路。
- 核对了锁定源码中的 `rune-el/src/el/backdrop.rs`、`effect.rs`、`rune-render-fx/src/backdrop_blur/` 和着色器、`rune-fx` 的 README、参数、准备、模糊、`distort.wgsl`、gallery、`tests/integration/in_layer.rs`，以及备选 `rune-light` 的玻璃和着色器。该修订的 `rune-fx/examples/` 只有 `gallery/`、`first_glow.rs`，README 提及的 `examples/lab/` 不在检出目录。本项目自行实现实验场景。无需引入 `rune-light`，未改 Cargo 缓存。
- `cargo tree -e features -p vedionotes-desktop --locked` 和加 `--no-default-features` 的结果均包含 `layer-effects`、`rune-gpu/effects-shaders`、`uber-shaders`、`cpu-boot`、`partial-damage`。后者去掉了桌面 `tooling`。沿用 Rune 内置预编译着色器，未启用运行时 WGSL 编译。

### 采样与合成顺序

1. `views::root_view` 决定窗口模式。应用窗口保持不透明，先铺工作区与随页面变化的底图，给正文预留侧栏宽度和拖动手柄，再绘制导航与标题栏。侧栏采到的是应用内底图，正文保持安全距离。首页、新建、设置、结果、错误页的顶部留白随内容滚动，内容可进入固定栏下方。笔记阅读区单独使用不透明正文和悬浮阅读工具栏，专注模式去掉装饰。没有逐行增加折射。
2. `glass::sidebar/toolbar/panel/popover/dialog/floating_button/search_field` 创建 `El::effect`，用 `effect_data` 保存预设、主题和选项。每个可见实例按绘制顺序用索引匹配，切换和退出期间保留自身参数。`effect_backdrop(true)` 只取当前绘制位置之前的内容。`effect_applies_opacity(true)` 使自身淡入淡出时仍采到后方内容，祖先隔离层仍遵循 Rune 的采样边界。
3. `GlassRenderer` 从 `Frame::effect_slots` 取设备坐标、圆角、有效缩放、裁剪、渐隐和透明度。用 `Shape::rounded`、`FxSlot`、`FxFrame` 和 `prepare_with_encoder` 准备图层。`Frame::prepare_ui` 后由 `draw_with_backdrop` 分段绘制。在 `EffectPhase::Backdrop` 调用 `blur_backdrop`，在 `EffectPhase::Draw` 按目标格式及层原点 `draw_layer_in`。玻璃自身与文字图标分开，应用内没有逐帧读回、抓屏或上一帧反馈。
4. 半分辨率双滤波金字塔提供模糊样本。Rune 的圆角距离场计算边缘法线和倒角斜率，折射与微放大决定采样位置，色散只分离边缘 RGB 采样距离。随后恢复饱和度、压缩亮度、叠加 tint 和 veil，再加方向性高光、接触阴影。合成器传递 `srgb_blend`，镜片使用预乘 Alpha 和 `preserve_backdrop_alpha`。前景控件最后由 Rune 画出。没有启用窗口外 `El::system_material`。
5. `effect_backdrop_bounded` 与 `effect_bleed` 扩大局部复制范围，覆盖滤波、折射和阴影。每层重新取自己的绘制前缀，复用同一渲染器的金字塔、绑定和管线。搜索胶囊和选中项只对父层已滤波的内容做清晰折射。低功耗使用 Rune 的独立 `El::backdrop_blur`，不与镜片叠加。按设备键与目标格式复用管线，缩放改变槽比例，视口变化可能重分配金字塔。禁用或不再有槽、设备释放及内存压力会回收资源。
6. 合成器本身不持续请求帧。Rune 在含 backdrop 的帧仍可能整帧绘制，`partial_frames` 不保证只重画脏矩形。局部复制、滤波裁剪与局部呈现是不同环节。未自建跨帧背景缓存，避免滚动或内容更新后复用旧图。

### 预设与降级

| 材质 | 高质量目标 σ（pt） | bevel / depth（pt） | dispersion | magnification | 用途 |
| --- | ---: | --- | ---: | ---: | --- |
| Clear | 5 | 6 / 4 | 0.030 | 1.005 | 嵌套选中项和搜索胶囊，实际复用父级模糊 |
| Thin | 9 | 8 / 7 | 0.040 | 1.012 | 首页、拖放区、设置分类、笔记列表、Lab |
| Regular | 16 | 12 / 11 | 0.060 | 1.020 | 主导航、标题栏、固定栏 |
| Thick | 22 | 15 / 14 | 0.050 | 1.020 | 命令面板和对话框 |
| Floating | 16 | 13 / 12 | 0.065 | 1.025 | Toast、菜单、服务商选择，圆角 18 pt |

有效模糊为 `frost × frost_sigma`，按实际槽缩放限制在 64 设备像素。自适应深浅色通过两套 tint、veil、rim、前景色及焦点色实现。默认自动，独显或 Metal 优先高质量，其他可用硬件选均衡。均衡取消色散，深度乘 0.8、目标 σ 乘 0.82。低功耗仅主要栏和弹层保留最多 10 pt 背景模糊，饱和度 1.12。按下缩放 0.98，悬停和释放 120 ms，弹层进出 210 / 160 ms，页面 160 ms、侧栏 200 ms，均使用 EaseOut。减少动画时关闭按压缩放和过渡，保持静态 presence。

| 条件或平台 | 实现边界 |
| --- | --- |
| 用户或系统减少透明度、系统高对比 | 优先实色表面，无镜片和背景模糊。其次是用户关闭，再检查设备能力 |
| CPU、软件 GPU、GL、未就绪或不支持的后端 | 正常应用使用基础外观。实验的显式软件 Vulkan 路径仅在带 tooling 的测试二进制中存在 |
| Linux Vulkan、Windows DX12、macOS Metal | 仅允许满足能力检查的设备启用。保留 Windows 原窗口按钮和拖动区，不使用仿制按钮。未在 Windows 或 macOS 编译、运行 |
| 设备限制、采样不可用 | 创建管线前检查 `FxRenderer::supported`、目标用途和适配器。准备阶段捕获到的验证、内存或内部错误会拒绝该设备与格式，按 `effect_fallback_rect` 重绘。缺失采样图时也重绘基础表面。未注入驱动崩溃或真实显存耗尽故障 |


## 实测画面与像素验证

所有 PNG、MP4 和计时 JSON 均在 [screenshots/liquid-glass/software-vulkan/](screenshots/liquid-glass/software-vulkan/) 下。设备为 `SwiftShader Device (Subzero)`，后端 Vulkan，类别 Cpu。显式测试路径只在 `cfg(all(test, feature = "tooling"))` 编译，确认设备是 Vulkan CPU 后才允许在软件上运行同一套镜片着色器。验证未把软件适配器标为硬件。普通运行时的 CPU 回退未用于生成折射对比。

### 五级对照

上排从左到右为 A、B、C，下排为 D、E、E 背景右移 39 pt。下图直接裁切六张原始帧的相同区域并排列，未做滤镜或额外绘制。点击表中链接查看带实验状态栏的原图。

![软件 Vulkan 玻璃分级对照](screenshots/liquid-glass/software-vulkan/comparison.png)

| 级别 | 画面条件 | 1280×800 原图 |
| --- | --- | --- |
| A | 关闭，实色面板 | [A.png](screenshots/liquid-glass/software-vulkan/A.png) |
| B | 半透明填充，无采样槽 | [B.png](screenshots/liquid-glass/software-vulkan/B.png) |
| C | 模糊与雾面着色，深度 0、放大率 1、无色散和边光 | [C.png](screenshots/liquid-glass/software-vulkan/C.png) |
| D | C 加折射与微放大，无边光、阴影及色散 | [D.png](screenshots/liquid-glass/software-vulkan/D.png) |
| E | D 加轻微色散、边光和阴影 | [E.png](screenshots/liquid-glass/software-vulkan/E.png) |
| E 移动 | 固定镜片、图标和文字，右移棋盘格 | [E-moved.png](screenshots/liquid-glass/software-vulkan/E-moved.png) |

[glass-lab.mp4](screenshots/liquid-glass/software-vulkan/glass-lab.mp4) 使用 `Lab::timeline` 在确定性时间点渲染。A 到 D 各 1 秒，最后 3 秒为 E，背景持续移动。通过 ffmpeg 将 Rune 实际输出逐帧编码。24 是播放帧率，未测得硬件实时帧率。用 ffprobe 读取的原始信息如下。

```text
codec_name=h264
width=1280
height=800
r_frame_rate=24/1
duration=7.000000
nb_frames=168
```

### 命令面板深浅色对照

| 主题 | 关闭 | 完整玻璃，软件 Vulkan |
| --- | --- | --- |
| 浅色 | [palette-light-off.png](screenshots/liquid-glass/software-vulkan/palette-light-off.png) | [palette-light.png](screenshots/liquid-glass/software-vulkan/palette-light.png) |
| 深色 | [palette-dark-off.png](screenshots/liquid-glass/software-vulkan/palette-dark-off.png) | [palette-dark.png](screenshots/liquid-glass/software-vulkan/palette-dark.png) |

使用内置演示数据。十张原图解码后与测试输出的 RGBA 字节完全一致。另以正常自动策略运行同一软件设备，深浅两种命令面板均无镜片槽。矩形 `(400,62,480,300)` 与手动关闭的 RGB 平均绝对误差均为 0。

从合成后的命令面板无字区域 `x=610..679, y=171..329` 取逐像素背景，将 8 位 sRGB 还原到线性光，按相对亮度 `(L高+0.05)/(L低+0.05)` 对比实色前景令牌，取最低值。包括焦点色和控件边缘色的预测对比度。未覆盖所有实际字形抗锯齿、选中态、彩色图标、控件或任意外部内容。

| 主题 | 正文 | 次要文字 | 弱化文字 | 焦点 | 控件边缘 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 浅 | 14.42 | 7.78 | 8.53 | 6.23 | 4.58 |
| 深 | 15.04 | 9.72 | 10.33 | 8.66 | 8.05 |

这些样本满足正文 4.5∶1 和大字、焦点、边缘 3∶1。另有单元测试覆盖四种非嵌套预设的中性亮度端点及中间值。实验场景便于观察几何变形，使用薄于业务界面的遮罩。

### 光学检查原始输出

先用 128×96 的移动亮条验证背景换位及条外模糊扩散，然后在同一个 1280×800 视口切换五级。均只在测试程序回读。以下取自正式演示录制这一轮。

```text
backend=vulkan class=Cpu
backend=vulkan class=Cpu
top bevel best inward shift=3px, MAE 2.161 -> 0.676
frequency B=47946.0 C=3209.0 rim C/D=1.38 D/E=4.72 moved=14.69
dispersion on/off MAE=0.0257, restored A=0.0000, disabled D vs C=0.0000, outside=0.0000, logo=0.0000
palette-dark software Auto vs Disabled MAE=0.0000
palette-light software Auto vs Disabled MAE=0.0000
test glass::verify::glass_lab_software_vulkan ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 71 filtered out; finished in 1023.53s
```

- B 到 C 的窄线红通道水平二阶差分绝对值总和下降约 93.3%。使用面板上部无字区域，指标只反映该验证图的高频变化。
- 对 D 顶边内侧像素行在 C 中向内搜索 0 至 10 像素，最佳匹配在 3 像素处。关闭折射后与 C 相同。此值只代表该位置，未将整块面板解释为统一偏移。
- D 与 E 同时改变色散、光照和阴影，故额外固定其他参数单独关闭色散，边缘误差为 0.0257。E 移动背景后采样区域发生变化，前景图标中心 10×10 和远离面板的 200×200 背景对照误差为 0。回到 A 的边缘也回到原值。误差按 0 至 255 的 RGB 通道计算。

## 性能与未验证项

1080p 无头测试在同一个软件适配器上运行，A、E 各预热 5 帧后连续改变背景 24 帧，计时末尾读回一次以等候完成。完整样本在 [timing-0.json](screenshots/liquid-glass/software-vulkan/timing-0.json) 和 [timing-4.json](screenshots/liquid-glass/software-vulkan/timing-4.json)。原始批次计时如下。

```text
1080p stage 0 frames=24 batch including final readback=146420.80 ms
1080p stage 4 frames=24 batch including final readback=150879.08 ms
```

| 级别 | Rune total_cpu_ms 中位数 | P95 | 硬件 gpu_ms |
| --- | ---: | ---: | --- |
| A | 0.999 | 1.095 | 24 项均为 null |
| E | 1.083 | 2.336 | 24 项均为 null |

Rune 的 CPU 指标统计更新、编码及提交。软件栅格化的完成等待体现在批次墙钟时间内，两类时间口径不同。两轮计时中 Rune UI 层 `layer_allocations` 增量为 0，这个计数不含全部 Fx 资源，不能证明显存稳定。

- 物理 GPU 上的 1080p 60 FPS、增加 2–4 ms 的预算、长时间显存趋势、原生窗口静止时的提交次数及反复缩放时的实际资源分配均未验收。没有把软件 CPU 时间或视频播放速度换算成 GPU 性能。
- 虚拟运行时验证尺寸 860×560、960×640、1280×800、1440×900、1920×1080 与缩放 100%、125%、150%、200% 的 20 种组合，覆盖首页、命令面板命中及切换笔记库。53 个注册场景另行执行既有 4 档布局矩阵。软件 Vulkan 还在同设备执行 860×560 @1、960×640 @1.25、1280×800 @1.5、1440×900 @2、1920×1080 @1 的调整尺寸检查。未在实机逐档核对全部页面。
- 低功耗背景模糊走 Rune 内置路径，已验证模式和槽数量，未单独拍摄这一档。CPU/软件回退与减少透明度、高对比和交互优先级有运行时测试。尚未实测原生 CPU 窗口、真机输入法、Windows 标题栏、各桌面系统无障碍通知及混合 DPI 跨屏拖动。
- 质量选择由偏好、设备和运行时能力决定，未实现按实时帧耗自动逐级限速。没有高光跟随、呼吸动画、形状融合或额外的实时绘制循环。

## 编译与回归测试

Linux 环境，`rustc 1.101.0`。首次并行构建中测试和 release 编译进程均收到 `(signal: 9, SIGKILL: kill)`。之后设置 `CARGO_BUILD_JOBS=1` 并串行执行。没有改 release 优化参数。以下是命令和最终输出摘录，完整本地日志在忽略目录 `target/glass-validation/` 下。


```text
$ cargo check --workspace --locked
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.44s
```

```text
$ cargo check -p vedionotes-desktop --no-default-features --locked
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.23s
```

```text
$ cargo build -p vedionotes-desktop --release --no-default-features --locked
    Finished `release` profile [optimized] target(s) in 5m 44s
```

`git diff --check` 退出码为 0，无输出。release 可执行文件为 `target/release/VedioNotes`。

### 未过滤的工作区测试

`cargo test --workspace --locked` 退出码 101，核心库先失败，Cargo 未继续执行桌面测试。三个失败用例都在构建本地模拟服务器时执行 `TcpListener::bind("127.0.0.1:0")`，受沙箱限制在进入请求断言之前失败。与基线 [V016_REPORT.md](V016_REPORT.md) 的原始记录同名、同行、同一错误。`git diff --exit-code 9f5c965 -- crates/vedionotes-core/src/providers/discovery.rs` 退出码 0。没有改动发现服务或将这些测试标为忽略。原始失败段如下。

```text
failures:

---- providers::discovery::tests::discovery_handles_401_404_500_and_malformed_json stdout ----

thread 'providers::discovery::tests::discovery_handles_401_404_500_and_malformed_json' (471) panicked at crates/vedionotes-core/src/providers/discovery.rs:342:63:
called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- providers::discovery::tests::google_discovery_strips_prefix_and_reads_methods stdout ----

thread 'providers::discovery::tests::google_discovery_strips_prefix_and_reads_methods' (472) panicked at crates/vedionotes-core/src/providers/discovery.rs:342:63:
called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }

---- providers::discovery::tests::openai_discovery_paginates_and_classifies_mimo_tts stdout ----

thread 'providers::discovery::tests::openai_discovery_paginates_and_classifies_mimo_tts' (473) panicked at crates/vedionotes-core/src/providers/discovery.rs:342:63:
called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }


failures:
    providers::discovery::tests::discovery_handles_401_404_500_and_malformed_json
    providers::discovery::tests::google_discovery_strips_prefix_and_reads_methods
    providers::discovery::tests::openai_discovery_paginates_and_classifies_mimo_tts

test result: FAILED. 38 passed; 3 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.14s

error: test failed, to rerun pass `-p vedionotes-core --lib`
```

### 单独运行桌面与剩余测试


```text
$ cargo test -p vedionotes-desktop --locked
test result: ok. 69 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 21.02s
```

```text
$ cargo test --workspace --locked -- --skip providers::discovery::tests
test result: ok. 38 passed; 0 failed; 1 ignored; 0 measured; 3 filtered out; finished in 0.12s
test glass::renderer::cache_retains_pipelines_across_zoom_and_retires_changed_targets ... ok
test glass::renderer::live_lens_probe ... ignored, requires a hardware GPU
test glass::tests::contrast_after_linear_shader_transfer_at_body_extremes ... ok
test glass::tests::lab_drag_scroll_switches_and_recording_are_independent ... ok
test glass::tests::lab_switches_isolate_filter_geometry_and_spectrum ... ok
test glass::tests::optical_presets_obey_point_ranges_and_device_limit ... ok
test glass::tests::blur_only_and_off_have_no_lens_or_second_filter ... ok
test glass::tests::quality_and_accessibility_precede_device_preferences ... ok
test glass::tests::fallback_and_rest_do_not_require_a_gpu_or_redraw ... ok
test glass::verify::glass_lab_acceptance ... ignored, captures GPU-only glass evidence and optional hardware timestamps
test glass::verify::glass_lab_software_vulkan ... ignored, requires a software Vulkan ICD, never reports hardware timings
test glass::tests::sidebar_drag_and_focus_keep_document_clear_of_controls ... ok
test glass::tests::layered_scroll_and_settings_invalidation ... ok
test glass::tests::ordered_slots_and_real_hits_across_sizes_and_scale ... ok
test views::tests::check_scene_layouts_at_supported_breakpoints ... ok
test result: ok. 69 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 12.65s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

正常自动化测试共 38 个核心和 69 个桌面用例通过。已有在线下载测试和文档测试各忽略一项。3 个按设备选择的渲染测试默认忽略，软件 Vulkan 用例已单独通过。修正了窄窗实验图文越界、底图布局溢出、减少动画时旧槽残留以及外观选项挤压快捷键区域的问题。未放宽既有布局和交互断言。

### 硬件探针与复验

本机未指定软件 ICD 时执行下列探针，设备初始化失败，未生成硬件目录或硬件截图。

```text
$ cargo test -p vedionotes-desktop --locked -- --ignored --exact glass::renderer::live_lens_probe --nocapture
Error: "no GPU adapter: No suitable graphics adapter found; noop not requested, vulkan drivers/libraries could not be loaded, metal not requested, dx12 not requested, gl not requested, webgpu not requested"
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 71 filtered out; finished in 0.00s
```

有硬件的主机上可从仓库根目录执行以下命令。脚本会先跑硬件移动亮条探针，再跑完整验收。未检测到目标设备、像素断言失败或没有匹配测试都会停止。视频需要 PATH 中有支持 libx264 的 ffmpeg。不带 `--video` 只输出静帧和计时。

```sh
python3 scripts/glass-verify.py --video
VEDIONOTES_GLASS_LAB=1 cargo run -p vedionotes-desktop --locked
```

硬件输出目录为 `screenshots/liquid-glass/hardware/`。1080p A 和 E 各预热 30 帧再采集 120 帧。仅当硬件时间戳可用时比较 GPU 中位数与 P95。还需用平台工具记录实际窗口帧率、静止提交、显存和缩放过程。交互实验中拖动棋盘格、滚轮滚动图文，可切换 A–E 或分别开关模糊、折射和色散。另可通过工具场景名 `glass-lab`、`glass-lab-motion` 进入。实验场景隔离业务后端。

本机软件 Vulkan 复验命令如下。其他机器需将 ICD 路径改为自己的软件 Vulkan 驱动。由测试在独立软件设备上直接执行镜片着色器，应用发布版没有此绕过设备选择的入口。

```sh
VK_ICD_FILENAMES=/opt/meta-chromium/vk_swiftshader_icd.json python3 scripts/glass-verify.py --software-vulkan --video
```
