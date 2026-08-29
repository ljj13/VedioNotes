import type { ReactNode } from 'react';
import { AlertDialog, Button } from '@heroui/react';
import './settings-confirm-dialog.css';

export interface SettingsConfirmDialogProps {
  isOpen: boolean;
  title: string;
  description: ReactNode;
  confirmLabel: string;
  cancelLabel?: string;
  tone?: 'danger' | 'warning';
  isPending?: boolean;
  onOpenChange: (open: boolean) => void;
  onConfirm: () => void | Promise<void>;
}

export default function SettingsConfirmDialog({
  isOpen,
  title,
  description,
  confirmLabel,
  cancelLabel = '取消',
  tone = 'danger',
  isPending = false,
  onOpenChange,
  onConfirm,
}: SettingsConfirmDialogProps) {
  if (!isOpen) return null;

  return (
    <AlertDialog isOpen={isOpen} onOpenChange={onOpenChange}>
      <AlertDialog.Trigger
        className="cipher-settings-confirm-hidden-trigger"
        aria-hidden="true"
        tabIndex={-1}
      />
      <AlertDialog.Backdrop className="cipher-settings-confirm-backdrop">
        <AlertDialog.Container placement="center" className="cipher-settings-confirm-container">
          <AlertDialog.Dialog className="cipher-settings-confirm-dialog">
            <AlertDialog.CloseTrigger
              className="cipher-settings-confirm-close"
              aria-label="关闭确认框"
              isDisabled={isPending}
            />
            <AlertDialog.Header className="cipher-settings-confirm-header">
              <AlertDialog.Icon
                className="cipher-settings-confirm-icon"
                status={tone === 'danger' ? 'danger' : 'warning'}
              />
              <AlertDialog.Heading className="cipher-settings-confirm-heading">
                {title}
              </AlertDialog.Heading>
            </AlertDialog.Header>
            <AlertDialog.Body className="cipher-settings-confirm-body">
              {description}
            </AlertDialog.Body>
            <AlertDialog.Footer className="cipher-settings-confirm-footer">
              <Button
                slot="close"
                variant="outline"
                className="cipher-settings-confirm-cancel"
                isDisabled={isPending}
              >
                {cancelLabel}
              </Button>
              <Button
                variant={tone === 'danger' ? 'danger' : 'primary'}
                className={tone === 'danger'
                  ? 'cipher-settings-confirm-danger'
                  : 'cipher-settings-confirm-warning'}
                isDisabled={isPending}
                onPress={() => void onConfirm()}
              >
                {isPending ? '处理中…' : confirmLabel}
              </Button>
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  );
}
