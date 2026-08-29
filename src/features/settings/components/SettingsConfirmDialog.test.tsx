import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import SettingsConfirmDialog from './SettingsConfirmDialog';

describe('SettingsConfirmDialog', () => {
  it('renders a portal-safe centered structure with semantic actions', async () => {
    const user = userEvent.setup();
    const onOpenChange = vi.fn();
    const onConfirm = vi.fn();

    render(
      <SettingsConfirmDialog
        isOpen
        title="确认清除日志"
        description="确定要删除全部诊断日志吗？此操作不可撤销。"
        confirmLabel="确认清除日志"
        onOpenChange={onOpenChange}
        onConfirm={onConfirm}
      />,
    );

    const dialog = screen.getByRole('alertdialog');
    expect(dialog.classList.contains('cipher-settings-confirm-dialog')).toBe(true);
    expect(dialog.closest('.cipher-settings-confirm-container')).toBeTruthy();
    expect(dialog.closest('.cipher-settings-confirm-backdrop')).toBeTruthy();
    expect(screen.getByRole('heading', { name: '确认清除日志' })).toBeTruthy();
    expect(screen.getByText('确定要删除全部诊断日志吗？此操作不可撤销。')).toBeTruthy();

    const cancel = screen.getByRole('button', { name: '取消' });
    const confirm = screen.getByRole('button', { name: '确认清除日志' });
    expect(cancel.classList.contains('cipher-settings-confirm-cancel')).toBe(true);
    expect(confirm.classList.contains('cipher-settings-confirm-danger')).toBe(true);

    await user.click(confirm);
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it('supports a non-destructive warning confirmation without danger styling', () => {
    render(
      <SettingsConfirmDialog
        isOpen
        tone="warning"
        title="放弃未保存修改"
        description="当前修改尚未保存。"
        confirmLabel="放弃修改"
        onOpenChange={vi.fn()}
        onConfirm={vi.fn()}
      />,
    );

    const confirm = screen.getByRole('button', { name: '放弃修改' });
    expect(confirm.classList.contains('cipher-settings-confirm-warning')).toBe(true);
    expect(confirm.classList.contains('cipher-settings-confirm-danger')).toBe(false);
  });
});
