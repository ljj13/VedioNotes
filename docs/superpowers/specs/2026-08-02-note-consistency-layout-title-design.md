# VedioNotes 笔记一致性、笔记库布局与标题管理设计

## 状态

本设计以用户在 2026-08-02 提供并要求直接实施的完整规格为批准基线。遵照“不要自动提交或推送”，设计文档写入工作区但不创建 Git 提交。

## 根因

后端已经区分笔记与任务：笔记存放于 `history_entries`，任务存放于 `task_records`，且任务的 `note_id` 使用 `ON DELETE SET NULL`。Rust `get_home_snapshot()` 的最近笔记已经来自 `HistoryStore.search_library()`，但 `App.tsx` 没有使用它，而是把 `listHistory()` 的 `historyOverview` 传给首页。笔记库删除后仅刷新 `LibraryWorkspace` 局部快照，根组件中的首页数组不失效，因而出现幽灵笔记。

## 方案选择

采用后端快照 + 应用级刷新 + Tauri 事件：

1. 首页只读取 `get_home_snapshot()`，其最近笔记和计数均由 `history_entries` 产生。
2. 笔记创建、删除、重命名及元数据更新后发出 `notes://changed`，事件只携带 revision、changeType、noteId。
3. App 根组件订阅事件并刷新首页快照；笔记库也订阅同一事件刷新当前查询。单窗口操作在命令成功后立即更新界面，多窗口依赖同一事件收敛。
4. 不引入新状态库，不添加定时器，不依赖组件重挂载。

相比“首页每次切入重查”，该方案能即时覆盖当前页面和多窗口；相比“前端从笔记库数组派生”，它不会把搜索筛选状态误当作全量首页数据。

## 数据模型与迁移

继续以 `history_entries` 作为 NoteRepository，不创建重复 notes 表。现有 `title` 继续作为唯一权威标题字段，新增：

- `updated_at TEXT`：旧记录初始化为 `created_at`；创建时与 `created_at` 相同；重命名后更新。
- `revision INTEGER NOT NULL DEFAULT 0`：细粒度更新时递增，用于拒绝旧窗口覆盖。

旧空标题在 `HistoryStore::open()` 的幂等迁移中回填：先读取应用自有 Markdown 的第一个 H1，再使用来源文件名，最后使用“未命名笔记”。已有非空标题一律保留，Markdown 不修改。

## 标题规范

模型结构化结果 `distillation.title` 是首选。统一规范化会：去首尾空白、将换行折叠为空格、移除开头 Markdown `#` 标记、按 Unicode 字符限制 120 字。

生成 fallback 顺序：

1. 已校验的结构化结果标题；
2. 本地来源文件名；
3. 来源平台 + 日期（例如“哔哩哔哩笔记 2026-08-02”）；
4. “未命名笔记”。

重命名只接受 noteId、title、expectedRevision；Rust 执行 Unicode 校验、事务更新 title/updated_at/revision 及 FTS title，返回规范化 `LibraryEntry`。空标题返回 `NOTE_INVALID_TITLE`，旧 revision 返回 `NOTE_REVISION_CONFLICT`。

## 页面结构

`LibraryWorkspace` 保留唯一的分类和列表组件实例，将二者包入 `.library-sidebar`：

```text
library-layout
├─ library-sidebar
│  ├─ library-sources
│  └─ library-browser
├─ library-note
└─ library-inspector / note-chat-drawer
```

桌面三列：240–300px 左栏、可伸缩正文、220–280px 信息栏。左栏分类固定在上，列表卡内部滚动；窄窗口按左栏、正文、信息的顺序单列。正文标题提供普通显示、编辑、保存和取消；Enter 保存、Escape 取消，保存失败保留草稿。

## 一致性与错误处理

- Rust 命令成功提交后才发事件；失败时前端不提前删除或改名。
- 删除当前笔记后，列表查询刷新并选择下一条存在的笔记；若没有则清空正文和信息卡。
- 新建任务完成后发 `created`，首页和笔记库无需重启即可看到新标题。
- 事件载荷不包含标题正文、路径、URL 或 Markdown。
- 搜索 FTS 标题与重命名在同一事务更新，不重算正文向量；现有手动向量索引不受影响。

## 验证

先用 Rust/React 失败测试证明旧行为，再实现最小修复。自动验证覆盖查询、删除、任务保留、迁移、标题规范、revision、布局 DOM、编辑键盘行为、失败草稿、事件刷新和安全 Markdown。最终使用隔离 APPDATA 的 release EXE 执行删除、重启、重命名与 1536/1366/1024/窄窗口几何探测，保存截图、数据库查询和 SHA-256。

