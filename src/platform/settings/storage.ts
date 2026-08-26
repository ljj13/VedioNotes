import { open as openDirectoryDialog } from '@tauri-apps/plugin-dialog';
import {
  cancelStorageMigration,
  executeStorageMigration,
  getLegacyStorageMigration,
  getStorageLayout,
  getStorageMigrationStatus,
  initializeStorageLayout,
  onStorageMigrationProgress,
  planStorageMigration,
} from '../../lib/bridge';

async function chooseDirectory(): Promise<string | null> {
  const selected = await openDirectoryDialog({ directory: true, multiple: false });
  if (!selected || Array.isArray(selected)) return null;
  return selected as string;
}

export const storagePlatform = {
  getStorageLayout,
  initializeStorageLayout,
  getLegacyStorageMigration,
  planStorageMigration,
  executeStorageMigration,
  cancelStorageMigration,
  getStorageMigrationStatus,
  onStorageMigrationProgress,
  chooseDirectory,
} as const;
