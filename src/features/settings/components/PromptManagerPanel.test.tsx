import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { NoteStylesState } from '../../../lib/types';

const { noteStylesApi } = vi.hoisted(() => ({
  noteStylesApi: {
    create: vi.fn(),
    update: vi.fn(),
    setEnabled: vi.fn(),
    restoreBuiltin: vi.fn(),
    getBuiltinDefault: vi.fn(),
    deleteCustom: vi.fn(),
    select: vi.fn(),
  },
}));

vi.mock('../../../platform/settings', () => ({
  settingsPlatform: { noteStyles: noteStylesApi },
}));

import PromptManagerPanel from './PromptManagerPanel';

const state: NoteStylesState = {
  revision: 5,
  selectedNoteStyleId: 'concise',
  styles: [
    { id: 'concise', kind: 'builtin', name: '精简', description: '只保留重点', prompt: '默认提示词', enabled: true, order: 10 },
    { id: 'academic', kind: 'builtin', name: '学术', description: '严谨', prompt: '学术提示词', enabled: false, order: 40 },
    { id: 'custom-1', kind: 'custom', name: '我的风格', description: '自定义', prompt: '自定义提示词', enabled: true, order: 100 },
  ],
};

describe('PromptManagerPanel', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.spyOn(window, 'confirm').mockReturnValue(true);
  });

  it('edits a disabled item without changing the task selection', () => {
    render(<PromptManagerPanel state={state} onStateChange={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /学术/ }));
    expect((screen.getByLabelText('风格名称') as HTMLInputElement).value).toBe('学术');
    expect(noteStylesApi.select).not.toHaveBeenCalled();
    expect(screen.getByText('任务当前使用：精简')).toBeTruthy();
  });

  it('restores a builtin into the draft and persists only after save', async () => {
    noteStylesApi.getBuiltinDefault.mockResolvedValue({ ...state.styles[0], name: '精简默认', prompt: '恢复后的默认提示词' });
    noteStylesApi.update.mockResolvedValue({ ...state, revision: 6, styles: [{ ...state.styles[0], name: '精简默认', prompt: '恢复后的默认提示词' }, ...state.styles.slice(1)] });
    render(<PromptManagerPanel state={state} onStateChange={vi.fn()} />);

    fireEvent.click(screen.getByRole('button', { name: '恢复默认' }));
    await waitFor(() => expect((screen.getByLabelText('风格名称') as HTMLInputElement).value).toBe('精简默认'));
    expect(screen.getByText('有未保存修改')).toBeTruthy();
    expect(noteStylesApi.restoreBuiltin).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: '保存提示词' }));
    await waitFor(() => expect(noteStylesApi.update).toHaveBeenCalledWith(
      'concise',
      expect.objectContaining({ name: '精简默认', prompt: '恢复后的默认提示词' }),
      5,
    ));
  });

  it('keeps the draft after a save failure', async () => {
    noteStylesApi.update.mockRejectedValue({ code: 'NOTE_STYLE_PERSIST_FAILED', message: '保存失败' });
    render(<PromptManagerPanel state={state} onStateChange={vi.fn()} />);
    fireEvent.change(screen.getByLabelText('完整提示词'), { target: { value: '尚未保存的草稿' } });
    fireEvent.click(screen.getByRole('button', { name: '保存提示词' }));

    expect(await screen.findByText('保存失败')).toBeTruthy();
    expect((screen.getByLabelText('完整提示词') as HTMLTextAreaElement).value).toBe('尚未保存的草稿');
    expect(screen.getByText('有未保存修改')).toBeTruthy();
  });

  it('uses the backend normalized state when toggling visibility', async () => {
    const returned = { ...state, revision: 6, selectedNoteStyleId: 'custom-1', styles: state.styles.map((item) => item.id === 'concise' ? { ...item, enabled: false } : item) };
    noteStylesApi.setEnabled.mockResolvedValue(returned);
    const onStateChange = vi.fn();
    render(<PromptManagerPanel state={state} onStateChange={onStateChange} />);
    fireEvent.click(screen.getByRole('checkbox', { name: '在新建页面显示精简' }));
    await waitFor(() => expect(onStateChange).toHaveBeenCalledWith(returned));
  });

  it('uses the shared warning dialog before discarding a dirty draft', async () => {
    render(<PromptManagerPanel state={state} onStateChange={vi.fn()} />);
    fireEvent.change(screen.getByLabelText('完整提示词'), { target: { value: '尚未保存的草稿' } });

    fireEvent.click(screen.getByRole('button', { name: /学术/ }));

    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.classList.contains('cipher-settings-confirm-dialog')).toBe(true);
    expect(screen.getByRole('heading', { name: '放弃未保存修改' })).toBeTruthy();
    expect((screen.getByLabelText('风格名称') as HTMLInputElement).value).toBe('精简');
    expect(window.confirm).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: '放弃修改' }));
    await waitFor(() => expect((screen.getByLabelText('风格名称') as HTMLInputElement).value).toBe('学术'));
  });

  it('uses the shared danger dialog before deleting a custom prompt', async () => {
    noteStylesApi.deleteCustom.mockResolvedValue({
      ...state,
      revision: 6,
      styles: state.styles.filter((item) => item.id !== 'custom-1'),
    });
    render(<PromptManagerPanel state={state} onStateChange={vi.fn()} />);

    fireEvent.click(screen.getByRole('button', { name: /我的风格/ }));
    fireEvent.click(screen.getByRole('button', { name: '删除' }));

    expect(await screen.findByRole('heading', { name: '删除自定义提示词' })).toBeTruthy();
    expect(noteStylesApi.deleteCustom).not.toHaveBeenCalled();
    expect(window.confirm).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: '删除提示词' }));
    await waitFor(() => expect(noteStylesApi.deleteCustom).toHaveBeenCalledWith('custom-1', 5));
  });
});
