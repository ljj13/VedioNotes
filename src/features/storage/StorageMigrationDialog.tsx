import { AlertDialog, Button, ProgressBar } from '@heroui/react';
import type { StorageMigrationPlan, StorageMigrationProgress } from '../../lib/types';
import type { StorageUiState } from './storageContext';

interface StorageMigrationDialogProps {
  state: StorageUiState;
  onConfirm: () => void;
  onDismiss: () => void;
  onCancelMigration: () => void;
}

function percent(progress: StorageMigrationProgress): number {
  if (progress.totalBytes > 0) {
    return Math.min(100, Math.round((progress.processedBytes / progress.totalBytes) * 100));
  }
  if (progress.totalFiles > 0) {
    return Math.min(100, Math.round((progress.processedFiles / progress.totalFiles) * 100));
  }
  return 0;
}

function sourceDirectories(sourceDisplay: string): string[] {
  return sourceDisplay
    .split(/;\s+/)
    .map(path => path.trim())
    .filter(Boolean);
}

function PlanSummary({ plan }: { plan: StorageMigrationPlan }) {
  const sources = sourceDirectories(plan.sourceDisplay);

  return (
    <div className="storage-migration-plan">
      <section className="storage-migration-location storage-migration-location--source">
        <div className="storage-migration-location-heading">
          <span className="storage-migration-step" aria-hidden="true">1</span>
          <div>
            <h3>当前数据位置</h3>
            <p>这些目录中的数据将被安全复制并校验。</p>
          </div>
        </div>
        <ul className="storage-migration-source-list" aria-label="待迁移的源目录">
          {sources.map(path => (
            <li key={path}>
              <code title={path}>{path}</code>
            </li>
          ))}
        </ul>
      </section>

      <section className="storage-migration-location storage-migration-location--target">
        <div className="storage-migration-location-heading">
          <span className="storage-migration-step storage-migration-step--target" aria-hidden="true">2</span>
          <div>
            <h3>新的数据根目录</h3>
            <p>校验通过后，应用将从这里读取数据。</p>
          </div>
        </div>
        <code className="storage-migration-target-path" title={plan.targetDisplay}>{plan.targetDisplay}</code>
      </section>

      <aside className="storage-migration-impact" aria-label="迁移说明">
        <strong>迁移说明</strong>
        <p>
          共 {plan.fileCount} 个文件。迁移成功后应用会自动重启；验证新目录可用后，旧目录将自动删除。
        </p>
      </aside>
    </div>
  );
}

function dialogCopy(status: StorageUiState['status']): { title: string; description: string } {
  if (status === 'confirming') {
    return { title: '确认迁移数据目录', description: '迁移前请确认以下位置' };
  }
  if (status === 'executing') {
    return { title: '正在迁移数据', description: '请保持应用运行，复制完成后将继续校验' };
  }
  if (status === 'restart_required') {
    return { title: '正在重启并验证', description: '目录已经切换，正在确认新位置可以正常使用' };
  }
  return { title: '目录迁移未完成', description: '旧目录仍然保留，请根据提示处理后重试' };
}

export function StorageMigrationDialog({
  state,
  onConfirm,
  onDismiss,
  onCancelMigration,
}: StorageMigrationDialogProps) {
  if (state.status === 'idle' || state.status === 'planning') return null;
  const locked = state.status === 'executing' || state.status === 'restart_required';
  const copy = dialogCopy(state.status);
  return (
    <AlertDialog
      isOpen
      onOpenChange={open => {
        if (!open && !locked) onDismiss();
      }}
    >
      <AlertDialog.Backdrop>
        <AlertDialog.Container>
          <AlertDialog.Dialog className="storage-migration-dialog">
            {!locked && <AlertDialog.CloseTrigger className="storage-migration-close" />}
            <AlertDialog.Header className="storage-migration-dialog-header">
              <AlertDialog.Icon
                className="storage-migration-dialog-icon"
                status={state.status === 'error' ? 'danger' : 'warning'}
              />
              <div className="storage-migration-dialog-heading-copy">
                <AlertDialog.Heading>{copy.title}</AlertDialog.Heading>
                <p>{copy.description}</p>
              </div>
            </AlertDialog.Header>
            <AlertDialog.Body className="storage-migration-dialog-body">
              {state.status === 'confirming' && <PlanSummary plan={state.plan} />}
              {state.status === 'executing' && (
                <div className="storage-migration-progress" aria-live="polite">
                  <PlanSummary plan={state.plan} />
                  <ProgressBar value={percent(state.progress)} valueLabel={`${percent(state.progress)}%`}>
                    <ProgressBar.Output />
                    <ProgressBar.Track><ProgressBar.Fill /></ProgressBar.Track>
                  </ProgressBar>
                  <p>{state.progress.stage === 'copying' ? '正在复制文件…' : state.progress.stage === 'verifying' ? '正在校验文件和数据库…' : '正在切换数据目录…'}</p>
                </div>
              )}
              {state.status === 'restart_required' && (
                <p className="storage-migration-state-message">
                  目录已切换。应用正在重启，验证通过后会自动删除旧目录。
                </p>
              )}
              {state.status === 'error' && (
                <div className="storage-migration-error" role="alert">
                  <strong>{state.message}</strong>
                  <p>{state.recovery}</p>
                </div>
              )}
            </AlertDialog.Body>
            <AlertDialog.Footer className="storage-migration-dialog-footer">
              {state.status === 'confirming' && (
                <>
                  <Button className="storage-migration-dismiss-button" variant="outline" onPress={onDismiss}>
                    暂不迁移
                  </Button>
                  <Button className="storage-migration-confirm-button" variant="primary" onPress={onConfirm}>
                    确认迁移
                  </Button>
                </>
              )}
              {state.status === 'executing' && state.progress.cancellable && (
                <Button className="storage-migration-danger-button" variant="danger" onPress={onCancelMigration}>
                  取消迁移
                </Button>
              )}
              {state.status === 'error' && (
                <Button className="storage-migration-confirm-button" variant="primary" onPress={onDismiss}>
                  关闭
                </Button>
              )}
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  );
}
