import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({ open: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: mocks.open }));
vi.mock('../../lib/bridge', () => ({
  getStorageLayout: vi.fn(),
  initializeStorageLayout: vi.fn(),
  getLegacyStorageMigration: vi.fn(),
  planStorageMigration: vi.fn(),
  executeStorageMigration: vi.fn(),
  cancelStorageMigration: vi.fn(),
  getStorageMigrationStatus: vi.fn(),
  onStorageMigrationProgress: vi.fn(),
}));

import { storagePlatform } from './storage';

describe('storagePlatform directory chooser', () => {
  beforeEach(() => vi.clearAllMocks());

  it('returns one selected directory', async () => {
    mocks.open.mockResolvedValue('D:\\VedioNotesData');
    await expect(storagePlatform.chooseDirectory()).resolves.toBe('D:\\VedioNotesData');
    expect(mocks.open).toHaveBeenCalledWith({ directory: true, multiple: false });
  });

  it('normalizes cancellation and unexpected arrays to null', async () => {
    mocks.open.mockResolvedValueOnce(null).mockResolvedValueOnce(['D:\\one']);
    await expect(storagePlatform.chooseDirectory()).resolves.toBeNull();
    await expect(storagePlatform.chooseDirectory()).resolves.toBeNull();
  });
});
