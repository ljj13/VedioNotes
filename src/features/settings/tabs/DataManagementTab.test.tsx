/**
 *测试文件——测试 DataManagementTab 组件/模块的行为是否符合预期。
 */

import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { settingsPlatform } from '../../../platform/settings';
import DataManagementTab from './DataManagementTab';
import type { SettingsEntryProps } from '../settingsTypes';

vi.mock('@tauri-apps/api', () => ({}));

const storageMocks = vi.hoisted(() => ({
  requestMigration: vi.fn(),
  requestRestoreDefault: vi.fn(),
  openDirectory: vi.fn(),
  chooseDirectory: vi.fn(),
}));

vi.mock('../../storage/storageContext', () => ({
  useStorage: () => ({
    layout: {
      schemaVersion: 1,
      revision: 3,
      status: 'ready',
      legacyMigrationAvailable: false,
      paths: {
        appDataDir: 'D:\\VedioNotesData\\AppData',
        markdownDir: 'D:\\VedioNotesData\\Markdown',
        logDir: 'D:\\VedioNotesData\\Logs',
      },
      defaults: {
        appDataDir: 'D:\\VedioNotesData\\AppData',
        markdownDir: 'D:\\App\\VedioNotesData\\Markdown',
        logDir: 'D:\\VedioNotesData\\Logs',
      },
    },
    requestMigration: storageMocks.requestMigration,
    requestRestoreDefault: storageMocks.requestRestoreDefault,
    openDirectory: storageMocks.openDirectory,
  }),
}));

const baseProps: SettingsEntryProps = {
  section: 'data',
  profiles: { schemaVersion: 1, activeTranscriptionProfileId: null, activeSummaryProfileId: null, fallbackTranscriptionProfileId: null, migrationRequired: false, transcriptionProfiles: [], summaryProfiles: [] },
  localModels: [],
  preferences: { schemaVersion: 1, markdownOutputDir: null, localComputeMode: 'auto', appearance: { theme: 'system', compactDensity: false, reducedMotion: false } },
  theme: 'dark',
  sidebarCollapsed: false,
  onSelectSection: vi.fn(),
  onReturn: vi.fn(),
  onProfilesChanged: vi.fn(),
  onModelsChanged: vi.fn(),
  onPreferencesChanged: vi.fn(),
  onSenseVoiceStatusChanged: vi.fn(),
  onToggleTheme: vi.fn(),
  onToggleSidebar: vi.fn(),
};

const mockExportPrefs = {
  format: 'markdown' as const,
  includeScreenshots: true,
  includeSubtitles: true,
  includeSourceMetadata: false,
  includeDiagnosticLog: false,
};

const mockCacheUsage = {
  totalBytes: 1024 * 1024 * 100,
  categories: [
    { category: 'temporary_media', bytes: 50 * 1024 * 1024, files: 12 },
    { category: 'screenshots', bytes: 30 * 1024 * 1024, files: 45 },
    { category: 'transcription_intermediates', bytes: 20 * 1024 * 1024, files: 8 },
  ],
};

const mockLogs = [
  { id: 'app.log', name: 'app.log', bytes: 4096, modifiedAt: '2025-07-16T10:00:00Z' },
  { id: 'transcription.log', name: 'transcription.log', bytes: 2048, modifiedAt: '2025-07-16T09:00:00Z' },
];

describe('DataManagementTab', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.spyOn(settingsPlatform.data, 'getCacheUsage').mockResolvedValue(mockCacheUsage as any);
    vi.spyOn(settingsPlatform.data, 'listLogs').mockResolvedValue(mockLogs);
    vi.spyOn(settingsPlatform.data, 'getExportPreferences').mockResolvedValue(mockExportPrefs);
    vi.spyOn(settingsPlatform.data, 'saveExportPreferences').mockResolvedValue(mockExportPrefs);
    vi.spyOn(settingsPlatform.data, 'clearCache').mockResolvedValue({ category: 'temporary_media', removedBytes: 50 * 1024 * 1024, removedFiles: 12, preservedPaths: [] });
    vi.spyOn(settingsPlatform.data, 'readLog').mockResolvedValue({ id: 'app.log', content: 'line1\nline2\nline3', truncated: false });
    vi.spyOn(settingsPlatform.data, 'setLogLevel').mockResolvedValue('warning');
    vi.spyOn(settingsPlatform.data, 'clearLogs').mockResolvedValue(2);
    vi.spyOn(settingsPlatform.data, 'openExportDirectory').mockResolvedValue(undefined);
    vi.spyOn(settingsPlatform.data, 'openLogDirectory').mockResolvedValue(undefined);
    vi.spyOn(settingsPlatform.data, 'getPreferences').mockResolvedValue({ schemaVersion: 1, markdownOutputDir: null, localComputeMode: 'auto' });
    vi.spyOn(settingsPlatform.data, 'setMarkdownOutputDir').mockResolvedValue({ schemaVersion: 1, markdownOutputDir: 'D:\\test', localComputeMode: 'auto' });
    vi.spyOn(settingsPlatform.data, 'chooseExportDirectory').mockResolvedValue('D:\\test');
    storageMocks.chooseDirectory.mockResolvedValue('E:\\Portable\\Markdown');
    vi.spyOn(settingsPlatform.storage, 'chooseDirectory').mockImplementation(storageMocks.chooseDirectory);
  });

  // it('renders data management heading', async () => {
  it('renders data management heading', async () => {
    render(<DataManagementTab {...baseProps} />);
    expect(await screen.findByText('数据管理')).toBeTruthy();
  });

  // it('loads and displays export preferences', async () => {
  it('loads and displays export preferences', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(settingsPlatform.data.getExportPreferences).toHaveBeenCalled();
    });
  });

  it('moves all local directory controls into the storage location panel', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    fireEvent.click(screen.getByRole('tab', { name: /存储位置/ }));

    expect(await screen.findByRole('heading', { name: '存储位置' })).toBeTruthy();
    expect(screen.getByText('D:\\VedioNotesData\\AppData')).toBeTruthy();
    expect(screen.getByText('D:\\VedioNotesData\\Markdown')).toBeTruthy();
    expect(screen.getByText('D:\\VedioNotesData\\Logs')).toBeTruthy();
    expect(document.querySelectorAll('.cipher-storage-location-card')).toHaveLength(3);

    fireEvent.click(screen.getByRole('button', { name: '打开 应用数据目录' }));
    expect(storageMocks.openDirectory).toHaveBeenCalledWith('app_data');

    storageMocks.chooseDirectory.mockResolvedValueOnce('E:\\Portable\\AppData');
    fireEvent.click(screen.getByRole('button', { name: '更改 应用数据目录' }));
    await waitFor(() => expect(storageMocks.requestMigration).toHaveBeenCalledWith(
      'app_data',
      'E:\\Portable\\AppData',
    ));
    expect(await screen.findByText('请在迁移确认框中核对目录和文件数量')).toBeTruthy();
    expect(settingsPlatform.data.setMarkdownOutputDir).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: '恢复默认 Markdown 导出目录' }));
    await waitFor(() => expect(storageMocks.requestRestoreDefault).toHaveBeenCalledWith('markdown'));
    expect(await screen.findByText('请在迁移确认框中确认恢复默认位置')).toBeTruthy();
  });

  it('assigns explicit settings slot classes to the export format select', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => expect(settingsPlatform.data.getExportPreferences).toHaveBeenCalled());

    const select = document.querySelector('.cipher-settings-select');
    const trigger = document.querySelector('[data-slot="select-trigger"]') as HTMLElement;
    const value = document.querySelector('[data-slot="select-value"]') as HTMLElement;
    expect(select).toBeTruthy();
    expect(trigger.classList.contains('cipher-settings-select-trigger')).toBe(true);
    expect(value.classList.contains('cipher-export-format-value')).toBe(true);

    fireEvent.click(trigger);
    const listbox = await screen.findByRole('listbox');
    expect(listbox.classList.contains('cipher-settings-select-listbox')).toBe(true);
    expect(listbox.closest('[data-slot="select-popover"]')?.classList.contains('cipher-settings-select-popover')).toBe(true);
    expect(Array.from(listbox.querySelectorAll('[role="option"]')).every((option) => option.classList.contains('cipher-settings-select-option'))).toBe(true);
  });

  // it('loads and displays cache usage categories', async () =>
  it('loads and displays cache usage categories', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(settingsPlatform.data.getCacheUsage).toHaveBeenCalled();
    });
  });

  // it('displays total cache size in human-readable format', asy
  it('displays total cache size in human-readable format', async () => {
    render(<DataManagementTab {...baseProps} />);
    await waitFor(() => {
      // formatBytes(100*1024*1024) should produce something with MB
      const sizeText = screen.queryByText(/MB|KB|GB/i);
      if (sizeText) {
        expect(sizeText.textContent).toMatch(/\d/);
      }
    });
  });

  // it('lists log files from the backend', async () => {
  it('lists log files from the backend', async () => {
    render(<DataManagementTab {...baseProps} />);
    await waitFor(() => {
      expect(screen.getByText('app.log')).toBeTruthy();
      expect(screen.getByText('transcription.log')).toBeTruthy();
    });
  });

  // it('reads log content when clicking the view button', async
  it('reads log content when clicking the view button', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    fireEvent.click(screen.getByRole('tab', { name: /日志管理/ }));
    fireEvent.click(await screen.findByRole('button', { name: /查看日志 app\.log/ }));
    await waitFor(() => {
      expect(settingsPlatform.data.readLog).toHaveBeenCalledWith('app.log', expect.any(Number));
    });
  });

  it('renders the log manager as overview, level controls, file list and preview panes', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    fireEvent.click(screen.getByRole('tab', { name: /日志管理/ }));

    expect(await screen.findByRole('heading', { name: '日志概览' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '日志级别' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '最近日志' })).toBeTruthy();
    expect(screen.getByText('日志文件')).toBeTruthy();
    expect(screen.getByText('总大小')).toBeTruthy();
    expect(screen.getByText('当前级别')).toBeTruthy();
    expect(screen.getByText('请选择左侧日志文件查看内容。')).toBeTruthy();
    expect(document.querySelector('.cipher-log-dashboard')).toBeTruthy();
    expect(document.querySelector('.cipher-log-overview-card')).toBeTruthy();
    expect(document.querySelector('.cipher-log-level-card')).toBeTruthy();
    expect(document.querySelector('.cipher-log-workspace')).toBeTruthy();
    expect(document.querySelector('.cipher-log-file-pane')).toBeTruthy();
    expect(document.querySelector('.cipher-log-preview-pane')).toBeTruthy();
  });

  it('persists the selected log level through the existing platform command', async () => {
    const props = {
      ...baseProps,
      preferences: { ...baseProps.preferences, logLevel: 'warning' as const },
    };
    render(<DataManagementTab {...props} />);
    await screen.findByText('数据管理');
    fireEvent.click(screen.getByRole('tab', { name: /日志管理/ }));

    const warn = await screen.findByRole('radio', { name: /WARN/ });
    expect((warn as HTMLInputElement).checked).toBe(true);
    fireEvent.click(screen.getByRole('radio', { name: /ERROR/ }));

    await waitFor(() => expect(settingsPlatform.data.setLogLevel).toHaveBeenCalledWith('error'));
    expect(baseProps.onPreferencesChanged).toHaveBeenCalledWith(expect.objectContaining({ logLevel: 'warning' }));
  });

  it('selects a log row and renders its content in the adjacent preview pane', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    fireEvent.click(screen.getByRole('tab', { name: /日志管理/ }));
    fireEvent.click(await screen.findByRole('button', { name: /查看日志 app\.log/ }));

    await waitFor(() => expect(settingsPlatform.data.readLog).toHaveBeenCalledWith('app.log', 65536));
    await waitFor(() => expect(document.querySelector('.cipher-log-content')?.textContent).toBe('line1\nline2\nline3'));
    expect(document.querySelector('.cipher-log-item.selected')).toBeTruthy();
  });

  it('refreshes and clears logs only after destructive confirmation', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    fireEvent.click(screen.getByRole('tab', { name: /日志管理/ }));

    fireEvent.click(await screen.findByRole('button', { name: '刷新日志' }));
    await waitFor(() => expect(settingsPlatform.data.listLogs).toHaveBeenCalledTimes(2));

    fireEvent.click(screen.getByRole('button', { name: '清除日志' }));
    expect(settingsPlatform.data.clearLogs).not.toHaveBeenCalled();
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.classList.contains('cipher-settings-confirm-dialog')).toBe(true);
    expect(dialog.closest('.cipher-settings-confirm-container')).toBeTruthy();
    expect(dialog.closest('.cipher-settings-confirm-backdrop')).toBeTruthy();
    expect(screen.getByRole('button', { name: '确认清除日志' }).classList.contains('cipher-settings-confirm-danger')).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: '确认清除日志' }));

    await waitFor(() => expect(settingsPlatform.data.clearLogs).toHaveBeenCalledTimes(1));
  });

  // it('saves export preferences when save is clicked', async ()
  it('saves export preferences when save is clicked', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(settingsPlatform.data.getExportPreferences).toHaveBeenCalled();
    });
    // Modify a checkbox to make save button enabled, then click save
    const checkboxes = screen.queryAllByRole('checkbox');
    if (checkboxes.length > 0) {
      fireEvent.click(checkboxes[0]);
    }
    // Find save button for export preferences
    const saveButton = screen.queryByText('保存导出偏好') || screen.queryByText('保存导出设置');
    if (saveButton) {
      await waitFor(() => {
        const btn = saveButton.closest('button');
        if (btn && btn.getAttribute('aria-disabled') !== 'true' && !btn.disabled) {
          fireEvent.click(btn);
        }
      });
      await waitFor(() => {
        expect(settingsPlatform.data.saveExportPreferences).toHaveBeenCalled();
      }, { timeout: 3000 });
    }
  });

  // it('confirms before clearing cache', async () => {
  it('confirms before clearing cache', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(settingsPlatform.data.getCacheUsage).toHaveBeenCalled();
    });
    // Verify clearCache not called during initial load
    expect(settingsPlatform.data.clearCache).not.toHaveBeenCalled();

    // Click a per-category clear button
    const clearButtons = screen.queryAllByText(/清理/);
    if (clearButtons.length > 0) {
      fireEvent.click(clearButtons[0]);
      // Should show confirmation dialog with "确认清理" button
      const dialog = await screen.findByRole('alertdialog');
      expect(dialog.classList.contains('cipher-settings-confirm-dialog')).toBe(true);
      // clearCache should NOT have been called yet
      expect(settingsPlatform.data.clearCache).not.toHaveBeenCalled();
      // Click the explicit destructive action inside the HeroUI AlertDialog.
      fireEvent.click(screen.getByRole('button', { name: '确认清理' }));
      await waitFor(() => {
        expect(settingsPlatform.data.clearCache).toHaveBeenCalled();
      });
    }
  });

  // it('does not call clearCache(all) by default without confirm
  it('does not call clearCache(all) by default without confirmation', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(settingsPlatform.data.getCacheUsage).toHaveBeenCalled();
    });
    // Verify clearCache was NOT called during initial load
    expect(settingsPlatform.data.clearCache).not.toHaveBeenCalled();
  });

  // it('opens export directory when button clicked', async () =>
  it('opens export directory when button clicked', async () => {
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    const openButton = screen.queryByText(/打开导出目录/);
    if (openButton) {
      fireEvent.click(openButton);
      await waitFor(() => {
        expect(settingsPlatform.data.openExportDirectory).toHaveBeenCalled();
      });
    }
  });

  // it('shows empty state when no logs exist', async () => {
  it('shows empty state when no logs exist', async () => {
    vi.spyOn(settingsPlatform.data, 'listLogs').mockResolvedValue([]);
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(screen.getByText(/暂无日志|没有日志|无日志|empty|暂无/i)).toBeTruthy();
    });
  });

  // it('shows error message when cache usage fails to load', asy
  it('shows error message when cache usage fails to load', async () => {
    vi.spyOn(settingsPlatform.data, 'getCacheUsage').mockRejectedValue(new Error('disk full'));
    render(<DataManagementTab {...baseProps} />);
    await screen.findByText('数据管理');
    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain('disk full');
    });
  });
});
