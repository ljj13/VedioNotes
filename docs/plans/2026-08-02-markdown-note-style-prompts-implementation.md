# VedioNotes 完整 Markdown 笔记与提示词管理实施计划

> 本计划在当前工作区内联执行，不创建 worktree，不自动 commit/push。每项先写失败测试，再做最小实现，再运行针对性测试。

**目标：** 删除新建页重复配置入口，建立 Rust 权威的提示词配置与迁移系统，使任务使用不可变提示词快照，并生成安全、可追踪的完整 Markdown 笔记。

**架构：** `preferences.json schema v2` 保存提示词配置；Rust 锁、revision 和细粒度命令负责并发与原子写入；React 应用级 Store 同步状态；任务数据库保存不可变提示词及模型参数快照；总结服务返回 `NoteResultEnvelope v1`，历史记录保存规范化结果与审计字段。

**技术栈：** Tauri 2、Rust、rusqlite、serde、React 19、TypeScript、Zustand、HeroUI、Vitest、Testing Library、WebView2 CDP。

---

## Task 1：建立权威默认提示词夹具与共享类型

**文件：**

- 新增：`tests/fixtures/note-style-prompts-v1.json`
- 新增：`src-tauri/src/note_styles.rs`
- 修改：`src-tauri/src/lib.rs`
- 修改：`src/lib/types.ts`
- 修改：`src/lib/noteStyles.ts`
- 测试：`src-tauri/tests/note_styles_test.rs`
- 测试：`src/lib/noteStyles.test.ts`

**步骤：**

1. 写测试断言九个 ID、order、名称、描述、完整 prompt、规范化 SHA-256 与公共约束版本。
2. 运行 Rust/前端针对性测试，确认因实现缺失失败。
3. 实现 `NoteStylePrompt`、`NoteStylesState`、`NoteStyleSnapshot`、默认注册表和旧 ID 映射。
4. 统一换行为 `\n` 后重新运行测试；不得 trim 内部内容。

## Task 2：升级偏好 schema、迁移与损坏恢复

**文件：**

- 修改：`src-tauri/src/preferences.rs`
- 修改：`src-tauri/src/domain.rs`
- 修改：`src/lib/types.ts`
- 测试：`src-tauri/tests/preferences_test.rs`
- 新增：`src-tauri/tests/note_style_preferences_test.rs`

**步骤：**

1. 增加失败测试：新安装、v1→v2、旧 ID、部分内置项、自定义项、用户修改不覆盖、无效选择回退、最后启用项约束。
2. 增加损坏场景：截断 JSON、错误类型、重复 ID/order、未来 schema、临时文件与备份恢复。
3. 实现 schema v2、字段级恢复、备份和原子替换；其他可读偏好不得因提示词损坏丢失。
4. 按 Unicode `chars().count()` 校验，运行完整偏好测试。

## Task 3：Rust 并发状态、revision、命令与事件

**文件：**

- 修改：`src-tauri/src/commands.rs`
- 修改：`src-tauri/src/lib.rs`
- 修改：`src-tauri/src/preferences.rs`
- 修改：`src-tauri/src/domain.rs`
- 测试：`src-tauri/tests/note_style_commands_test.rs`

**步骤：**

1. 写命令级失败测试：CRUD、字段校验、内置删除拒绝、自定义恢复拒绝、最后启用项、回退、过期 revision、并发写。
2. 实现统一 `AppError` 结构化载荷、提示词错误码和锁内 read-modify-validate-write。
3. 所有成功命令返回完整 `NoteStylesState`；事件只广播 revision，不包含正文。
4. 验证冲突不会覆盖较新配置，保存失败不更新内存 revision。

## Task 4：前端桥接与应用级 NoteStyles Store

**文件：**

- 修改：`src/lib/bridge.ts`
- 新增：`src/platform/settings/noteStyles.ts`
- 新增：`src/stores/noteStylesStore.ts`
- 修改：`src/App.tsx`
- 测试：`src/stores/noteStylesStore.test.ts`
- 测试：`src/platform/settings/noteStyles.test.ts`

**步骤：**

1. 写失败测试覆盖 loading/ready/error、缓存先显示、后台刷新、结构化错误、事件刷新、脏草稿不覆盖。
2. 添加细粒度 invoke 封装和应用启动一次加载。
3. 成功响应整体替换 Store 状态；禁止前端自行推断 revision 和选择回退。
4. 卸载/重挂页面不得清空缓存或重复闪白。

## Task 5：提示词管理页与离开守卫

**文件：**

- 新增：`src/features/settings/components/PromptManagerPanel.tsx`
- 新增：`src/features/settings/components/PromptEditor.tsx`
- 新增：`src/features/settings/hooks/useUnsavedChangesGuard.ts`
- 修改：`src/features/settings/tabs/AiAccessTab.tsx`
- 修改：`src/styles/cipher-settings.css`
- 测试：`src/features/settings/components/PromptManagerPanel.test.tsx`
- 测试：`src/features/settings/hooks/useUnsavedChangesGuard.test.tsx`
- 修改：`tests/setup.ts`

**步骤：**

1. 写测试确认“作图”消失、“提示词”出现，旧 image 状态迁移且图片后端 API 仍存在。
2. 写管理选择/任务选择分离、停用项编辑、dirty 规范化、恢复默认草稿、CRUD、Ctrl+S、失败保留草稿、revision 冲突测试。
3. 实现桌面双栏、窄屏单栏、确认弹窗、字段错误、字符计数和无障碍标签。
4. 统一离开守卫覆盖项目切换、设置标签、主导航、返回、重载和窗口关闭。

## Task 6：精简新建页并动态渲染风格

**文件：**

- 修改：`src/components/CreateWorkspace.tsx`
- 修改：`src/components/InputPanel.tsx`
- 修改：`src/App.tsx`
- 修改：`src/styles/workbench.css`（以真实定位结果为准）
- 测试：`src/components/InputPanel.test.tsx`
- 测试：`src/App.test.tsx`

**步骤：**

1. 先写失败测试：无顶部 ProfileSelectors、无高级选项、视频来源自然上移。
2. 写动态风格、只显示 enabled、稳定排序、自定义项、无效选择、加载错误、重新加载和开始按钮门禁测试。
3. 删除真实 JSX 入口及仅为入口存在的代码/CSS；保留错误恢复所需的设置入口。
4. 任务继续从全局 profile 读取转写/总结配置，仅风格选择提交 ID。

## Task 7：任务不可变快照与数据库事务

**文件：**

- 修改：`src-tauri/src/domain.rs`
- 修改：`src-tauri/src/task_store.rs`
- 修改：`src-tauri/src/commands.rs`
- 修改：`src-tauri/src/profile_store.rs`（仅在实际参数来源需要时）
- 测试：`src-tauri/tests/task_store_test.rs`
- 新增：`src-tauri/tests/task_prompt_snapshot_test.rs`

**步骤：**

1. 写测试断言任务记录包含风格快照、SHA-256、系统/结果协议版本、服务商、模型和生成参数。
2. 写事务失败不留半任务、失效 ID 返回稳定错误码的测试。
3. 在入队前由 Rust 读取最新风格并创建快照；快照和任务同事务持久化。
4. 普通重试复用原快照；“当前设置重新生成”创建新任务和新快照。

## Task 8：完整 Markdown 结果信封与提示词分层

**文件：**

- 修改：`src-tauri/src/services/distillation.rs`
- 修改：`src-tauri/src/providers/summary.rs`
- 修改：`src-tauri/src/services/results.rs`
- 修改：`src-tauri/src/domain.rs`
- 测试：`src-tauri/tests/distillation_prompt_test.rs`
- 新增：`src-tauri/tests/note_result_envelope_test.rs`

**步骤：**

1. 写提示词角色/分隔、公共约束永远存在、转写注入不执行和风格正文真实进入请求的测试。
2. 写信封验证测试：schema、标题、Markdown、长度、证据数、有限时间戳、segment 对应和视频范围。
3. 实现完整 Markdown 信封与一次受控格式修复；修复不得改变事实和证据。
4. 保留时间戳/截图管线，Markdown 文件仅从规范化信封生成。

## Task 9：历史迁移、唯一结果来源与安全渲染

**文件：**

- 修改：`src-tauri/src/history_store.rs`
- 修改：`src-tauri/src/commands.rs`
- 修改：`src/lib/types.ts`
- 修改：现有 Markdown 渲染组件（定位后记录准确文件）
- 测试：`src-tauri/tests/history_store_test.rs`
- 新增：`src-tauri/tests/history_prompt_snapshot_test.rs`
- 修改：对应前端 Markdown 安全测试

**步骤：**

1. 写增量列迁移、旧记录读取、快照不随配置变化、结果事务原子性的失败测试。
2. 实现可空审计列和 `note_style_snapshot_json`，保留旧 `note_style`。
3. 标题、Markdown、证据及完成状态从一个规范化信封事务写入。
4. 验证 DOMPurify/marked 管线禁止脚本、事件属性、危险 URL 和 iframe。

## Task 10：隐私、安全与隔离故障测试

**文件：**

- 修改：`tests/static/settings-privacy-boundary.test.mjs`
- 新增：`tests/static/note-style-privacy.test.mjs`
- 新增：`src-tauri/tests/note_style_privacy_test.rs`
- 新增：`src-tauri/tests/fixtures/` 下隔离场景数据

**步骤：**

1. 使用密钥、提示词、转写三类哨兵执行失败流程。
2. 扫描日志、控制台捕获、诊断包、临时文件、URL、事件载荷和快照。
3. 验证默认诊断不泄漏；用户明确执行的完整备份保持既有语义。
4. 所有场景使用独立临时配置、数据库、日志和导出目录。

## Task 11：Mock AI、完整回归与真实页面验收

**文件：**

- 新增：`src-tauri/tests/note_generation_mock_server_test.rs`
- 新增：`tests/static/note-style-contract.test.mjs`
- 新增：`scripts/note-style-visual-probe.mjs`
- 输出：`outputs/note-style-prompts-evidence/`

**步骤：**

1. Mock 正常、夹杂文本、截断、字段缺失、超长、坏证据、修复成功/失败、超时、401/429/500、流中断。
2. 运行全部前端、Rust、契约和安全测试。
3. 启动真实 Tauri，验证新安装、迁移、CRUD、重启、任务快照、重试和 Markdown 历史。
4. 使用 WebView2 CDP 在 1536/1366/1024/窄窗口、DPR 1/1.5、支持的主题下截图并记录几何数据；容差 2px，无横向溢出。

## Task 12：发布构建与交付证据

**文件：**

- 更新：`.planning/note-style-prompts/progress.md`
- 输出：`outputs/note-style-prompts-evidence/final-report.md`

**步骤：**

1. 运行 `npm test`、`npm run build`、全部静态门禁、`cargo check --offline` 和 Rust 测试。
2. 使用项目现有 Cargo PATH 执行 `npm run tauri -- build --no-bundle`。
3. 记录 EXE 路径、时间、大小、SHA-256。
4. 列出所有修改文件、测试结果、数据库查询、截图目录、未执行项和剩余风险；任何未通过项目都不得报告完成。
