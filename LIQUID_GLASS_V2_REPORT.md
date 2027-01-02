# VedioNotes · Liquid Glass 第二轮验收

## 交付摘要

版本保持 **0.1.6**。在 Linux 运行 Rune 的真实视图、事件处理、背景采样及镜片着色器。本文的所有图像和视频均来自 **软件 Vulkan**。常规应用对该设备保留基础外观，测试入口显式启用同一套光学管线。没有测得物理 GPU 帧率、GPU 耗时或显存占用趋势。

任务书标注的 `83f457c` 在本地对象库中不存在。本地 HEAD 是 `9f5c965`，工作区包含未提交的第一轮实现。改前对照取自本轮开工时保留的第一轮源码快照及 18 张原始渲染图，参数与[第一轮记录](LIQUID_GLASS_REPORT.md)交叉核对。未将这些图标成其他提交的产物。未改变 Rune 锁定修订 `5a46d97f3f24d902425a96113798dfad66c4494f`，未改 Cargo 缓存源码、提交、推送、发布或操作标签。

## 九阶段核对

| 阶段 | 落地与取舍 |
| --- | --- |
| 1 设计系统 | 沿用 `Tokens` 统一配色、层次、字号、间距、圆角、投影和反馈曲线。浅色窗口/内容/正文为 `#F5F5F7 / #FFFFFF / #1D1D1F`，深色为 `#18181B / #222226 / #F5F5F7`。白字主按钮蓝调至 `#0061CB / #0065CF`，成功色为 `#186831 / #30D158`。字号按 26/17/14/13/12 pt 分层，标题行高 32，正文 21，阅读 23。系统字体优先，保留 Inter 及中文回退。小钮 9、输入与常规按钮 11、卡片 16、浮层 20–22 pt。控件高 34，紧凑 30。普通控件用连续曲率，镜片按 Rune 支持的圆角距离场匹配。 |
| 2 环境色 | 移除大块圆形拼接。两片平滑高斯色场在归一化坐标上采样，160×100 RGBA 纹理按六套配色和深浅主题惰性缓存，随视口缩放。峰值 Alpha 为 28/255、36/255。概览雾蓝淡紫，新建青绿湖蓝，笔记库蓝薄荷，问答蓝紫，任务蓝灰，设置淡紫雾蓝。画在工作区最底层，静止时无背景计时器。 |
| 3 光学 | 在每个 `effect_backdrop` 槽采样此前的绘制内容。Rune 双滤波金字塔提供雾化采样，边缘法线控制折射和色散，前景在镜片之后绘制。压低遮罩、着色和金属亮边，直边工具栏再减弱边光及阴影。见下文的实测对比度和五级对照。 |
| 4 导航 | 10 pt 外间距、8–10 pt 内间距、22 pt 圆角的 Regular 侧栏。独立选中胶囊在固定按钮下方移动，保留宽度拖动、折叠和持久化，窗口宽度小于 1280 pt 时自动收成图标栏。 |
| 5 标题与搜索 | 合并标题栏底边，38 pt 拖动带保留系统按钮占位、Logo 非拖动区和固定折叠按钮。搜索入口为 192×30 pt 的 Clear 镜片，显示实际快捷键。可滚动文档预留随内容一起滚动的安全区，阅读器和模型表单也能在悬浮栏下滚动。 |
| 6 页面 | 概览收窄服务状态区，最近笔记和任务用轻列表，保留首次引导。新建保留拖入高亮和创建前校验。笔记库按导航、Thin 列表和不透明阅读区分层，虚拟行只显示已加载摘要或来源和风格，不额外读盘。专注模式移除装饰。设置分组、输入、开关、分段及模型保存栏统一样式。SenseVoice 将首选、文件已安装、共享组件就绪与当前启用分开判断，保存或所选模型下载期间不报启用。命令面板有融合搜索、键盘焦点及操作提示。确认框、菜单、Toast 共享浮层规则，Toast 为底部操作留 88 pt 并按到期时间唤醒。 |
| 7 动效 | 悬停 120 ms、常规按压 85 ms、释放 160 ms、页面 160 ms、侧栏宽度 245 ms、弹层入/出 210/160 ms、分段与导航滑块 190 ms。主操作沿用即时按下契约，缩放 0.98，减动画时取消缩放和插值。开关有独立弹性滑块和颜色过渡。Rune 的 `LensParams.light_angle` 会改变着色器内正反向高光，搜索和导航小镜片按指针位置平滑偏转，限幅 ±0.5 弧度，离开归零，误差小于 0.004 时停止请求帧。使用原生框架插值，未实现多镜片融合。 |
| 8 生效反馈 | `Mode::for_window` 处理偏好、系统和能力。合成器单独报告实际绘制的镜片档位、原生模糊、基础绘制、CPU 或失败原因。原生模糊同时核对准备记录和金字塔状态。设置可见且结果改变，或自动上限改变时才更新界面。替换设备或目标格式清空拒绝状态。临时失败后满 5 秒在下次绘制时重试，无轮询计时器。 |
| 9 性能与兼容 | 自动、高质量、均衡、低功耗、关闭五档。高对比和减少透明度优先于用户选择。明确识别到的独显或 Metal 优先高质量，其余支持的集显自动从均衡开始。CPU、软件、未知或虚拟设备保守降级。按设备及格式复用管线，限制采样范围，嵌套镜片复用父级模糊，不为列表每行做折射。尺寸改变会调整采样资源，不复用上一帧背景。 |

自动模式只采样 2–50 ms 的连续帧间隔，每 30 帧为一窗，超过 21 ms 记为慢帧。连续两窗各至少 9 个慢帧则降一档，连续五窗各至多 1 个慢帧则恢复一档。过长空闲和非采样帧打断计数，手动选择清除自动上限。这个信号包含宿主调度、显示刷新与 CPU 开销，无法单独归因于 GPU。没有为了统计主动发帧。应用路径不截图、不回读像素，离线取证入口才读回帧。

## 材质定值与取样

表中均为高质量，长度单位为 pt。遮罩两列按浅色 / 深色排列。Clear 在正式界面只作为嵌套镜片，第一轮这一分支实际固定为 0.15。其余材质的旧值按第一轮公式换算。

| 材质 | veil 改前 | veil 改后 | σ 改前→改后 | 倒角 / 深度 改前→改后 | 色散 改前→改后 | 放大率 改前→改后 | 阴影 改前→改后 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Clear | .15 / .15 | .20 / .27 | 嵌套均为 0 | 6 / 4 → 6 / 3.5 | .030 → .022 | 1.005 → 1.003 | .070 → .024 |
| Thin | .72 / .880 | .53 / .735 | 9 → 9 | 8 / 7 → 8.5 / 7.4 | .040 → .033 | 1.012 → 1.009 | .060 → .024 |
| Regular | .78 / .895 | .59 / .750 | 16 → 16 | 12 / 11 → 11 / 9 | .060 → .042 | 1.020 → 1.004 | .090 → .036 |
| Thick | .84 / .910 | .69 / .790 | 22 → 22 | 15 / 14 → 14 / 12 | .050 → .035 | 1.020 → 1.009 | .240 → .135 |
| Floating | .80 / .900 | .56 / .750 | 16 → 15 | 13 / 12 → 11 / 10 | .065 → .044 | 1.025 → 1.008 | .210 → .105 |

- 着色量浅/深从 .04/.18 调至 .018/.135。霜化传递系数 .43/.60，独立反算滤波 σ，限制到 64 设备像素。均衡档关闭色散、深度乘 .8、σ 乘 .82。低功耗只在主要栏与弹层用 Rune 原生模糊，最多 10 pt。
- 浅色 rim 从统一 .56 调到 Regular .09、Thin .15、Thick .18、Floating 和 Clear .245。深色由统一 .22 调到上述各值的 .44 倍。直角固定栏的 rim 与阴影再分别乘 .36 和 .24。
- 深色 Thin 高于建议起调区间。Rune 在线性光中混合 veil，纯白底在雾化后仍会贡献明显亮度。选择 .735 并提高覆盖任意背景的前景对比度，避免每帧读回。Clear 的旧嵌套遮罩很薄，新值限制父级高亮透入。实验棋盘保留独立 .42/.69 遮罩，以便测量光路。

## 改前改后截图

所有链接指向仓库内的无损原图。改前、改后主图均为 1440×900，同一批离线演示数据。小窗和大窗补查使用改后代码。设置首页为外观与布局，弹窗使用删除笔记确认框并同时展示保存提示。

| 页面 | 改前 1440×900 | 改后 1440×900 | 改后 860×560 | 改后 1920×1080 |
| --- | --- | --- | --- | --- |
| 概览 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/home-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/home-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/home-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/home-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/home-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/home-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/home-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/home-dark-1920.png) |
| 新建提炼 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/create-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/create-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/create-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/create-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/create-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/create-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/create-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/create-dark-1920.png) |
| 笔记库 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/library-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/library-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/library-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/library-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/library-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/library-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/library-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/library-dark-1920.png) |
| 设置首页 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/settings-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/settings-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/settings-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/settings-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/settings-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/settings-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/settings-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/settings-dark-1920.png) |
| 本地CPU转写 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/cpu-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/cpu-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/cpu-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/cpu-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/cpu-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/cpu-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/cpu-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/cpu-dark-1920.png) |
| 模型服务 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/models-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/models-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/models-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/models-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/models-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/models-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/models-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/models-dark-1920.png) |
| 命令面板 | [浅](screenshots/liquid-glass-v2/software-vulkan/before/palette-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/palette-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/palette-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/palette-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/palette-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/palette-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/palette-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/palette-dark-1920.png) |
| 弹窗与Toast | [浅](screenshots/liquid-glass-v2/software-vulkan/before/dialog-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/dialog-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/dialog-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/dialog-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/dialog-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/dialog-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/dialog-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/dialog-dark-1920.png) |
| GlassLab | [浅](screenshots/liquid-glass-v2/software-vulkan/before/lab-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/before/lab-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/lab-light.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/lab-dark.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/lab-light-860.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/lab-dark-860.png) | [浅](screenshots/liquid-glass-v2/software-vulkan/after/lab-light-1920.png) / [深](screenshots/liquid-glass-v2/software-vulkan/after/lab-dark-1920.png) |

![精修后概览浅色，软件 Vulkan](screenshots/liquid-glass-v2/software-vulkan/after/home-light.png)

![精修后笔记库深色，软件 Vulkan](screenshots/liquid-glass-v2/software-vulkan/after/library-dark.png)

## 材质与光学实测

对比度测试图 [浅色](screenshots/liquid-glass-v2/software-vulkan/after/contrast-light.png) / [深色](screenshots/liquid-glass-v2/software-vulkan/after/contrast-dark.png) 每张为 960×550。列依次为白、黑、高饱和黄、蓝、密集文本及可移动的栅格图像，行依次为 Thin、Regular、Thick、Floating 和嵌套 Clear。每行取 x = 36…923、相对 y = 32…77 的全部 40,848 个背景像素，包含明暗交界。将 sRGB 恢复到线性光，按 (L高 + .05) / (L低 + .05) 计算实色前景与已合成背景的最低对比度。

| 主题与材质 | 正文 | 次文字 | 辅助文字 | 焦点 | 控件边缘 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 浅色 Thin | 9.055 | 5.446 | 5.116 | 4.422 | 3.294 |
| 浅色 Regular | 9.956 | 5.988 | 5.624 | 4.862 | 3.621 |
| 浅色 Thick | 11.467 | 6.897 | 6.478 | 5.599 | 4.171 |
| 浅色 Floating | 9.449 | 5.683 | 5.338 | 4.614 | 3.437 |
| 浅色 Clear | 10.912 | 6.563 | 6.164 | 5.328 | 3.969 |
| 深色 Thin | 5.112 | 4.813 | 4.727 | 3.686 | 3.216 |
| 深色 Regular | 5.347 | 5.035 | 4.945 | 3.856 | 3.364 |
| 深色 Thick | 5.968 | 5.619 | 5.519 | 4.303 | 3.755 |
| 深色 Floating | 5.290 | 4.981 | 4.892 | 3.814 | 3.328 |
| 深色 Clear | 7.282 | 6.856 | 6.734 | 5.250 | 4.581 |

这些采样点的三种文字均达到 4.5∶1，焦点和控件边缘均达到 3∶1。此处是覆盖任意背景时的加深或提亮令牌，未逐字检查抗锯齿边缘、每个彩色图标、装饰分隔线或所有动态内容。另在两种主题下单独平移栅格图像 39 pt，镜片内采样区改变，固定白底对照区没有改变。

五级图为同一 1280×800 实验画面。[A 关闭](screenshots/liquid-glass-v2/software-vulkan/A.png) → [B 透明](screenshots/liquid-glass-v2/software-vulkan/B.png) → [C 模糊](screenshots/liquid-glass-v2/software-vulkan/C.png) → [D 折射](screenshots/liquid-glass-v2/software-vulkan/D.png) → [E 完整](screenshots/liquid-glass-v2/software-vulkan/E.png) → [E 背景右移](screenshots/liquid-glass-v2/software-vulkan/E-moved.png)。

另有同尺寸命令面板开关对照，[浅色开启](screenshots/liquid-glass-v2/software-vulkan/palette-light.png)、[浅色关闭](screenshots/liquid-glass-v2/software-vulkan/palette-light-off.png)、[深色开启](screenshots/liquid-glass-v2/software-vulkan/palette-dark.png)、[深色关闭](screenshots/liquid-glass-v2/software-vulkan/palette-dark-off.png)。软件设备走普通自动策略时，命令面板无镜片槽，与关闭的取样区 RGB 平均绝对误差在两种主题下均为 0。

- B 到 C 的窄线二阶差分总和从 47946 降到 3177，下降约 93.4%。C/D 边带平均绝对误差为 1.24，D/E 为 1.30。D 顶边对应 C 的最佳向内位移为 3 px，匹配误差从 2.086 降为 0.513。这个值只对应测试图顶边的局部采样。
- E 移动背景后，固定镜片内部的平均绝对误差为 14.54，固定图标中心与面板外对照区均为 0。单独关闭色散的边带差异为 .0274。关闭折射后的 D 与 C 一致，切回 A 后与原始 A 一致。误差按 8 位 RGB 通道计算。初次调参时 C/D 仅 .94，低于原有 1.0 门槛，修正了 Thin 的光学参数，保留原断言。

## 文件与职责

下列路径包括本地 HEAD 以来的第一轮基础和本轮精修。

| 路径 | 内容 |
| --- | --- |
| `Cargo.toml`、`Cargo.lock`、`crates/vedionotes-desktop/Cargo.toml` | Rune layer-effects、rune-fx、rune-gpu、macOS Metal 及锁文件 |
| `crates/vedionotes-core/src/data_management.rs` | 玻璃质量和减少透明度的偏好、默认值、兼容往返 |
| `crates/vedionotes-core/Cargo.toml`、`crates/vedionotes-core/src/providers/discovery.rs` | 发现服务测试的 HTTP/1 传输适配，Hyper 仅为开发依赖 |
| `.gitignore`、`scripts/glass-verify.py` | 保留验证脚本，选择设备与场景，校验输出尺寸及帧数，编码证据 |
| `screenshots/liquid-glass-v2/software-vulkan/`、`LIQUID_GLASS_V2_REPORT.md` | 原图、视频、时间序列和本报告 |

桌面文件路径均相对 `crates/vedionotes-desktop/src/`。

| 路径 | 内容 |
| --- | --- |
| `main.rs`、`scenes.rs`、`tick.rs` | 合成器与实验入口、独立时间线、Toast 到期唤醒 |
| `actions/settings.rs`、`state/mod.rs`、`state/nav.rs` | 偏好读写和应用内反馈状态 |
| `glass/capabilities.rs`、`glass/material.rs` | 窗口策略、自动档、反馈与材质数据 |
| `glass/mod.rs`、`glass/renderer.rs` | 环境色、表面、缓存、合成、光照、失败回退及恢复 |
| `glass/lab.rs`、`glass/tests.rs`、`glass/verify.rs` | 实验场景、布局命中与状态测试、对比度、取帧及输入时间线 |
| `theme.rs` | 设计令牌、字号、按钮、开关、滑块与动效 |
| `views/mod.rs`、`views/palette.rs` | 导航、标题、搜索、弹窗、Toast 和命令面板 |
| `views/home.rs`、`views/create.rs`、`views/library.rs` | 概览、新建、虚拟列表、阅读工具栏和专注模式 |
| `views/result.rs`、`views/error.rs` | 滚动安全区 |
| `views/settings/mod.rs`、`views/settings/appearance.rs` | 分类栏、外观选择、实际状态与无障碍选项 |
| `views/settings/ai/llm.rs`、`views/settings/data.rs` | 模型服务表单、保存状态与输入控件 |
| `views/settings/transcription/cpu.rs`、`views/settings/transcription/online.rs` | SenseVoice 首选与实际启用状态、在线转写输入控件 |

## 复验方法与边界

在仓库根目录执行。交互入口 `VEDIONOTES_GLASS_LAB=1 cargo run -p vedionotes-desktop --locked` 使用正常设备策略。软件验证路径仅在启用 tooling 的测试构建中存在，先检查 Vulkan 及 Cpu 设备类型，保留真实适配器信息和软件标识。硬件主机可不指定 ICD，运行 `python3 scripts/glass-verify.py --video` 另存硬件结果。

```sh
export CARGO_BUILD_JOBS=1
cargo check --workspace --locked
cargo test --workspace --locked --no-fail-fast
cargo check -p vedionotes-desktop --no-default-features --locked
cargo build -p vedionotes-desktop --release --no-default-features --locked
git diff --check
export VK_ICD_FILENAMES=/opt/meta-chromium/vk_swiftshader_icd.json
python3 scripts/glass-verify.py --software-vulkan
python3 scripts/glass-verify.py --software-vulkan --studio after
python3 scripts/glass-verify.py --software-vulkan --studio demo
```

设备为 `SwiftShader Device (Subzero)`，后端 Vulkan，分类 Cpu，驱动名 `Vulkan`，驱动信息字段为空。ICD 清单声明 API 1.0.5。本机未指定软件 ICD 的 `glass::renderer::live_lens_probe` 报 `no GPU adapter: No suitable graphics adapter found`，未产出硬件证据。

## 性能记录

[1080p 关闭原始序列](screenshots/liquid-glass-v2/software-vulkan/timing-0.json) · [1080p 完整镜片原始序列](screenshots/liquid-glass-v2/software-vulkan/timing-4.json)

每档先预热 5 帧，之后改变背景 24 帧，在批次末尾读回一次以等候绘制完成。P95 取升序第 23 个样本。运行期间另有构建与离线渲染负载，两批的机器负载不同。

| SwiftShader 1920×1080 | 24 帧含末次读回墙钟 | Rune total_cpu_ms 中位数 | P95 | gpu_ms |
| --- | ---: | ---: | ---: | --- |
| A 关闭 | 169595.64 ms | 2.1695 ms | 13.578 ms | 全部 null |
| E 完整 | 377214.10 ms | 1.1755 ms | 9.727 ms | 全部 null |

Rune 的 CPU 统计只覆盖更新、编码及提交等阶段。软件光栅化和排队等待会影响整批墙钟。以上数值不能用于计算硬件 GPU 开销或推断开启玻璃更快。两组 UI 层分配计数之和各为 0，不涵盖全部镜片资源。实验还在同一设备切换了 860×560 @1、960×640 @1.25、1280×800 @1.5、1440×900 @2、1920×1080 @1，每档检查槽位与末档分辨率。

## 动态演示

[播放或下载 10 秒演示 · 软件 Vulkan · H.264](screenshots/liquid-glass-v2/software-vulkan/workflow.mp4)

使用 Rune HeadlessStepper，在 1280×800 逻辑视口以 0.75 比例输出 960×600。120 帧来自逐帧运行的应用视图及其合成器，模拟输入触发控件，最后切到同管线实验场景。ffmpeg 仅用于编码。播放速率 12 帧/秒是演示时间线设定，不能作为渲染性能。

| 播放时间 | 动作 |
| --- | --- |
| 0–2.4 s | 折叠并展开侧栏，切换概览、新建提炼和笔记库 |
| 2.4–4 s | 滚动阅读内容经过玻璃工具栏，指针横移经过搜索镜片 |
| 4–5.5 s | 打开命令面板，输入“设置”筛选，按 Esc 关闭 |
| 5.5–8 s | 打开设置，切换深色，依次选择均衡、关闭和高质量 |
| 8–10 s | 固定前景，移动棋盘格，实时采样背景并执行模糊、折射和色散 |

录制检查了路由、实际阅读滚动量、搜索输入、关闭状态、主题和三个渲染结果。录制期间 Rune 调试构建提示侧栏底部的绘制缓存候选不一致。随后为紧凑和完整布局分别设置标识并禁用外层过渡，使用 `RUNE_PAINT_KEEP_STRICT=1` 重跑相同的 120 帧输入序列通过。静帧和视频取自这项缓存修正之前的真实绘制，未对图像进行补绘。另修复了异常时嵌套镜片使用透明回退色会丢失基础矩形的问题，正常采样路径不使用该色。

## 验收结果与待验证项

- Linux，rustc 1.101.0。工作区和桌面无默认特性检查通过。`cargo test --workspace --locked --no-fail-fast` 最终核心 41 通过、桌面 79 通过、0 失败、0 过滤。默认忽略核心 1、桌面 7 和文档 1。桌面忽略项为两项硬件探针/验收与五项软件 Vulkan 验收，五项软件验收已单独运行通过。未放宽原有光学、交互和布局断言。
- 第一轮记录的三个服务商发现用例因回环端口权限失败。本轮保留正常 TCP 模拟服务器，仅当绑定返回 PermissionDenied 时，在测试构建中改走 Tokio 双工流与 Hyper HTTP/1。单独复跑的日志确认走了内存通道，分页、分类、错误码及损坏响应断言均执行通过。实际 TCP 监听与外部服务未实测。生产请求仍使用 reqwest。
- 新增覆盖包括高 DPI 材质界限、导航与分段动画中命中、玻璃开关和无障碍优先级、跨质量切换保留滚动、背景变化、实际状态更新、自动档迟滞及恢复。软件 Vulkan 上注入一次采样拒绝，验证回退、模拟冷却结束后的均衡折射、低功耗原生模糊与关闭的反馈和像素。设备替换由缓存单元测试覆盖，没有造成真实驱动丢失或显存耗尽。
- 三尺寸九页两主题共 54 个改后组合均做了溢出检查和实际合成，另有 5 种视口与 4 档 DPI 组合的运行时命中测试。未用人工逐字视觉核对代替像素和布局检查。
- **未实测** 物理 GPU 的 1080p 60 FPS、额外 2–4 ms GPU 预算、长期显存变化、原生窗口静止提交次数和重复缩放资源变化。Windows DX12 原生窗口按钮、macOS Metal、实体 Vulkan 设备、原生 CPU 窗口、系统无障碍通知和混合 DPI 跨屏交互仍需实机验证。未把软件测试结论外推到这些平台。

## 第二轮评审后的五项修正

本次在工作区已有的第二轮实现上增量修改。本地 `main` 指向 `9f5c965`，本地对象库没有任务中标注的 `6d48e40`，无法逐文件核对该提交。版本仍为 0.1.6，未改依赖、标签或发布配置，未提交或推送。上文的自动采样规则和深色阅读区颜色由以下记录更新。

### 界面和交互

1. 概览在最近笔记、近期任务之后显示「继续阅读」。从已加载的概览和笔记库记录中，按非空的 `last_opened_at` 选取最近打开的笔记。仅有启动时的默认选中项不会生成阅读记录。没有阅读历史、读取失败或首次使用时隐藏。摘要复用笔记库已加载的正文，最多两行，不在布局时读盘。打开同一篇会沿用当前会话的相对滚动位置，其他笔记从头打开。宽窗按可用高度增加组间距，增量最多 20 pt，窄窗维持原有列表密度。
2. 深色阅读区独立使用不透明的 `#292A30`，原来与普通卡片共用 `#222226`。侧栏基础色由 `#29292C` 调至 `#202228`，Alpha 保持 239/255。高质量和均衡档仍采样背景，未改镜片的遮罩、折射、模糊和透明度。
3. 画质分段控件根据五段标签和内边距确定轨道宽度，左右各留 3 pt。1440×900 下原轨道宽 920 pt，修正后为 257 pt。各选项的键盘焦点、点击区域和滑块继续共用原有几何规则。
4. 860×560 下设置分类栏从 164 pt 调至 184 pt，为「GPU / CUDA 转写」保留 120 pt 文字空间。模型名称和大小独立布局，优先让状态或操作换行。超长自定义名称保留完整悬停提示。新增测试同时检查选中与未选中分类、两个 SenseVoice 版本、八个内置 Whisper 模型和六个模型服务条目的单行布局及实际裁切标志。

### 自动画质

5. 用 Rune 的 `FrameObservation::Encoded` 读取窗口的 `refresh_hz` 与已完成的 `gpu_stats().gpu_us`，同时接收延迟到达的 `GpuTime`。按序号去重，最新计时只消费一次。仅在自动档实际绘制镜片或原生模糊时打开观测，不主动发帧，不为统计等待 GPU。CPU、手动档、无障碍实色和失败回退均不启用该观测。

每帧预算为刷新周期，刷新率缺失或无效时保守按 30 Hz 计算。正常波动优先看 GPU 实测耗时是否超过预算，缺少有效 GPU 计时时以帧间隔超过 1.25 个周期为慢帧。超过 50 ms 且超过 1.5 个周期的严重卡顿始终记为慢帧。小于 2 ms、达到 1 秒的空闲间隔或非采样帧打断连续计数。保留每窗 30 帧，连续两窗各至少 9 个慢帧降一档、连续五窗各至多 1 个慢帧恢复一档的迟滞规则。手动切换清空自动上限，不写回自动计算出的档位。

### 更新截图

以下链接为离线场景的 Rune 实际合成图。沿用原有演示数据，GPU 转写页从内置目录读取模型清单，使用空的离线模型目录。小窗特写通过应用内滚动定位到控件。

| 页面 | 浅色 | 深色 |
| --- | --- | --- |
| 概览 1440×900 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/home-light.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/home-dark.png) |
| 笔记库 1440×900 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/library-light.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/library-dark.png) |
| 外观设置 1440×900 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/settings-light.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/settings-dark.png) |
| 概览 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/home-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/home-dark-860.png) |
| 外观设置 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/settings-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/settings-dark-860.png) |
| 画质选择器 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/quality-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/quality-dark-860.png) |
| CPU 转写 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/cpu-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/cpu-dark-860.png) |
| GPU / CUDA 转写与本地模型 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/gpu-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/gpu-dark-860.png) |
| 模型服务 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/models-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/models-dark-860.png) |
| 模型列表 860×560 | [浅](screenshots/liquid-glass-v2/software-vulkan/after/model-list-light-860.png) | [深](screenshots/liquid-glass-v2/software-vulkan/after/model-list-dark-860.png) |

### 复验结果和边界

- `cargo check --workspace --locked` 和 `cargo check -p vedionotes-desktop --no-default-features --locked` 通过。`cargo build -p vedionotes-desktop --release --no-default-features --locked` 按项目发布配置构建成功。`git diff --check` 通过。
- `cargo test --workspace --locked` 通过，核心 41 项、桌面 87 项，共 128 项，0 失败。默认忽略核心 1、桌面 7、文档 1。首次新增的阅读位置测试误以为跳转后恢复标志仍为真，实际滚动回调已消费标志。改为检查长文的真实滚动偏移和 42% 相对位置后，全量复跑通过。
- 计时测试注入 51、80、250、500 ms 连续帧，验证满两窗降级、空闲中断、手动清除与五窗逐档恢复。30 Hz、29.97 Hz 和刷新率未知时，交替 32/35 ms 不降级，持续两倍周期会降级。另测 GPU 过预算、低耗时调度抖动、无效计时以及迟到和重复的时间戳。测试使用可控的输入序列，未连接实体 30 Hz 显示器。
- 设置 `VK_ICD_FILENAMES=/opt/meta-chromium/vk_swiftshader_icd.json` 后，`python3 scripts/glass-verify.py --software-vulkan` 与 `python3 scripts/glass-verify.py --software-vulkan --studio after` 均通过，共单独运行 4 项默认忽略的验收。SwiftShader 上实测镜片边缘向内位移 3 px，移动背景后镜片内部平均绝对误差 14.54，图标与外部对照区均为 0。两主题的自动软件回退与关闭档取样区误差均为 0。对比度、采样拒绝后的回退及恢复均通过。
- 逐张将 PNG 解码像素与本轮 RGBA 输出对照，1440×900 和 1920×1080 各 18 张、860×560 共 24 张、对比度图 2 张，合计 62 张全部一致。1440×900 深色笔记库采样点 (54, 500) 的侧栏仍为 `#1D2126`，(1380, 500) 的阅读区为 `#292A30`。860×560 两主题下，分类文字的最右着色像素都在 x=218 附近，未触及分配区右缘 x=238。
- 本轮 1080p 复测的[关闭档](screenshots/liquid-glass-v2/software-vulkan/after/timing-0.json)与[完整镜片档](screenshots/liquid-glass-v2/software-vulkan/after/timing-4.json)各有 24 帧，`gpu_ms` 全部为空。保留上文第二轮的原始计时文件。软件验证与编译并行，批次墙钟不适合推算硬件性能。
- 本机没有可用物理 GPU，未实测硬件 GPU 耗时、原生窗口跨屏刷新率切换、Windows DX12 或 macOS Metal。本轮未重新录制演示视频，未执行版本发布、标签变更、提交或推送。
