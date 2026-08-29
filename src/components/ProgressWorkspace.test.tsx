/**
 *测试文件——测试 ProgressWorkspace 组件/模块的行为是否符合预期。
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import ProgressWorkspace, { BackgroundTaskPill } from './ProgressWorkspace';

// describe('ProgressWorkspace', () => {
describe('ProgressWorkspace', () => {
  afterEach(() => vi.useRealTimers());
  // it('composes the persisted task timer, semantic percentage a
  it('composes the persisted task timer, semantic percentage and real task actions', () => {
    render(
      <ProgressWorkspace
        progress={{ stage: 'transcribing', message: '正在使用本地模型转写', percent: 68 }}
        startedAtMs={Date.now() - 201_000}
        sourceLabel="Bilibili 公开链接"
        serviceDetail="本地 Whisper · CUDA"
        onCancel={vi.fn()}
        onBackground={vi.fn()}
        onOpenLog={vi.fn()}
      />,
    );

    expect(screen.getByRole('heading', { name: '正在提炼视频' })).toBeTruthy();
    expect(screen.getByRole('progressbar', { name: '处理进度' }).getAttribute('aria-valuenow')).toBe('68');
    expect(screen.getByRole('button', { name: '后台运行' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '取消任务' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '查看运行日志' })).toBeTruthy();
    expect(screen.getAllByText(/3:2[01]/).length).toBeGreaterThanOrEqual(1);
  });

  it('automatically dismisses completed-task feedback after five seconds', () => {
    vi.useFakeTimers();
    const onDismiss = vi.fn();
    render(<BackgroundTaskPill progress={{ stage: 'complete', message: '处理完成', percent: 100 }} startedAtMs={Date.now()} completed onOpen={vi.fn()} onDismiss={onDismiss} />);

    act(() => vi.advanceTimersByTime(4_999));
    expect(onDismiss).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('lets the user close completed-task feedback immediately', async () => {
    const onDismiss = vi.fn();
    render(<BackgroundTaskPill progress={{ stage: 'complete', message: '处理完成', percent: 100 }} startedAtMs={Date.now()} completed onOpen={vi.fn()} onDismiss={onDismiss} />);

    await userEvent.setup().click(screen.getByRole('button', { name: '关闭完成提示' }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });
});
