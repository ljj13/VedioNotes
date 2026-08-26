/**
 *测试文件——测试 NoteStylePicker 组件/模块的行为是否符合预期。
 */

import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import NoteStylePicker from './NoteStylePicker';

const styles = [
  { id: 'concise', kind: 'builtin' as const, name: '精简', description: '只保留重点', prompt: 'p1', enabled: true, order: 10 },
  { id: 'meeting-minutes', kind: 'builtin' as const, name: '会议纪要', description: '按议题整理', prompt: 'p2', enabled: true, order: 90 },
  { id: 'disabled', kind: 'custom' as const, name: '停用项', description: '', prompt: 'p3', enabled: false, order: 100 },
];

// describe('NoteStylePicker', () => {
describe('NoteStylePicker', () => {
  // it('renders the nine BiliNote-inspired choices and exposes t
  it('renders only enabled backend choices and exposes the selected label', async () => {
    const onChange = vi.fn();
    render(<NoteStylePicker value="concise" styles={styles} onChange={onChange} />);

    const trigger = screen.getByRole('button', { name: '笔记风格' });
    expect(trigger.textContent).toContain('精简');
    await userEvent.setup().click(trigger);
    expect(screen.getAllByRole('option')).toHaveLength(2);
    expect(screen.getByRole('option', { name: /精简/ }).getAttribute('aria-selected')).toBe('true');

    await userEvent.setup().click(screen.getByRole('option', { name: /会议纪要/ }));
    expect(onChange).toHaveBeenCalledWith('meeting-minutes');
  });

  // it('disables its trigger with the surrounding task form', ()
  it('disables its trigger with the surrounding task form', () => {
    render(<NoteStylePicker value="concise" styles={styles} onChange={vi.fn()} disabled />);
    expect((screen.getByRole('button', { name: '笔记风格' }) as HTMLButtonElement).disabled).toBe(true);
  });
});
