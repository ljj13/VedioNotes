import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
  unlisten: vi.fn(),
  eventCallback: undefined as undefined | ((event: { payload: unknown }) => void),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: mocks.invoke }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: mocks.listen.mockImplementation(async (_name: string, callback: typeof mocks.eventCallback) => {
    mocks.eventCallback = callback;
    return mocks.unlisten;
  }),
}));

import {
  cancelStorageMigration,
  executeStorageMigration,
  getLegacyStorageMigration,
  getStorageLayout,
  getStorageMigrationStatus,
  initializeStorageLayout,
  onStorageMigrationProgress,
  planStorageMigration,
} from './bridge';

describe('storage bridge', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.eventCallback = undefined;
  });

  it('maps every storage command to its exact Rust command name', async () => {
    await getStorageLayout();
    await initializeStorageLayout('D:\\VedioNotesData');
    await getLegacyStorageMigration();
    await planStorageMigration('logs', 'E:\\VedioNotesLogs');
    await cancelStorageMigration();
    await getStorageMigrationStatus();
    expect(mocks.invoke.mock.calls).toEqual([
      ['get_storage_layout'],
      ['initialize_storage_layout', { root: 'D:\\VedioNotesData' }],
      ['get_legacy_storage_migration'],
      ['plan_storage_migration', { category: 'logs', targetDir: 'E:\\VedioNotesLogs' }],
      ['cancel_storage_migration'],
      ['get_storage_migration_status'],
    ]);
  });

  it('uses only a one-time migration id when executing', async () => {
    await executeStorageMigration('migration-7');
    expect(mocks.invoke).toHaveBeenCalledWith('execute_storage_migration', {
      migrationId: 'migration-7',
    });
    expect(JSON.stringify(mocks.invoke.mock.calls)).not.toContain('confirmed');
  });

  it('subscribes to the redacted progress event and returns cleanup', async () => {
    const callback = vi.fn();
    const unlisten = await onStorageMigrationProgress(callback);
    expect(mocks.listen).toHaveBeenCalledWith(
      'storage-migration://progress',
      expect.any(Function),
    );
    mocks.eventCallback?.({
      payload: {
        migrationId: 'm1',
        category: 'logs',
        stage: 'copying',
        processedFiles: 1,
        totalFiles: 3,
        processedBytes: 10,
        totalBytes: 30,
        cancellable: true,
      },
    });
    expect(callback).toHaveBeenCalledWith(
      expect.not.objectContaining({ path: expect.anything(), fileName: expect.anything() }),
    );
    expect(unlisten).toBe(mocks.unlisten);
  });
});
