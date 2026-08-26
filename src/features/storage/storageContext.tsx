import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useState,
  type ReactNode,
} from 'react';
import { settingsPlatform } from '../../platform/settings';
import type {
  AppError,
  StorageCategory,
  StorageLayoutSnapshot,
  StorageMigrationPlan,
  StorageMigrationProgress,
} from '../../lib/types';
import { StorageMigrationDialog } from './StorageMigrationDialog';

export type StorageUiState =
  | { status: 'idle' }
  | { status: 'planning'; category: StorageCategory }
  | { status: 'confirming'; plan: StorageMigrationPlan }
  | { status: 'executing'; plan: StorageMigrationPlan; progress: StorageMigrationProgress }
  | { status: 'restart_required'; plan: StorageMigrationPlan }
  | { status: 'error'; message: string; recovery: string };

type StorageUiAction =
  | { type: 'idle' }
  | { type: 'planning'; category: StorageCategory }
  | { type: 'confirming'; plan: StorageMigrationPlan }
  | { type: 'progress'; plan: StorageMigrationPlan; progress: StorageMigrationProgress }
  | { type: 'restart'; plan: StorageMigrationPlan }
  | { type: 'error'; message: string; recovery: string };

function reducer(_state: StorageUiState, action: StorageUiAction): StorageUiState {
  switch (action.type) {
    case 'idle': return { status: 'idle' };
    case 'planning': return { status: 'planning', category: action.category };
    case 'confirming': return { status: 'confirming', plan: action.plan };
    case 'progress': return { status: 'executing', plan: action.plan, progress: action.progress };
    case 'restart': return { status: 'restart_required', plan: action.plan };
    case 'error': return { status: 'error', message: action.message, recovery: action.recovery };
  }
}

export interface StorageContextValue {
  layout: StorageLayoutSnapshot;
  uiState: StorageUiState;
  refreshLayout: () => Promise<StorageLayoutSnapshot>;
  requestMigration: (category: StorageCategory, target: string) => Promise<void>;
  requestRestoreDefault: (category: Exclude<StorageCategory, 'all_legacy'>) => Promise<void>;
  requestLegacyMigration: () => Promise<void>;
  openDirectory: (category: Exclude<StorageCategory, 'all_legacy'>) => Promise<void>;
  dismissMigration: () => void;
}

const StorageContext = createContext<StorageContextValue | null>(null);

function asAppError(error: unknown): Pick<AppError, 'message' | 'recovery'> {
  if (error && typeof error === 'object') {
    const candidate = error as Partial<AppError>;
    if (typeof candidate.message === 'string') {
      return {
        message: candidate.message,
        recovery: typeof candidate.recovery === 'string' ? candidate.recovery : '请重试。',
      };
    }
  }
  return { message: '目录迁移未完成。', recovery: '源目录保持不变，请重新选择后重试。' };
}

function initialProgress(plan: StorageMigrationPlan): StorageMigrationProgress {
  return {
    migrationId: plan.migrationId,
    category: plan.category,
    stage: 'copying',
    processedFiles: 0,
    totalFiles: plan.fileCount,
    processedBytes: 0,
    totalBytes: plan.totalBytes,
    cancellable: true,
  };
}

export function StorageProvider({
  initialLayout,
  children,
}: {
  initialLayout: StorageLayoutSnapshot;
  children: ReactNode;
}) {
  const [layout, setLayout] = useState(initialLayout);
  const [uiState, dispatch] = useReducer(reducer, { status: 'idle' });

  const refreshLayout = useCallback(async () => {
    const next = await settingsPlatform.storage.getStorageLayout();
    setLayout(next);
    return next;
  }, []);

  const requestMigration = useCallback(async (category: StorageCategory, target: string) => {
    dispatch({ type: 'planning', category });
    try {
      const plan = await settingsPlatform.storage.planStorageMigration(category, target);
      dispatch({ type: 'confirming', plan });
    } catch (error) {
      dispatch({ type: 'error', ...asAppError(error) });
    }
  }, []);

  const requestRestoreDefault = useCallback(async (
    category: Exclude<StorageCategory, 'all_legacy'>,
  ) => {
    const target = category === 'app_data'
      ? layout.defaults.appDataDir
      : category === 'markdown'
        ? layout.defaults.markdownDir
        : layout.defaults.logDir;
    await requestMigration(category, target);
  }, [layout.defaults, requestMigration]);

  const requestLegacyMigration = useCallback(async () => {
    dispatch({ type: 'planning', category: 'all_legacy' });
    try {
      const plan = await settingsPlatform.storage.getLegacyStorageMigration();
      if (plan) dispatch({ type: 'confirming', plan });
      else dispatch({ type: 'idle' });
    } catch (error) {
      dispatch({ type: 'error', ...asAppError(error) });
    }
  }, []);

  const openDirectory = useCallback(async (
    category: Exclude<StorageCategory, 'all_legacy'>,
  ) => {
    if (category === 'app_data') await settingsPlatform.about.openAppDataDirectory();
    else if (category === 'markdown') await settingsPlatform.about.openExportDirectory();
    else await settingsPlatform.about.openLogDirectory();
  }, []);

  const confirm = useCallback(() => {
    if (uiState.status !== 'confirming') return;
    const plan = uiState.plan;
    dispatch({ type: 'progress', plan, progress: initialProgress(plan) });
    void settingsPlatform.storage.executeStorageMigration(plan.migrationId)
      .then(() => dispatch({ type: 'restart', plan }))
      .catch(error => dispatch({ type: 'error', ...asAppError(error) }));
  }, [uiState]);

  const cancel = useCallback(() => {
    void settingsPlatform.storage.cancelStorageMigration().catch(error => {
      dispatch({ type: 'error', ...asAppError(error) });
    });
  }, []);

  useEffect(() => {
    let active = true;
    let cleanup: (() => void) | undefined;
    void settingsPlatform.storage.onStorageMigrationProgress(progress => {
      if (!active) return;
      if (uiState.status !== 'executing' || uiState.plan.migrationId !== progress.migrationId) return;
      if (progress.stage === 'restart_required') dispatch({ type: 'restart', plan: uiState.plan });
      else dispatch({ type: 'progress', plan: uiState.plan, progress });
    }).then(unlisten => {
      if (active) cleanup = unlisten;
      else unlisten();
    });
    return () => { active = false; cleanup?.(); };
  }, [uiState]);

  const value = useMemo<StorageContextValue>(() => ({
    layout,
    uiState,
    refreshLayout,
    requestMigration,
    requestRestoreDefault,
    requestLegacyMigration,
    openDirectory,
    dismissMigration: () => dispatch({ type: 'idle' }),
  }), [layout, uiState, refreshLayout, requestMigration, requestRestoreDefault, requestLegacyMigration, openDirectory]);

  return (
    <StorageContext.Provider value={value}>
      {children}
      <StorageMigrationDialog
        state={uiState}
        onConfirm={confirm}
        onDismiss={() => dispatch({ type: 'idle' })}
        onCancelMigration={cancel}
      />
    </StorageContext.Provider>
  );
}

export function useStorage(): StorageContextValue {
  const context = useContext(StorageContext);
  if (!context) throw new Error('useStorage must be used inside StorageProvider');
  return context;
}
