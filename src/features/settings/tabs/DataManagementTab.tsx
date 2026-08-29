/**
 *数据管理设置页——导出偏好、本地存储位置、缓存清理和日志查看。
 */

import { useEffect, useState } from 'react';
import { Button, Card, Label, ListBox, Select, Tabs, type Key } from '@heroui/react';
import { CircleExclamation, CircleCheck, TrashBin, FolderOpen, ArrowRotateLeft, Eye, HardDrive } from '@gravity-ui/icons';
import { settingsPlatform } from '../../../platform/settings';
import type {
  CacheUsage,
  CacheCategory,
  CacheClearResult,
  LogDescriptor,
  LogLevel,
  LogTail,
  ExportPreferences,
  ExportFormat,
} from '../../../lib/types';
import type { SettingsEntryProps } from '../settingsTypes';
import { useStorage } from '../../storage/storageContext';
import SettingsConfirmDialog from '../components/SettingsConfirmDialog';

const CACHE_CATEGORIES: Array<{ value: Exclude<CacheCategory, 'all'>; label: string }> = [
  { value: 'temporary_media', label: '临时媒体' },
  { value: 'screenshots', label: '截图' },
  { value: 'transcription_intermediates', label: '转写中间文件' },
  { value: 'ai_index', label: 'AI 索引' },
];

const EXPORT_FORMATS: Array<{ value: ExportFormat; label: string }> = [
  { value: 'markdown', label: 'Markdown' },
  { value: 'html', label: 'HTML' },
  { value: 'text', label: '纯文本' },
];

const LOG_LEVELS: Array<{ value: LogLevel; label: string; description: string }> = [
  { value: 'debug', label: 'DEBUG', description: '输出最详细的调试信息' },
  { value: 'info', label: 'INFO', description: '输出常规运行信息' },
  { value: 'warning', label: 'WARN', description: '仅记录警告与错误' },
  { value: 'error', label: 'ERROR', description: '仅记录错误' },
];

type DataPanel = 'export' | 'storage' | 'cache' | 'logs';
type DirectoryCategory = 'app_data' | 'markdown' | 'logs';

function sameDirectory(left: string, right: string): boolean {
  const normalize = (value: string) => value.replace(/[\\/]+$/, '').toLocaleLowerCase();
  return normalize(left) === normalize(right);
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const mb = bytes / (1024 * 1024);
  if (mb < 1) return `${(bytes / 1024).toFixed(1)} KB`;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

/** DataManagementTab */
export default function DataManagementTab(props: SettingsEntryProps) {
  const storage = useStorage();
  const [cacheUsage, setCacheUsage] = useState<CacheUsage | null>(null);
  const [logs, setLogs] = useState<LogDescriptor[]>([]);
  const [logTail, setLogTail] = useState<LogTail | null>(null);
  const [exportPrefs, setExportPrefs] = useState<ExportPreferences | null>(null);
  const [loading, setLoading] = useState(true);
  const [logLoading, setLogLoading] = useState(false);
  const [logAction, setLogAction] = useState<'refresh' | 'clear' | 'level' | null>(null);
  const [logLevel, setCurrentLogLevel] = useState<LogLevel>(props.preferences.logLevel ?? 'info');
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);
  const [activePanel, setActivePanel] = useState<DataPanel>('export');

  // Confirm dialog state
  const [confirmClear, setConfirmClear] = useState<CacheCategory | null>(null);
  const [confirmClearLogs, setConfirmClearLogs] = useState(false);
  const [clearResult, setClearResult] = useState<CacheClearResult | null>(null);

  // Log state
  const [selectedLogId, setSelectedLogId] = useState<string | null>(null);
  const [logError, setLogError] = useState<string | null>(null);

  // Export prefs dirty state
  const [exportDraft, setExportDraft] = useState<ExportPreferences | null>(null);
  const [savingPrefs, setSavingPrefs] = useState(false);

  // Local storage directory state
  const [dirPending, setDirPending] = useState<DirectoryCategory | null>(null);
  const [dirError, setDirError] = useState<string | null>(null);
  const [dirStatus, setDirStatus] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([
      settingsPlatform.data.getCacheUsage(),
      settingsPlatform.data.listLogs(),
      settingsPlatform.data.getExportPreferences(),
    ]).then(([usage, logList, prefs]) => {
      setCacheUsage(usage);
      setLogs(logList);
      setExportPrefs(prefs);
      setExportDraft(prefs);
      setLoading(false);
    }).catch((e) => {
      setError(`加载数据失败: ${e instanceof Error ? e.message : String(e)}`);
      setLoading(false);
    });
  }, []);

  const refreshCache = async () => {
    try {
      const usage = await settingsPlatform.data.getCacheUsage();
      setCacheUsage(usage);
    } catch (e) {
      setError(`刷新缓存统计失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const handleClearCache = async (category: CacheCategory) => {
    setError(null);
    setSuccess(null);
    setClearResult(null);
    try {
      const result = await settingsPlatform.data.clearCache(category);
      setClearResult(result);
      setConfirmClear(null);
      await refreshCache();
      setSuccess(`已清理 ${formatBytes(result.removedBytes)}，移除 ${result.removedFiles} 个文件`);
    } catch (e) {
      setError(`清理缓存失败: ${e instanceof Error ? e.message : String(e)}`);
      setConfirmClear(null);
    }
  };

  const handleReadLog = async (id: string) => {
    setLogLoading(true);
    setLogError(null);
    setSelectedLogId(id);
    try {
      const tail = await settingsPlatform.data.readLog(id, 65536);
      setLogTail(tail);
    } catch (e) {
      setLogError(`读取日志失败: ${e instanceof Error ? e.message : String(e)}`);
      setLogTail(null);
    } finally {
      setLogLoading(false);
    }
  };

  const refreshLogs = async () => {
    setLogAction('refresh');
    setLogError(null);
    try {
      const nextLogs = await settingsPlatform.data.listLogs();
      setLogs(nextLogs);
      if (selectedLogId && !nextLogs.some((log) => log.id === selectedLogId)) {
        setSelectedLogId(null);
        setLogTail(null);
      }
    } catch (e) {
      setLogError(`刷新日志失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setLogAction(null);
    }
  };

  const handleSetLogLevel = async (nextLevel: LogLevel) => {
    const previousLevel = logLevel;
    setCurrentLogLevel(nextLevel);
    setLogAction('level');
    setLogError(null);
    try {
      const savedLevel = await settingsPlatform.data.setLogLevel(nextLevel);
      setCurrentLogLevel(savedLevel);
      props.onPreferencesChanged({ ...props.preferences, logLevel: savedLevel });
    } catch (e) {
      setCurrentLogLevel(previousLevel);
      setLogError(`更新日志级别失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setLogAction(null);
    }
  };

  const handleClearLogs = async () => {
    setConfirmClearLogs(false);
    setLogAction('clear');
    setLogError(null);
    try {
      const removed = await settingsPlatform.data.clearLogs();
      setSelectedLogId(null);
      setLogTail(null);
      setLogs(await settingsPlatform.data.listLogs());
      setSuccess(`已清除 ${removed} 个日志文件`);
    } catch (e) {
      setLogError(`清除日志失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setLogAction(null);
    }
  };

  const handleSaveExportPrefs = async () => {
    if (!exportDraft) return;
    setSavingPrefs(true);
    setError(null);
    try {
      const saved = await settingsPlatform.data.saveExportPreferences(exportDraft);
      setExportPrefs(saved);
      setSuccess('导出偏好已保存');
    } catch (e) {
      setError(`保存导出偏好失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setSavingPrefs(false);
    }
  };

  const handleRestoreExportPrefs = async () => {
    try {
      const restored = await settingsPlatform.data.restoreExportPreferences();
      setExportPrefs(restored);
      setExportDraft(restored);
      setSuccess('导出偏好已恢复默认');
    } catch (e) {
      setError(`恢复默认失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const handleChooseDirectory = async (category: DirectoryCategory) => {
    setDirPending(category);
    setDirError(null);
    setDirStatus(null);
    try {
      const selectedPath = await settingsPlatform.storage.chooseDirectory();
      if (!selectedPath) return;
      await storage.requestMigration(category, selectedPath);
      setDirStatus('请在迁移确认框中核对目录和文件数量');
    } catch (e) {
      setDirError(`选择目录失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setDirPending(null);
    }
  };

  const handleRestoreDefaultDirectory = async (category: DirectoryCategory) => {
    setDirPending(category);
    setDirError(null);
    setDirStatus(null);
    try {
      await storage.requestRestoreDefault(category);
      setDirStatus('请在迁移确认框中确认恢复默认位置');
    } catch (e) {
      setDirError(`恢复默认失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setDirPending(null);
    }
  };

  if (loading) return <div role="status">正在加载数据管理信息...</div>;

  const directories: Array<{
    id: string;
    category: DirectoryCategory;
    label: string;
    description: string;
    path: string;
    defaultPath: string;
  }> = [
    {
      id: 'app-data',
      category: 'app_data',
      label: '应用数据目录',
      description: '保存偏好设置、历史记录和应用数据库。',
      path: storage.layout.paths.appDataDir,
      defaultPath: storage.layout.defaults.appDataDir,
    },
    {
      id: 'markdown',
      category: 'markdown',
      label: 'Markdown 导出目录',
      description: '保存生成的完整 Markdown 笔记和导出文件。',
      path: storage.layout.paths.markdownDir,
      defaultPath: storage.layout.defaults.markdownDir,
    },
    {
      id: 'logs',
      category: 'logs',
      label: '诊断日志目录',
      description: '保存用于排查问题的本地诊断日志。',
      path: storage.layout.paths.logDir,
      defaultPath: storage.layout.defaults.logDir,
    },
  ];

  const totalLogBytes = logs.reduce((total, log) => total + log.bytes, 0);
  const currentLogLevelLabel = LOG_LEVELS.find((level) => level.value === logLevel)?.label ?? 'INFO';

  return (
    <div className="tab-content space-y-6">
      <section className="space-y-2">
        <h2 className="text-xl font-semibold text-foreground">数据管理</h2>
        <p className="text-sm text-muted">管理 VedioNotes 的导出位置、应用缓存和诊断日志。</p>
      </section>
      <Tabs selectedKey={activePanel} onSelectionChange={(key: Key) => setActivePanel(String(key) as DataPanel)} className="w-full">
        <Tabs.ListContainer>
          <Tabs.List aria-label="数据管理分类" className="w-full *:flex-1">
            <Tabs.Tab id="export"><FolderOpen width={16} />导出设置<Tabs.Indicator /></Tabs.Tab>
            <Tabs.Tab id="storage"><HardDrive width={16} />存储位置<Tabs.Indicator /></Tabs.Tab>
            <Tabs.Tab id="cache"><TrashBin width={16} />缓存管理<Tabs.Indicator /></Tabs.Tab>
            <Tabs.Tab id="logs"><Eye width={16} />日志管理<Tabs.Indicator /></Tabs.Tab>
          </Tabs.List>
        </Tabs.ListContainer>
      </Tabs>

      {error && <div role="alert" className="cipher-error-banner"><CircleExclamation width={16} /> {error}</div>}
      {success && <div role="status" className="cipher-success-banner"><CircleCheck width={16} /> {success}</div>}
      {clearResult && (
        <div className="cipher-clear-result">
          <strong>清理结果</strong>
          <span>移除 {clearResult.removedFiles} 个文件，{formatBytes(clearResult.removedBytes)}</span>
          {clearResult.preservedPaths.length > 0 && (
            <span>保留 {clearResult.preservedPaths.length} 个路径</span>
          )}
        </div>
      )}

      {/* Export Preferences */}
      <section className="space-y-5" hidden={activePanel !== 'export'}>
        <h3 className="sr-only">导出设置</h3>
        {exportDraft && (
          <Card className="cipher-export-card">
              <Select className="cipher-settings-select" selectedKey={exportDraft.format} onSelectionChange={(key) => { if (key != null) setExportDraft({ ...exportDraft, format: String(key) as ExportFormat }); }} variant="secondary" fullWidth>
                <Label className="cipher-settings-select-label">默认导出格式</Label>
                <Select.Trigger className="cipher-settings-select-trigger cipher-export-format-trigger"><Select.Value className="cipher-settings-select-value cipher-export-format-value">{EXPORT_FORMATS.find((item) => item.value === exportDraft.format)?.label}</Select.Value><Select.Indicator className="cipher-settings-select-indicator" /></Select.Trigger>
                <Select.Popover className="cipher-settings-select-popover"><ListBox className="cipher-settings-select-listbox">{EXPORT_FORMATS.map((item) => <ListBox.Item className="cipher-settings-select-option" key={item.value} id={item.value} textValue={item.label}>{item.label}<ListBox.ItemIndicator className="cipher-settings-select-option-indicator" /></ListBox.Item>)}</ListBox></Select.Popover>
            </Select>
            <div className="cipher-checkbox-group">
              <label>
                <input
                  type="checkbox"
                  checked={exportDraft.includeScreenshots}
                  onChange={(e) => setExportDraft({ ...exportDraft, includeScreenshots: e.target.checked })}
                />
                包含截图
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={exportDraft.includeSubtitles}
                  onChange={(e) => setExportDraft({ ...exportDraft, includeSubtitles: e.target.checked })}
                />
                包含字幕
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={exportDraft.includeSourceMetadata}
                  onChange={(e) => setExportDraft({ ...exportDraft, includeSourceMetadata: e.target.checked })}
                />
                包含来源元数据
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={exportDraft.includeDiagnosticLog}
                  onChange={(e) => setExportDraft({ ...exportDraft, includeDiagnosticLog: e.target.checked })}
                />
                包含诊断日志
              </label>
            </div>
            <div className="cipher-model-actions">
              <Button variant="primary" onClick={handleSaveExportPrefs} isDisabled={savingPrefs || JSON.stringify(exportDraft) === JSON.stringify(exportPrefs)}>
                {savingPrefs ? '保存中…' : '保存导出偏好'}
              </Button>
              <Button variant="ghost" onClick={handleRestoreExportPrefs}><ArrowRotateLeft width={14} />恢复默认</Button>
              <Button variant="ghost" onClick={() => settingsPlatform.data.openExportDirectory()}><FolderOpen width={14} />打开导出目录</Button>
            </div>
          </Card>
        )}
      </section>

      {/* Storage Locations */}
      <section className="cipher-storage-location-panel" hidden={activePanel !== 'storage'}>
        <header className="cipher-storage-location-heading">
          <div>
            <h3 className="text-lg font-semibold">存储位置</h3>
            <p>集中管理应用数据、Markdown 导出和诊断日志目录。</p>
          </div>
          <span>更改位置前会显示迁移确认</span>
        </header>
        {dirError && <div role="alert" className="cipher-error-banner"><CircleExclamation width={16} /> {dirError}</div>}
        {dirStatus && <div role="status" className="cipher-success-banner"><CircleCheck width={16} /> {dirStatus}</div>}
        <div className="cipher-storage-location-grid">
          {directories.map((directory) => {
            const isDefault = sameDirectory(directory.path, directory.defaultPath);
            return (
              <Card key={directory.id} className="cipher-storage-location-card">
                <Card.Header className="cipher-storage-location-card-header">
                  <div>
                    <Card.Title>{directory.label}</Card.Title>
                    <Card.Description>{directory.description}</Card.Description>
                  </div>
                  <span className={`cipher-storage-location-badge ${isDefault ? 'is-default' : ''}`}>
                    {isDefault ? '默认位置' : '自定义位置'}
                  </span>
                </Card.Header>
                <Card.Content className="cipher-storage-location-content">
                  <code className="cipher-storage-location-path">{directory.path || '未配置'}</code>
                </Card.Content>
                <Card.Footer className="cipher-storage-location-actions">
                  <Button size="sm" variant="outline" aria-label={`打开 ${directory.label}`} onPress={() => storage.openDirectory(directory.category)}>
                    <FolderOpen width={15} />打开
                  </Button>
                  <Button size="sm" variant="secondary" aria-label={`更改 ${directory.label}`} isDisabled={dirPending !== null} onPress={() => handleChooseDirectory(directory.category)}>
                    {dirPending === directory.category ? '选择中…' : '更改'}
                  </Button>
                  <Button size="sm" variant="ghost" aria-label={`恢复默认 ${directory.label}`} isDisabled={dirPending !== null || isDefault} onPress={() => handleRestoreDefaultDirectory(directory.category)}>
                    <ArrowRotateLeft width={14} />默认
                  </Button>
                </Card.Footer>
              </Card>
            );
          })}
        </div>
      </section>

      {/* Cache Management */}
      <section className="space-y-5" hidden={activePanel !== 'cache'}>
        <h3 className="sr-only">缓存管理</h3>
        {cacheUsage && (
          <Card className="cipher-cache-card">
            <div className="cipher-cache-total">
              <strong>总占用：{formatBytes(cacheUsage.totalBytes)}</strong>
              <Button size="sm" variant="ghost" onClick={refreshCache}><ArrowRotateLeft width={14} />刷新</Button>
            </div>
            <div className="cipher-cache-list">
              {cacheUsage.categories.map((item) => {
                const cat = CACHE_CATEGORIES.find((c) => c.value === item.category);
                return (
                  <div key={item.category} className="cipher-cache-item">
                    <span className="cipher-cache-label">{cat?.label ?? item.category}</span>
                    <span className="cipher-cache-size">{formatBytes(item.bytes)}（{item.fileCount} 个文件）</span>
                    <Button
                      size="sm"
                      variant="danger"
                      onClick={() => setConfirmClear(item.category)}
                    >
                      <TrashBin width={14} />清理
                    </Button>
                  </div>
                );
              })}
            </div>
            <div className="cipher-cache-clear-all">
              <Button variant="danger" onClick={() => setConfirmClear('all')}>
                <TrashBin width={14} />清理全部缓存
              </Button>
            </div>
          </Card>
        )}
      </section>

      {/* Log Management */}
      <section className="cipher-log-dashboard" hidden={activePanel !== 'logs'} aria-label="日志管理">
        <div className="cipher-log-sidebar">
          <Card className="cipher-log-overview-card">
            <Card.Header className="cipher-log-card-heading">
              <div>
                <Card.Title>日志概览</Card.Title>
                <Card.Description>当前日志文件与记录级别。</Card.Description>
              </div>
            </Card.Header>
            <Card.Content className="cipher-log-overview-content">
              <dl className="cipher-log-stats">
                <div><dt>日志文件</dt><dd>{logs.length} 个</dd></div>
                <div><dt>总大小</dt><dd>{formatBytes(totalLogBytes)}</dd></div>
                <div><dt>当前级别</dt><dd><span className={`cipher-log-level-badge is-${logLevel}`}>{currentLogLevelLabel}</span></dd></div>
              </dl>
            </Card.Content>
            <Card.Footer className="cipher-log-overview-actions">
              <Button size="sm" variant="outline" onPress={() => settingsPlatform.data.openLogDirectory()}>
                <FolderOpen width={15} />打开目录
              </Button>
              <Button size="sm" variant="secondary" isDisabled={logAction !== null} onPress={() => void refreshLogs()}>
                <ArrowRotateLeft width={15} />{logAction === 'refresh' ? '刷新中…' : '刷新日志'}
              </Button>
              <Button size="sm" variant="danger" isDisabled={logAction !== null || logs.length === 0} onPress={() => setConfirmClearLogs(true)}>
                <TrashBin width={15} />清除日志
              </Button>
            </Card.Footer>
          </Card>

          <Card className="cipher-log-level-card">
            <Card.Header className="cipher-log-card-heading">
              <div>
                <Card.Title>日志级别</Card.Title>
                <Card.Description>修改后立即写入当前日志配置。</Card.Description>
              </div>
            </Card.Header>
            <Card.Content>
              <fieldset className="cipher-log-level-options" disabled={logAction === 'level'}>
                <legend className="sr-only">选择日志级别</legend>
                {LOG_LEVELS.map((level) => (
                  <label key={level.value} className={`cipher-log-level-option ${logLevel === level.value ? 'selected' : ''}`}>
                    <span className="cipher-log-level-copy">
                      <strong>{level.label}</strong>
                      <small>{level.description}</small>
                    </span>
                    <input
                      type="radio"
                      name="cipher-log-level"
                      value={level.value}
                      checked={logLevel === level.value}
                      onChange={() => void handleSetLogLevel(level.value)}
                    />
                  </label>
                ))}
              </fieldset>
            </Card.Content>
          </Card>
        </div>

        <Card className="cipher-log-workspace">
          <Card.Header className="cipher-log-card-heading">
            <div>
              <Card.Title>最近日志</Card.Title>
              <Card.Description>选择一个日志文件查看内容。</Card.Description>
            </div>
          </Card.Header>
          <Card.Content className="cipher-log-workspace-content">
            <div className="cipher-log-file-pane" aria-label="日志文件列表">
              {logs.length === 0 ? (
                <p className="cipher-empty-state">暂无日志文件。</p>
              ) : logs.map((log) => (
                <button
                  key={log.id}
                  type="button"
                  aria-label={`查看日志 ${log.name}`}
                  aria-pressed={selectedLogId === log.id}
                  className={`cipher-log-item ${selectedLogId === log.id ? 'selected' : ''}`}
                  onClick={() => void handleReadLog(log.id)}
                >
                  <span className="cipher-log-name">{log.name}</span>
                  <span className="cipher-log-size">{formatBytes(log.bytes)}</span>
                  {log.modifiedAt && <span className="cipher-log-date">{new Date(log.modifiedAt).toLocaleString()}</span>}
                </button>
              ))}
            </div>

            <div className="cipher-log-preview-pane" aria-live="polite">
              {logLoading ? (
                <div role="status" className="cipher-log-preview-state">正在读取日志...</div>
              ) : logTail ? (
                <div className="cipher-log-tail">
                  <div className="cipher-log-tail-heading">
                    <h4>{logTail.id}</h4>
                    {logTail.truncated && <span className="cipher-log-truncated">仅显示末尾 64 KiB</span>}
                  </div>
                  <pre className="cipher-log-content">{logTail.content}</pre>
                </div>
              ) : (
                <div className="cipher-log-preview-state">请选择左侧日志文件查看内容。</div>
              )}
            </div>
          </Card.Content>
          {logError && <Card.Footer><div role="alert" className="cipher-error-banner"><CircleExclamation width={16} /> {logError}</div></Card.Footer>}
        </Card>
      </section>

      <SettingsConfirmDialog
        isOpen={confirmClear !== null}
        title="确认清理缓存"
        description={<>确定要清理<strong>{confirmClear === 'all' ? '全部缓存' : CACHE_CATEGORIES.find((c) => c.value === confirmClear)?.label ?? confirmClear}</strong>吗？清理后无法恢复。</>}
        confirmLabel="确认清理"
        onOpenChange={(open) => { if (!open) setConfirmClear(null); }}
        onConfirm={() => { if (confirmClear) void handleClearCache(confirmClear); }}
      />

      <SettingsConfirmDialog
        isOpen={confirmClearLogs}
        title="确认清除日志"
        description="确定要删除全部诊断日志吗？清除后无法恢复。"
        confirmLabel="确认清除日志"
        isPending={logAction === 'clear'}
        onOpenChange={setConfirmClearLogs}
        onConfirm={() => void handleClearLogs()}
      />
    </div>
  );
}
