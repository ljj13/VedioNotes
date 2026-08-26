import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { settingsPlatform } from '../../platform/settings';
import type { StorageLayoutSnapshot } from '../../lib/types';
import { StorageRoot } from './StorageRoot';

vi.mock('@tauri-apps/api', () => ({}));

const readyLayout: StorageLayoutSnapshot = {
  schemaVersion: 1,
  revision: 1,
  status: 'ready',
  legacyMigrationAvailable: false,
  paths: {
    appDataDir: 'D:\\VedioNotesData\\AppData',
    markdownDir: 'D:\\VedioNotesData\\Markdown',
    logDir: 'D:\\VedioNotesData\\Logs',
  },
  defaults: {
    appDataDir: 'D:\\VedioNotesData\\AppData',
    markdownDir: 'D:\\VedioNotesData\\Markdown',
    logDir: 'D:\\VedioNotesData\\Logs',
  },
};

describe('StorageRoot', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.spyOn(settingsPlatform.storage, 'onStorageMigrationProgress').mockResolvedValue(vi.fn());
  });

  it('does not mount the application before storage bootstrap finishes', async () => {
    let resolveLayout!: (layout: StorageLayoutSnapshot) => void;
    vi.spyOn(settingsPlatform.storage, 'getStorageLayout').mockReturnValue(
      new Promise(resolve => { resolveLayout = resolve; }),
    );

    render(<StorageRoot><div>应用主体</div></StorageRoot>);
    expect(screen.queryByText('应用主体')).toBeNull();
    expect(screen.getByRole('status').textContent).toContain('正在确认本地存储位置');

    resolveLayout(readyLayout);
    expect(await screen.findByText('应用主体')).toBeTruthy();
  });

  it('requires an explicit directory choice before initializing storage', async () => {
    vi.spyOn(settingsPlatform.storage, 'getStorageLayout').mockResolvedValue({
      ...readyLayout,
      revision: 0,
      status: 'storage_setup_required',
    });
    vi.spyOn(settingsPlatform.storage, 'chooseDirectory').mockResolvedValue('E:\\VedioNotes');
    const initialize = vi.spyOn(settingsPlatform.storage, 'initializeStorageLayout').mockResolvedValue(undefined);

    render(<StorageRoot><div>应用主体</div></StorageRoot>);
    expect(await screen.findByRole('heading', { name: '选择数据存放位置' })).toBeTruthy();
    expect(screen.queryByText('应用主体')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '选择存储根目录' }));
    expect(await screen.findByText('E:\\VedioNotes\\VedioNotesData')).toBeTruthy();
    expect(initialize).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: '确认并重新启动' }));
    await waitFor(() => expect(initialize).toHaveBeenCalledWith('E:\\VedioNotes\\VedioNotesData'));
  });

  it('renders legacy data immediately and asks for migration confirmation once', async () => {
    vi.spyOn(settingsPlatform.storage, 'getStorageLayout').mockResolvedValue({
      ...readyLayout,
      revision: 0,
      status: 'legacy_migration_available',
      legacyMigrationAvailable: true,
    });
    vi.spyOn(settingsPlatform.storage, 'getLegacyStorageMigration').mockResolvedValue({
      migrationId: 'legacy-once',
      category: 'all_legacy',
      sourceDisplay: '旧版目录',
      targetDisplay: 'D:\\VedioNotesData',
      fileCount: 4,
      totalBytes: 1024,
      availableBytes: 4096,
      expiresAt: '2099-01-01T00:00:00Z',
      layoutRevision: 0,
    });

    render(<StorageRoot><div>应用主体</div></StorageRoot>);
    expect(await screen.findByText('应用主体')).toBeTruthy();
    expect(await screen.findByRole('alertdialog')).toBeTruthy();
    expect(settingsPlatform.storage.getLegacyStorageMigration).toHaveBeenCalledTimes(1);
  });
});
