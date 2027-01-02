# VedioNotes Liquid Glass 第三轮验收

1440×900 主图中，**九个浅色场景的卡片平均亮度均高于各自的背景样区**，差值为 **+0.0428 至 +0.2133**。概览、新建提炼、笔记库和命令面板由负转正。深色九页中八页逐像素相同，新建提炼有 107 个像素发生变化，最大通道差为 1/255。实测平台为 Linux 上的 SwiftShader 软件 Vulkan，物理 GPU 及 Windows 原生窗口仍待实机验证。

## 基线与改动范围

本机 `main` 的 HEAD 为 `9f5c965`，本地对象库没有任务书标注的 `0fa6b3d`。工作区原有 V2 实现及 0.1.7 版本变更，直接对 HEAD 取差异会包含前几轮工作。本轮对照开工时的桌面源码和脚本快照核查。重新渲染的 18 张改前主图均与 [V2 最终截图](screenshots/liquid-glass-v2/software-vulkan/after/) 解码后的 RGBA 完全相同。三份 Cargo 清单和 `Cargo.lock` 与开工时的校验和一致。保留 0.1.7 和 Rune 锁定修订，未提交、推送、操作标签或发布。

- [镜片参数](crates/vedionotes-desktop/src/glass/material.rs) 将浅色 `frost` 从 0.43 调到 0.075。镜片完全显现时，Rune 的亮度压缩系数 `smoothstep(0, 0.6, frost)` 由 0.805 降至 0.043。反算 `frost_sigma` 保持有效模糊半径，保留折射、色散策略和 64 设备像素上限。
- `light_tint` 按 Rune 的白点传递补偿亮度。设上述系数为 k，W 为 sRGB 白点 `1 − 0.21k` 解码后的线性值，v 为遮罩系数。在线性染色参数中加上 `(1/0.96 − 1 + (1−v)(1−W)) / v`，补偿雾化和最后的 0.96 倍衰减。沿用 Rune 着色器与实时背景采样，应用运行时无需读回帧。
- [环境与分层](crates/vedionotes-desktop/src/glass/mod.rs) 和 [主题](crates/vedionotes-desktop/src/theme.rs) 使用冷白底 `#FAFBFF`，三片渐变取 `#D8ECFF`、`#EAE3FF`、`#DDF8F5`。浅色高质量和均衡档的分组卡片接入真实镜片。卡片与标题栏用白色染色，遮罩分别为 0.48 和 0.56。侧栏独立使用 `#E5F3FF`，遮罩为 0.54。阅读区保留纯白。主卡片高光系数从 0.15 提至 0.235，浅色镜片阴影减至原强度的 58%，直边栏继续衰减边光。
- [侧栏](crates/vedionotes-desktop/src/views/mod.rs) 沿用原有半径。[新建页](crates/vedionotes-desktop/src/views/create.rs) 去掉浅色高质量与均衡档空闲投放区的重复蓝色覆盖，保留拖入反馈。正文保持 `#1D1D1F`，强调色为 `#007AFF`。[模型服务选中项](crates/vedionotes-desktop/src/views/settings/ai/llm.rs) 使用更深的链接色。白字在强调色上为 4.02∶1，主按钮和[实验室](crates/vedionotes-desktop/src/glass/lab.rs)选中按钮改用 `#006FE8`，达到 4.73∶1。深色镜片参数、布局、事件、降级与无障碍优先级沿用原逻辑。
- [材质测试](crates/vedionotes-desktop/src/glass/tests.rs) 覆盖有效模糊半径、侧栏色相、亮暗模式折射深度和色散。[渲染验收](crates/vedionotes-desktop/src/glass/verify.rs) 将侧栏加入对比度矩阵，增加白点检查。[验收脚本](scripts/glass-verify.py) 导出 V3 图像，并按固定矩形复算亮度及深色差异。

## 页面亮度与原图

使用 Rune HeadlessStepper、内置离线场景、高质量镜片、缩放 1 倍、减少动画，主图为 1440×900。逐像素将 sRGB 解码至线性光，取 `Y = 0.2126R + 0.7152G + 0.0722B`。ΔY 为卡片内部与邻近背景两块无字区域的平均 Y 之差，按未舍入值计算。实验室用横向相距 256 px 的同相位图案。正文列用卡片样区中最暗像素与正文色计算最低对比度。深色列给出前后原图与全帧 RGBA 中的变动像素数。

| 页面 | 浅色原图 | 改前 ΔY | 改后卡片 Y | 改后背景 Y | 改后 ΔY | 正文最低 | 深色原图 · 变动像素 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 概览 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/home-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/home-light.png) | −0.1109 | 0.9460 | 0.8997 | **+0.0463** | 15.91∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/home-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/home-dark.png) · 0 |
| 新建提炼 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/create-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/create-light.png) | −0.0800 | 0.9416 | 0.8551 | **+0.0865** | 15.82∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/create-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/create-dark.png) · 107 |
| 笔记库 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/library-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/library-light.png) | −0.0559 | 0.9550 | 0.8887 | **+0.0664** | 15.92∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/library-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/library-dark.png) · 0 |
| 外观设置 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/settings-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/settings-light.png) | +0.1140 | 0.9481 | 0.9052 | **+0.0428** | 15.88∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/settings-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/settings-dark.png) · 0 |
| CPU 转写 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/cpu-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/cpu-light.png) | +0.1123 | 0.9491 | 0.9044 | **+0.0447** | 15.95∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/cpu-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/cpu-dark.png) · 0 |
| 模型服务 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/models-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/models-light.png) | +0.1027 | 0.9470 | 0.8976 | **+0.0494** | 15.95∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/models-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/models-dark.png) · 0 |
| 命令面板 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/palette-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/palette-light.png) | −0.0257 | 0.9711 | 0.8882 | **+0.0829** | 16.35∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/palette-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/palette-dark.png) · 0 |
| 确认框 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/dialog-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/dialog-light.png) | +0.1519 | 0.9045 | 0.7359 | **+0.1686** | 15.15∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/dialog-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/dialog-dark.png) · 0 |
| 光学实验室 | [改前](screenshots/liquid-glass-v3/software-vulkan/before/lab-light.png) / [改后](screenshots/liquid-glass-v3/software-vulkan/after/lab-light.png) | +0.1165 | 0.6446 | 0.4313 | **+0.2133** | 9.76∶1 | [前](screenshots/liquid-glass-v3/software-vulkan/before/lab-dark.png) / [后](screenshots/liquid-glass-v3/software-vulkan/after/lab-dark.png) · 0 |

[测量原始数据](screenshots/liquid-glass-v3/software-vulkan/measurements.json) 包含所有取样矩形、平均 RGB、亮度、对比度和深色最大通道差。三张设置相关页面的分组卡片原为不透明纯白，接入镜片后可见底色，ΔY 有所缩小，仍为正。新建提炼的深色差异集中在投放区左缘，范围为 `[264, 290) × [224, 371)`，占整帧约 0.0083%。结果只覆盖表中固定样区和离线场景。

| 概览改前 | 概览改后 |
| --- | --- |
| ![概览浅色改前](screenshots/liquid-glass-v3/software-vulkan/before/home-light.png) | ![概览浅色改后](screenshots/liquid-glass-v3/software-vulkan/after/home-light.png) |

### 三尺寸截图复核

[全部截图与数据](screenshots/liquid-glass-v3/software-vulkan/) 共 90 张 PNG 和 3 个 JSON。18 张改前主图、62 张改后图和 10 张光学验收图均已逐张解码，与相应的原始 RGBA 帧逐字节核对一致。重启后重渲染的 18 张改后主图与中断前的主图也逐像素一致，`measurements.json` 内容相同。

改后图含 54 张九场景、双主题、三尺寸的页面截图，另有 6 张窄窗控件特写和 2 张对比图。页面与特写均通过高质量镜片生效、像素尺寸和布局溢出检查。下表的深色比较覆盖开工时渲染的 30 张对应帧，25 张完全相同，其余 5 张的最大通道差均为 1/255。

| 尺寸 | 改后页面与特写 | 深色逐像素相同 | 有差异的深色图与变动像素数 |
| --- | ---: | ---: | --- |
| 860×560 | 24 | 9 / 12 | [概览](screenshots/liquid-glass-v3/software-vulkan/after/home-dark-860.png) 66、[新建提炼](screenshots/liquid-glass-v3/software-vulkan/after/create-dark-860.png) 128、[命令面板](screenshots/liquid-glass-v3/software-vulkan/after/palette-dark-860.png) 72 |
| 1440×900 | 18 | 8 / 9 | [新建提炼](screenshots/liquid-glass-v3/software-vulkan/after/create-dark.png) 107 |
| 1920×1080 | 18 | 8 / 9 | [新建提炼](screenshots/liquid-glass-v3/software-vulkan/after/create-dark-1920.png) 88 |

窄窗额外取景覆盖[画质选择器](screenshots/liquid-glass-v3/software-vulkan/after/quality-light-860.png)、[GPU 转写](screenshots/liquid-glass-v3/software-vulkan/after/gpu-light-860.png)和[模型列表](screenshots/liquid-glass-v3/software-vulkan/after/model-list-light-860.png)。亮度矩形按主图坐标设定，未套用到其他尺寸。

## 正文对比度与光学验证

[浅色对比图](screenshots/liquid-glass-v3/software-vulkan/after/contrast-light.png) 和 [深色对比图](screenshots/liquid-glass-v3/software-vulkan/after/contrast-dark.png) 使用白、黑、黄、蓝、密集文字和重复图案六种背景。每种材质取内部 888×46 个已合成像素，与当前主题的实际前景色逐一计算 `(Y亮 + 0.05) / (Y暗 + 0.05)`。表中为各列跨六种材质、六类背景的最小值，三个文字色的门槛为 4.5∶1，焦点和边框为 3∶1。

| 主题 | 正文 | 次要文字 | 弱化文字 | 焦点 | 边框 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 浅色 | 8.920∶1 | 5.366∶1 | 5.040∶1 | 4.356∶1 | 3.245∶1 |
| 深色 | 5.112∶1 | 4.813∶1 | 4.727∶1 | 3.686∶1 | 3.216∶1 |

白底中央取样 `(76, 55 + 110i)`，i 从 0 到 5。浅色 Thin、Regular、Thick、Floating 和嵌套 Clear 均为 `#FFFFFF`，Sidebar 为 `#F2F9FF`。页面正文取样最低 9.76∶1，包含纯黑底等条件的材质测试最低 8.920∶1。两组数据均依据合成背景和指定前景色计算，不评价字形的抗锯齿边缘。

[关闭 A](screenshots/liquid-glass-v3/software-vulkan/A.png) · [透明 B](screenshots/liquid-glass-v3/software-vulkan/B.png) · [模糊 C](screenshots/liquid-glass-v3/software-vulkan/C.png) · [折射 D](screenshots/liquid-glass-v3/software-vulkan/D.png) · [完整 E](screenshots/liquid-glass-v3/software-vulkan/E.png) · [移动背景](screenshots/liquid-glass-v3/software-vulkan/E-moved.png)

- 实验图的细线二阶差分总量从 B 的 47,946 降到 C 的 3,364。比较 C 与 D 的上倒角，最佳匹配向内移动 3 px，平均绝对误差从 2.477 降至 0.464。开关色散的边缘误差为 0.0163。
- 背景移动 39 px 后，镜片内部取样的平均绝对误差为 15.94，前景图标和镜片外对照区各自的误差均为 0。关闭折射后与 C 的边缘误差为 0，切回 A 与原图的边缘误差也为 0。
- [浅色镜片](screenshots/liquid-glass-v3/software-vulkan/palette-light.png) / [关闭](screenshots/liquid-glass-v3/software-vulkan/palette-light-off.png) 和 [深色镜片](screenshots/liquid-glass-v3/software-vulkan/palette-dark.png) / [关闭](screenshots/liquid-glass-v3/software-vulkan/palette-dark-off.png) 使用同一命令面板。测试入口在 CPU 设备上显式启用 Rune 镜片，生产自动策略在该设备上仍会降级。自动与关闭在两主题下的面板样区误差均为 0。另以注入采样失败、模拟冷却结束的方式，验证基础回退、均衡恢复、低功耗原生模糊及关闭档的绘制反馈和像素。

## 构建与测试

在 Linux 上使用 rustc 1.101.0、Cargo 1.101.0 和 `CARGO_BUILD_JOBS=1`。桌面正式构建沿用 [Linux 构建脚本](scripts/build-linux.sh) 的无默认特性配置。软件渲染命令单独设置 `VK_ICD_FILENAMES=/opt/meta-chromium/vk_swiftshader_icd.json`，硬件探针不指定软件驱动。`--studio compare` 只需 Pillow 和已有的主图。

| 命令 | 实测结果 |
| --- | --- |
| `cargo check --workspace --locked` | 通过 |
| `cargo check -p vedionotes-desktop --no-default-features --locked` | 通过 |
| `cargo check --workspace --locked --no-default-features` | 通过 |
| `cargo test --workspace --locked` | 核心 41、桌面 88，共 129 通过，0 失败、0 过滤。默认忽略核心 1、桌面 7 和文档 1 |
| `cargo build -p vedionotes-desktop --release --no-default-features --locked` | 通过，耗时 20 分 17 秒，本地生成 `target/release/VedioNotes` |
| `git diff --check`、`git diff --cached --check` | 通过。另核对未跟踪的第三轮源码、脚本及报告，无新增空白错误 |
| `python3 scripts/glass-verify.py --software-vulkan` | 通过。检查镜片管线、五级图、背景移动、两主题的自动降级、五次尺寸与缩放组合及 1080p 计时 |
| `python3 scripts/glass-verify.py --software-vulkan --studio after` | 对比度、失败回退与恢复、三尺寸截图三项均通过。连同上行共单独跑通 4 个默认忽略的桌面用例 |
| `python3 scripts/glass-verify.py --software-vulkan --studio compare` | 九组浅色前后亮度与正文对比度通过，深色最大通道差在脚本允许的一个量化级以内 |
| `python3 scripts/glass-verify.py` | **既有环境限制**。硬件探针 `glass::renderer::live_lens_probe` 报 `no GPU adapter: No suitable graphics adapter found`。脚本在探针处停止，未执行硬件镜片验收 |

第一轮遇到的三个服务商发现测试失败本次均未复现。单独执行 `cargo test --workspace --locked providers::discovery::tests -- --nocapture`，3 项通过。日志确认当前环境仍拒绝回环端口监听，测试使用 V2 已有的 Tokio 双工流执行 HTTP/1，未验证真实 TCP 监听和外部服务。

1080p 下每档预热 5 帧后采集 24 帧。[关闭档计时](screenshots/liquid-glass-v3/software-vulkan/timing-0.json) 和 [完整镜片计时](screenshots/liquid-glass-v3/software-vulkan/timing-4.json) 均来自本次完整重跑。含批末读回的墙钟时间分别为 214,226.44 ms 和 379,590.91 ms。SwiftShader 在 CPU 上执行，期间还有构建或其他渲染负载。两组 `gpu_ms` 均为空，不据此推算硬件帧率或额外 GPU 开销。

### 未实测

物理 GPU 上的帧率、GPU 额外耗时、显存趋势，以及 Windows DX12、macOS Metal、原生窗口跨屏缩放和系统无障碍通知均未实测。自动降级与无障碍优先级有测试覆盖。未重录演示视频，未运行需要联网的抖音下载用例。
