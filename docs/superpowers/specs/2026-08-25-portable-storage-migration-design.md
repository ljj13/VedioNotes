# VedioNotes 可移植存储与确认式目录迁移设计

日期：2026-08-25  
状态：已通过对话设计评审，待用户复核书面规格

## 1. 背景与目标

VedioNotes 当前把应用数据和诊断日志放在 Tauri 的 Windows `%AppData%` 目录，Markdown 默认输出到系统视频目录。关于页只能打开目录，不能改变位置。这不符合用户希望把数据放在应用所在磁盘、避免 C 盘被大量模型、数据库、缓存和日志占用的要求。

本项目要实现：

1. 应用数据、Markdown 输出、诊断日志三个目录均可独立移动。
2. 新安装默认将三个目录放在 EXE 同级 `VedioNotesData` 下。
3. 旧版本数据必须先获得用户明确确认，之后才开始迁移。
4. 以后任何更改位置或恢复默认也必须先确认，不得后台自动移动。
5. 迁移成功并经新进程验证后自动删除旧目录，不提供保留旧目录选项。
6. 迁移失败、取消、崩溃或目标不可用时，不得删除旧数据或切换到未验证目录。
7. 不得静默回退到 C 盘保存数据库、模型、缓存、Markdown 或日志。

## 2. 默认目录布局

可写的 EXE 目录使用以下默认结构：

```text
VedioNotes.exe
VedioNotes.paths.json
VedioNotesData/
├─ AppData/
├─ Markdown/
└─ Logs/
```

目录职责：

- `AppData`：`profiles.json`、`preferences.json`、`history.sqlite`、能力配置、笔记附件、模型、CUDA/SenseVoice 运行时、缓存、任务临时媒体及其他应用状态。
- `Markdown`：用户生成或导出的 Markdown/HTML/文本笔记。
- `Logs`：结构化诊断日志及其轮转文件。

任务下载、转写中间文件和其他可能占用大量空间的临时媒体统一放在 `AppData/Cache/TemporaryMedia`，不能继续默认写入 Windows 系统临时目录。系统临时目录只允许第三方系统组件无法配置的短生命周期小文件；实现时必须审计 `std::env::temp_dir()` 的所有调用，避免大型媒体或模型间接写回 C 盘。

## 3. 路径清单与启动解析

路径不能继续以 `preferences.json` 为唯一来源，因为 `preferences.json` 本身位于会被迁移的应用数据目录。新增独立的路径清单：

```ts
type StorageLayoutV1 = {
  schemaVersion: 1;
  revision: number;
  appDataDir: string;
  markdownDir: string;
  logDir: string;
  pendingMigration?: MigrationJournal;
};
```

### 3.1 权威顺序

Windows 启动时按以下顺序解析：

1. EXE 同级 `VedioNotes.paths.json`；
2. 当 EXE 目录不可写时，读取 `HKCU\Software\VedioNotes\StorageLayout` 中的路径清单；
3. 两者均不存在时先发现旧版目录；若存在旧数据，则构造并保存一个指向旧目录的 legacy layout，仅保持旧版数据继续可用并标记 `legacyMigrationAvailable`，不复制、移动或删除任何文件；
4. 不存在旧数据且 EXE 目录可写时，初始化默认 `VedioNotesData`；
5. 不存在旧数据且 EXE 目录不可写时，进入 `storage_setup_required` 状态，渲染窗口并要求用户选择可写的数据根目录；在选择完成前不创建数据库、日志或模型目录，也不静默使用 `%AppData%`。

注册表回退只保存三个路径、schema 和 revision，不保存笔记、提示词、模型信息、日志正文、凭据或其他用户内容。实际持久化数据仍全部位于用户选择的目录。

### 3.2 原子保存和备份

- JSON 清单使用同目录临时文件、flush/sync 和原子 rename。
- 保存前保留一份 `VedioNotes.paths.backup.json`。
- 注册表写入采用完整 JSON 值和 revision，读取时执行 schema 与路径校验。
- 清单损坏时优先恢复上一个有效清单；不能恢复时进入设置必需状态，不猜测路径。

### 3.3 旧偏好兼容

`preferences.markdownOutputDir` 只作为旧版本迁移输入。完成 StorageLayout 初始化后，三个路径都由 StorageLayout 统一管理；旧字段保留一个兼容周期但不再作为运行时权威来源，避免数据管理页和关于页各自保存不同路径。

## 4. 旧版本检测与首次迁移

升级版本启动时检测：

- Tauri 旧应用数据目录 `%AppData%\com.local.videodistiller`；
- 旧应用数据内的 `logs`；
- 旧 `preferences.json` 中的自定义 Markdown 目录，或旧默认视频目录。

检测到旧数据时：

1. 先渲染主窗口，不同步阻塞窗口创建。
2. 展示迁移提示，列出三个类别的源目录、目标目录、文件数、总大小和目标磁盘可用空间。
3. 用户明确点击“确认迁移”后才创建迁移计划并开始复制。
4. 用户选择“暂不迁移”时，本次启动继续使用旧布局；下次启动仍提示，但不自动执行。
5. 初始迁移作为一个包含三类目录的组合事务：旧 AppData 迁移时排除其 `logs` 子目录，由 Logs 类别单独迁移，避免重复复制。

旧版 layout 暂时允许 Logs 位于 AppData 内部，以便升级后继续运行；完成首次组合迁移后，最终三个目录必须恢复为互不嵌套。若用户试图在旧版嵌套状态下只迁移 AppData，后端必须要求把 Logs 纳入同一计划或先迁移 Logs，不能删除仍在使用的日志目录。

Windows Credential Manager 中的 API Key 不属于文件目录，不复制或删除。

## 5. 迁移状态机

所有迁移由 Rust `StorageMigrationService` 执行。前端不能直接写路径清单。

```text
planned
  → copying
  → verifying
  → switching
  → restart_required
  → validating_after_restart
  → deleting_source
  → completed
```

失败分支：

```text
planned/copying → cancelled
任意切换前阶段 → failed_without_switch
switching 之后启动验证失败 → rolled_back
```

### 5.1 Preflight

Rust 在返回迁移计划前必须：

- 规范化并校验源路径和目标路径；
- 拒绝空路径、文件路径、卷根目录和受保护系统目录；
- 拒绝目标位于源目录内或源目录位于目标目录内；
- 拒绝 AppData、Markdown、Logs 三个最终目录互相嵌套或相同；
- 目标必须不存在或为空；第一版不支持合并非空目录；
- 验证目标可创建、可写、可 rename；
- 统计文件数和字节数并检查目标卷可用空间，预留合理安全余量；
- 检查没有提炼任务、模型/CUDA/SenseVoice 下载、缓存清理或其他文件写入操作正在运行；
- 生成一次性、短时有效的 `migrationId` 和计划摘要。

### 5.2 用户确认

前端展示计划摘要并要求用户确认。`execute_storage_migration(migrationId)` 只接受尚未使用、未过期且 revision 未变化的计划 ID。不得用一个布尔 `confirmed=true` 绕过确认，也不得复用旧计划。

恢复默认同样先生成计划并确认，行为与自定义目标迁移一致。

### 5.3 Copying

- 数据先复制到目标同级 `.vedionotes-migrating-<id>` 临时目录。
- 遍历时拒绝危险的循环符号链接/重解析点；普通文件使用流式复制。
- 事件报告类别、阶段、已处理文件数、总文件数、已复制字节和总字节。
- 复制阶段可以取消；取消后删除临时目录，源目录和当前清单保持不变。
- 不在日志或事件中发送完整路径、当前文件名或目录内容。

### 5.4 Verifying

- 比较文件数量和总大小。
- 对 JSON 配置执行解析和 schema 校验。
- 对 `history.sqlite` 执行 `PRAGMA integrity_check`。
- 对数据库、JSON、索引和其他关键小文件比较 SHA-256。
- 对模型和运行时大文件流式比较 SHA-256，不一次性载入内存。
- 校验期间不允许取消，避免留下不明确的用户预期；失败则删除临时目标并保持旧布局。

### 5.5 Switching 与重启

- 临时目标在同卷内原子 rename 为最终目录。
- 路径清单写入 `pendingMigration` journal，包含旧布局、新布局、迁移类别、状态和 revision，不包含用户文件名。
- 清单写入成功后进入不可取消阶段，并由前端提示自动重启。
- 三类目录统一通过重启切换；不在运行中替换数据库、ManagedServices 或全局诊断 logger。

### 5.6 新进程验证和删除旧目录

新进程读取 journal 后：

1. 使用新路径创建 ManagedServices 和诊断 logger。
2. 验证配置可读、数据库可打开、日志可写、Markdown 目录可创建测试文件并立即删除。
3. 健康检查成功后进入 `deleting_source`，自动删除旧目录。
4. 删除操作幂等；若删除中崩溃，下次启动继续完成。
5. 旧目录删除成功后清除 journal 并写入最终 revision。

若新路径健康检查失败：

- 原子恢复旧布局；
- 保留旧目录；
- 不删除或覆盖旧数据；
- 将失败的新目录标记为可清理残留；
- 显示结构化错误和恢复结果。

## 6. 后端结构

新增建议模块：

```text
src-tauri/src/storage_layout.rs
src-tauri/src/storage_migration.rs
```

职责：

- `StorageLayoutStore`：发现、校验、备份和原子保存路径清单。
- `StorageLayout`：三个权威目录及 revision。
- `StorageMigrationService`：计划、确认 token、复制、校验、journal、取消、恢复和进度。
- `StorageOperationGuard`：阻止迁移与任务/下载/清理并发。

`ManagedServices` 在启动时接收已解析的 `StorageLayout`，不再从 `profile_path.parent()` 推导所有目录。至少明确持有：

```text
app_data_root
markdown_root
log_root
```

模型、CUDA、SenseVoice、历史数据库、能力输出、配置和缓存继续从 `app_data_root` 的受控子目录解析。Diagnostics 从独立 `log_root` 初始化。

现有 `create_task_work_dir()`、下载器和缓存统计改为从 `app_data_root/Cache/TemporaryMedia` 解析，不再各自调用 `std::env::temp_dir()` 形成第二套大型文件路径。

## 7. Tauri 命令和事件

新增命令：

```text
get_storage_layout
initialize_storage_layout
get_legacy_storage_migration
plan_storage_migration
execute_storage_migration
cancel_storage_migration
get_storage_migration_status
```

`get_storage_layout` 在未配置时返回 `storage_setup_required` 状态而不是创建回退目录。`initialize_storage_layout(root)` 只用于没有现有数据和路径清单的首次设置：Rust 校验所选根目录，在其下创建 `AppData/Markdown/Logs`，原子保存路径清单并要求重启。检测到 legacy 数据时该命令必须拒绝，强制走需要迁移确认 ID 的旧版迁移流程，不能借“首次设置”绕过确认。

主要结构：

```ts
type StorageCategory = "app_data" | "markdown" | "logs" | "all_legacy";

type StorageMigrationPlan = {
  migrationId: string;
  category: StorageCategory;
  sourceDisplay: string;
  targetDisplay: string;
  fileCount: number;
  totalBytes: number;
  availableBytes: number;
  expiresAt: string;
  layoutRevision: number;
};

type StorageMigrationProgress = {
  migrationId: string;
  category: StorageCategory;
  stage: string;
  processedFiles: number;
  totalFiles: number;
  processedBytes: number;
  totalBytes: number;
  cancellable: boolean;
};
```

`sourceDisplay` 和 `targetDisplay` 只返回适合 UI 展示的路径；不得进入诊断日志或隐私扫描输出。迁移进度事件使用 `storage-migration://progress`，完成/失败事件只携带 ID、阶段、结构化错误码和 revision。

## 8. 前端交互

“设置 > 关于 > 本地目录”三个卡片统一显示：

```text
目录名称                         默认 / 自定义
当前完整路径
[打开目录] [更改位置] [恢复默认]
```

- `更改位置` 打开目录选择器，然后调用 `plan_storage_migration`。
- `恢复默认` 目标为 EXE 同级的对应默认目录，也必须先计划和确认。
- 已位于默认路径时禁用“恢复默认”。
- 所有按钮具备 loading、disabled、focus-visible 和键盘操作状态。

确认对话框显示：

- 类别；
- 源路径和目标路径；
- 文件数、总大小和目标磁盘剩余空间；
- 明确警告迁移完成后会自动重启，新路径验证成功后旧目录会自动删除。

进度对话框：

- 复制阶段显示进度条和“取消迁移”；
- 验证、切换和重启阶段不可取消；
- 不能通过关闭按钮或 Escape 跳过关键状态；
- 窄窗口下路径换行但按钮不溢出。

首次升级迁移复用同一对话框和进度组件，不另写一套迁移逻辑。

“设置 > 数据管理”中的 Markdown 目录入口改为调用相同 Storage API，避免保留第二条路径写入链路。

## 9. 错误模型

错误使用稳定代码：

```text
STORAGE_SETUP_REQUIRED
STORAGE_ALREADY_CONFIGURED
STORAGE_LEGACY_MIGRATION_REQUIRED
STORAGE_LAYOUT_CORRUPT
STORAGE_PATH_INVALID
STORAGE_PATH_OVERLAP
STORAGE_TARGET_NOT_EMPTY
STORAGE_TARGET_NOT_WRITABLE
STORAGE_SPACE_INSUFFICIENT
STORAGE_BUSY
STORAGE_PLAN_EXPIRED
STORAGE_REVISION_CONFLICT
STORAGE_COPY_FAILED
STORAGE_VERIFY_FAILED
STORAGE_SWITCH_FAILED
STORAGE_RESTART_VALIDATION_FAILED
STORAGE_ROLLBACK_FAILED
STORAGE_SOURCE_DELETE_FAILED
```

错误返回用户可执行的恢复建议，但不把底层路径、文件名、SQL 或系统异常完整暴露到诊断日志。

## 10. 安全与隐私边界

- 所有路径规范化、目录包含关系、空目录和写权限检查在 Rust 执行。
- 前端传入的路径不能直接写入清单。
- 不允许迁移到 App 安装资源目录内部的文件位置，默认 `VedioNotesData` 除外。
- 不跟随可能逃出源根目录的符号链接或 reparse point。
- 迁移诊断记录只包含迁移 ID、类别、阶段、百分比、错误码和耗时。
- 默认诊断包不得包含路径清单、完整路径、文件名或目录内容。
- 路径显示只存在于当前设置页面 DOM，不进入持久化前端日志。

## 11. 测试策略

### 11.1 Rust 单元与集成测试

- 默认路径始终从测试 EXE 目录生成，不依赖真实用户 C 盘。
- EXE 目录不可写时返回 setup required，不静默回退。
- JSON/注册表布局读取、revision、备份、损坏恢复和原子替换。
- 三类目录独立计划、恢复默认和组合旧版迁移。
- 未确认、过期、重复使用、revision 冲突的计划均被拒绝。
- 非空目标、权限不足、空间不足、相同/嵌套目录被拒绝。
- 复制取消、复制失败、校验失败和清单写入失败保持源目录与旧清单。
- JSON、SQLite 和 SHA-256 校验。
- 切换后启动失败执行回滚。
- 新进程验证成功后删除旧目录；删除中断可继续。
- 并发任务或下载期间返回 STORAGE_BUSY。
- 事件和日志哨兵扫描不泄露路径或文件名。

所有测试使用隔离临时根目录和可注入的 EXE 路径、磁盘空间探针、注册表替身及失败注入器，不能触碰真实用户数据。

### 11.2 React 测试

- 三张卡片均显示打开、更改和恢复默认。
- 默认目录禁用恢复按钮，自定义目录启用。
- 选择目录后只生成计划，不自动执行。
- 用户取消确认不调用 execute。
- 复制阶段可取消，验证阶段不可取消。
- 错误保留当前路径并给出可恢复提示。
- 首次旧版迁移提示和普通迁移复用相同交互。
- 窄窗口下无横向溢出。

### 11.3 真实验收

- 隔离 profile 验证 AppData、Markdown、Logs 分别迁移。
- 验证首次旧版组合迁移。
- 验证重启后的数据库、笔记、配置、模型状态、日志写入和 Markdown 导出。
- 验证旧目录自动删除。
- 注入一次新目录启动失败，验证回滚且旧目录保留。
- 使用 WebView2 CDP 截图和 DOM 几何验证桌面/窄窗口。
- 构建 Release EXE，并确认页面 URL 仍为 `http://tauri.localhost/`。

## 12. 完成门禁

只有以下全部通过才可宣布完成：

```text
[ ] Rust 单元与集成测试通过
[ ] React 组件与交互测试通过
[ ] TypeScript/Vite 正式构建通过
[ ] 静态契约、路径安全和隐私门禁通过
[ ] cargo check 与完整 cargo test 通过
[ ] Tauri Release EXE 构建通过
[ ] 三类目录独立迁移通过
[ ] 旧版组合迁移通过
[ ] 迁移确认不可绕过
[ ] 新进程验证后旧目录删除通过
[ ] 失败回滚通过
[ ] 数据库完整性与模型文件摘要通过
[ ] 真实页面宽窄窗口验收通过
[ ] Release WebView 使用 tauri.localhost
```

最终报告必须列出准确命令、测试数量、EXE 路径/时间/SHA-256、隔离测试根目录、迁移 journal、数据库校验结果、截图与几何数据，以及任何未执行项目和原因。

## 13. 非目标

- 本轮不实现云同步、跨设备同步或网络迁移。
- 第一版不合并非空目标目录。
- 第一版不支持迁移过程中继续运行提炼或下载任务。
- 不使用 NTFS junction/symlink 作为正式存储方案。
- 不把数据库、模型或日志塞进注册表。
- 不因实现目录迁移而重构无关设置页面、AI 接入、转写业务或标题栏。
