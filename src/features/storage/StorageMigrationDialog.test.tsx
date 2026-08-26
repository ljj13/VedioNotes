import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const platform = vi.hoisted(() => ({
  planStorageMigration: vi.fn(),
  executeStorageMigration: vi.fn(),
  cancelStorageMigration: vi.fn(),
  getStorageLayout: vi.fn(),
  getLegacyStorageMigration: vi.fn(),
  onStorageMigrationProgress: vi.fn(),
  openAppDataDirectory: vi.fn(),
  openExportDirectory: vi.fn(),
  openLogDirectory: vi.fn(),
}));

vi.mock('../../platform/settings', () => ({
  settingsPlatform: {
    storage: {
      planStorageMigration: platform.planStorageMigration,
      executeStorageMigration: platform.executeStorageMigration,
      cancelStorageMigration: platform.cancelStorageMigration,
      getStorageLayout: platform.getStorageLayout,
      getLegacyStorageMigration: platform.getLegacyStorageMigration,
      onStorageMigrationProgress: platform.onStorageMigrationProgress,
    },
    about: {
      openAppDataDirectory: platform.openAppDataDirectory,
      openExportDirectory: platform.openExportDirectory,
      openLogDirectory: platform.openLogDirectory,
    },
  },
}));

import { StorageProvider, useStorage } from './storageContext';
import type { StorageLayoutSnapshot, StorageMigrationProgress } from '../../lib/types';

const layout: StorageLayoutSnapshot = {
  schemaVersion: 1,
  revision: 1,
  status: 'ready',
  legacyMigrationAvailable: false,
  paths: { appDataDir: 'D:\\Data', markdownDir: 'D:\\Markdown', logDir: 'D:\\Logs' },
  defaults: {
    appDataDir: 'D:\\Default\\AppData',
    markdownDir: 'D:\\Default\\Markdown',
    logDir: 'D:\\Default\\Logs',
  },
};

function Harness() {
  const storage = useStorage();
  return (
    <button onClick={() => void storage.requestMigration('logs', 'E:\\Logs')}>
      更改位置
    </button>
  );
}

describe('StorageMigrationDialog', () => {
  let progressListener: ((progress: StorageMigrationProgress) => void) | undefined;

  beforeEach(() => {
    vi.clearAllMocks();
    progressListener = undefined;
    platform.onStorageMigrationProgress.mockImplementation(async callback => {
      progressListener = callback;
      return vi.fn();
    });
    platform.planStorageMigration.mockResolvedValue({
      migrationId: 'migration-1',
      category: 'logs',
      sourceDisplay: 'C:\\Legacy\\AppData; D:\\Legacy\\Markdown; C:\\Legacy\\Logs',
      targetDisplay: 'E:\\Logs',
      fileCount: 3,
      totalBytes: 30,
      availableBytes: 1000,
      expiresAt: '2026-08-25T12:00:00Z',
      layoutRevision: 1,
    });
    platform.executeStorageMigration.mockImplementation(async () => new Promise(() => {}));
  });

  it('does not execute until the returned plan is explicitly confirmed', async () => {
    const user = userEvent.setup();
    render(<StorageProvider initialLayout={layout}><Harness /></StorageProvider>);
    await user.click(screen.getByRole('button', { name: '更改位置' }));
    expect(platform.planStorageMigration).toHaveBeenCalledWith('logs', 'E:\\Logs');
    expect(platform.executeStorageMigration).not.toHaveBeenCalled();
    await user.click(await screen.findByRole('button', { name: '确认迁移' }));
    expect(platform.executeStorageMigration).toHaveBeenCalledWith('migration-1');
  });

  it('presents the migration plan as a readable hierarchy instead of a raw path string', async () => {
    const user = userEvent.setup();
    render(<StorageProvider initialLayout={layout}><Harness /></StorageProvider>);

    await user.click(screen.getByRole('button', { name: '更改位置' }));

    expect(await screen.findByRole('heading', { name: '确认迁移数据目录' })).toBeTruthy();
    expect(screen.getByText('迁移前请确认以下位置')).toBeTruthy();

    const sourceList = screen.getByRole('list', { name: '待迁移的源目录' });
    expect(within(sourceList).getAllByRole('listitem')).toHaveLength(3);
    expect(within(sourceList).getByText('C:\\Legacy\\AppData')).toBeTruthy();
    expect(within(sourceList).getByText('D:\\Legacy\\Markdown')).toBeTruthy();
    expect(within(sourceList).getByText('C:\\Legacy\\Logs')).toBeTruthy();
    expect(screen.getByText('E:\\Logs')).toBeTruthy();
    expect(screen.getByText(/迁移成功后应用会自动重启/)).toBeTruthy();
  });

  it('allows cancellation only during a cancellable copying event', async () => {
    const user = userEvent.setup();
    render(<StorageProvider initialLayout={layout}><Harness /></StorageProvider>);
    await user.click(screen.getByRole('button', { name: '更改位置' }));
    await user.click(await screen.findByRole('button', { name: '确认迁移' }));
    await waitFor(() => expect(progressListener).toBeTypeOf('function'));
    progressListener?.({
      migrationId: 'migration-1', category: 'logs', stage: 'copying',
      processedFiles: 1, totalFiles: 3, processedBytes: 10, totalBytes: 30, cancellable: true,
    });
    expect((await screen.findByRole('button', { name: '取消迁移' }) as HTMLButtonElement).disabled).toBe(false);
    progressListener?.({
      migrationId: 'migration-1', category: 'logs', stage: 'verifying',
      processedFiles: 3, totalFiles: 3, processedBytes: 30, totalBytes: 30, cancellable: false,
    });
    await waitFor(() => expect(screen.queryByRole('button', { name: '取消迁移' })).toBeNull());
  });
});
