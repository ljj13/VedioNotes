# VedioNotes 六阶段界面实施报告

在工作区现有 v0.1.4 改动上按 1 至 6 顺序实施。改动限于桌面主题、视图、图标、演示场景和 UI 测试。未修改核心服务、状态事件处理、数据与配置格式、快捷键处理、发布流程或依赖版本。根目录 Cargo.toml 和 Cargo.lock 与开工前的校验值相同。未提交、未推送。

## 分阶段结果与文件清单

下列路径相对 `crates/vedionotes-desktop/src/`，每阶段自查后运行 `cargo check --workspace`，均在零错误、零警告后继续。首次编译遇到临时目录空间不足，缓存移至项目的 target 目录后重跑成功。

| 阶段 | 实施和自查要点 | 改动文件 |
| --- | --- | --- |
| 1 可读性 | 区分主按钮文字、实色悬停、浅底强调文字与语义色。调整分组和辅助字号、导航图标与 2 点键盘焦点环。概览、任务记录共用状态标签和配色。对比度测试覆盖两种底色体系，普通文字目标 4.5，焦点目标 3。 | `theme.rs`、`icons.rs`、`views/mod.rs`、`views/home.rs`、`views/tasks.rs` |
| 2 阅读 | 共用 24/32 可选标题、740 点正文上限、14/23 正文、段距与表格样式。显示时只去掉开头同名 H1，保留原文、不同标题、缩进代码及后续标题。结果页先放可换行工具栏，保存路径只列一次，附件合并，两个生成操作共用忙碌提示。问答改用短问题行、平铺回答、紧凑参考，保持显式联网和原链接校验。缩略图占位为 220×124。 | `theme.rs`、`views/mod.rs`、`views/result.rs`、`views/library.rs`、`views/qa.rs`、`scenes.rs` |
| 3 概览与检索 | 按窗口、侧栏和拖柄计算工作区。概览用首页快照，宽度不足 840 点时笔记在前。阅读区可从快照找到筛选外的最近笔记，点击后走原加载事件。笔记库窄窗列表 248 点，行高和步长 68 点。搜索图标内置，区分收藏和标签，语义模式不回落普通列表。区分空库、筛选、加载、读取失败，支持重读，阻止占位内容进入复制、索引和导出，保留磁盘另存。Whisper 无可靠就绪信号时显示模式名。 | `theme.rs`、`views/mod.rs`、`views/home.rs`、`views/library.rs`、`scenes.rs` |
| 4 任务路径 | 新建页显示文件优先级、缺配置原因、开始操作及所选风格说明。保留按钮和 Enter 共用的校验入口。进度去掉重复百分比，突出当前阶段，不猜测字幕流程执行了哪些步骤。错误页可滚动，标明日志入口。任务表在 800 点以下合并模型与计算方式，保留操作列和 54 点步长，支持清除筛选并刷新。 | `theme.rs`、`views/mod.rs`、`views/create.rs`、`views/progress.rs`、`views/error.rs`、`views/tasks.rs`、`scenes.rs` |
| 5 设置 | 模型服务净宽不足 700 点时列表移到详情上方。配置档和协议组使用容器换行，保留服务商 44 点、模型 34 点步长。按连接、获取与测试、选模型、保存启用排列，不兼容提示靠近当前模型。扩展能力、提示词增加字段名，编辑器放在当前项下方。简化 CPU 比较，区分 GPU 运行时与计算策略，在线档分信息行和操作行。缓存量与清理按钮配对，日志限高滚动，资源区减弱外框。外观与关于调整信息层级，确认按钮使用具体动词。保留凭据清理、解除引用和托管删除边界。 | `theme.rs`、`views/mod.rs`、`views/settings/mod.rs`、`views/settings/appearance.rs`、`views/settings/about.rs`、`views/settings/data.rs`、`views/settings/resource_widgets.rs`、`views/settings/ai/mod.rs`、`views/settings/ai/llm.rs`、`views/settings/ai/capabilities.rs`、`views/settings/ai/prompts.rs`、`views/settings/transcription/cpu.rs`、`views/settings/transcription/gpu.rs`、`views/settings/transcription/online.rs` |
| 6 动效与回归 | 自绘控件即时按下、80 ms EaseOut 释放，仅主按钮保留 0.98 缩放。减少动画时即时反馈，保留侧栏拖动、页面和开关曲线。补充按键、命中、窄窗边界及所有场景的横向溢出检查。按检查结果修正来源、设置标题、日志长行及 Markdown 表格与代码。 | `theme.rs`、`views/mod.rs`、`views/home.rs`、`views/library.rs`、`views/qa.rs`、`views/result.rs`、`views/create.rs`、`views/settings/mod.rs`、`views/settings/appearance.rs`、`views/settings/about.rs`、`views/settings/data.rs`、`views/settings/resource_widgets.rs`、`views/settings/ai/llm.rs`、`views/settings/transcription/cpu.rs`、`views/settings/transcription/online.rs`、`scenes.rs`、新建 `views/tests.rs` |

另新增根目录 `IMPLEMENTATION_REPORT.md`。

## 验证记录

- 六阶段分别检查通过。所有回归修正完成后再次运行 `cargo check --workspace`，退出码 0，未出现 warning 或 error。最终原文结论如下。

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.97s
```

- `cargo test --locked -p vedionotes-desktop` 通过 38 项，失败 0 项。包含原有千条任务虚拟化、中文输入、侧栏定位、动画时长、配置档、提示词与资源引用测试，也包含新增的标题去重、颜色对比、Tab 焦点、按压曲线、筛选外阅读、真实按钮点击和窗口边界检查。
- `cargo check --locked -p vedionotes-desktop --no-default-features` 通过。`git diff --check` 对桌面源码检查通过。
- 用开工时保存的原始工作区副本构建 34 场景基线，最终构建 48 场景。曾发现共享构建目录返回旧的比较二进制，已重建并核对场景注册数。使用 `--list-scenes`、`--snap`、`--tree` 比较 7 个同名场景，最终 61 次场景渲染的元素树均无警告。覆盖 860×560、960×640、1280×800、折叠侧栏 1440×900，抽查 1、1.25、2 倍缩放。另测紧凑、减少动画和系统跟随，深浅系统下画布分别为 #0B0E13 与 #F3F6FA。
- 960×640 默认侧栏下，概览第一条笔记上缘从 420 点移至 208 点，第四条下缘为 436 点。联网问答首轮上缘从 362 点移至 260 点。深色结果标题在元素树中出现一次，浅色长标题场景同时呈现音频和配图入口。
- 另用 Rune Runtime 在 860×560、320 点侧栏下遍历场景，未检出横向溢出。测试验证重试、打开数据与存储、开始提炼、后台继续等可点击。模型服务保存键横向位于视口内，纵向需要滚动。未通过真实服务提交或写入用户凭据。

## 降级、未实施项与遗留风险

- 按仅改 UI 的边界，未向 `state/library.rs`、`tick.rs` 增加状态。标签保留当前项，更多标签在两行高度内滚动查看，没有独立展开开关。语义检索使用当前输入、忙碌位、命中列表与原错误提示条。能分别显示输入提示、忙碌、暂无匹配及错误提示，但已有输入尚未提交与完成零命中无法精确区分，失败未持久展示。提交时清理旧命中，未引入并发请求关联。搜索结果所属问题仍需由事件层进一步追踪。
- 依照方案可选范围，未加入问答参考折叠、超窄窗列表与正文单栏切换、按生成任务类型分别追踪、自动滚动锚点和自动聚焦。极窄阅读区仍是双栏。宽表格和代码通过现有 `scroll_wide` 横向滚动。行内代码保留等宽和低饱和背景，移除额外内边距以避免表格单元格溢出。
- 保留菜单和弹窗直接显隐，不依赖未经核实的阴影、模糊、折射或全局动画接口。系统主题解析与 Kit 原有主题保持同步。对比度测试面向自绘配色，不覆盖所有 Kit 内部像素、字体回退和抗锯齿。
- 验证基于无头合成数据。未在真实桌面验收 GPU 合成、跨平台字体与原生输入法、连续拖窗、焦点保持、滚轮体验、快捷键组合及原生文件对话框。未实际联网、调用付费服务或执行删除。当前工具链未安装 rustfmt，未运行自动格式化。
