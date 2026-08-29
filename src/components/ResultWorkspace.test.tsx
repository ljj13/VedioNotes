/**
 *测试文件——测试 ResultWorkspace 组件/模块的行为是否符合预期。
 */

import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import ResultWorkspace from './ResultWorkspace';

const bridge = vi.hoisted(() => ({ getCapabilityStatus: vi.fn(), synthesizeSpeech: vi.fn(), generateNoteImage: vi.fn(), copyMarkdownResult: vi.fn() }));
const dialog = vi.hoisted(() => ({ save: vi.fn() }));
vi.mock('../lib/bridge', () => bridge);
vi.mock('@tauri-apps/api/core', () => ({ convertFileSrc: (path: string) => `asset://${path}` }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);

const distillation = {
  core_conclusion: '这是核心结论。',
  key_evidence: [{ text: '第一条依据' }],
  implications: ['执行下一步'],
  transcript: '完整转写正文',
};

// describe('ResultWorkspace', () => {
describe('ResultWorkspace', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    bridge.getCapabilityStatus.mockResolvedValue({
      vector: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      rerank: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      webSearch: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      tts: { enabled: true, configured: true, credentialReady: true, providerId: 'mimo' },
      image: { enabled: true, configured: true, credentialReady: true, providerId: 'openai' },
      localAgent: { enabled: false, configured: false, credentialReady: false, providerId: '' },
    });
    bridge.synthesizeSpeech.mockResolvedValue('D:\\AppData\\speech.mp3');
    bridge.generateNoteImage.mockResolvedValue('D:\\AppData\\cover.png');
    bridge.copyMarkdownResult.mockResolvedValue('D:\\Notes\\result.md');
    dialog.save.mockResolvedValue(null);
    HTMLElement.prototype.scrollIntoView = vi.fn();
  });
  // it('renders a reading workspace with semantic TOC and execut
  it('renders a reading workspace with semantic TOC and executable actions', async () => {
    const onCopy = vi.fn().mockResolvedValue(undefined);
    render(
      <ResultWorkspace
        distillation={distillation}
        savedPath="D:\\Notes\\result.md"
        transcriptionService="本地 Whisper · CUDA"
        summaryService="DeepSeek"
        onSavedPathChanged={vi.fn()}
        onCopy={onCopy}
        onOpenLibrary={vi.fn()}
        onNewTask={vi.fn()}
      />,
    );

    const toc = screen.getByRole('navigation', { name: '文章目录' });
    expect(toc.textContent).toContain('核心结论');
    expect(toc.textContent).toContain('完整转写');
    await userEvent.setup().click(screen.getByRole('button', { name: '复制全文' }));
    expect(onCopy).toHaveBeenCalledWith(expect.stringContaining('这是核心结论。'));
    expect(screen.getByRole('button', { name: '打开笔记库' })).toBeTruthy();
    expect(screen.getByText('本地 Whisper · CUDA')).toBeTruthy();
  });

  // it('exposes the metadata as a closable responsive drawer', a
  it('exposes the metadata as a closable responsive drawer', async () => {
    render(
      <ResultWorkspace
        distillation={distillation}
        savedPath="D:\\Notes\\result.md"
        transcriptionService="本地 Whisper · CUDA"
        summaryService="DeepSeek"
        onSavedPathChanged={vi.fn()}
        onOpenLibrary={vi.fn()}
        onNewTask={vi.fn()}
      />,
    );

    const trigger = screen.getByRole('button', { name: '查看结果信息' });
    expect(trigger.getAttribute('aria-expanded')).toBe('false');
    await userEvent.setup().click(trigger);
    expect(trigger.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByRole('dialog', { name: '结果信息抽屉' })).toBeTruthy();
    await userEvent.setup().click(screen.getByRole('button', { name: '关闭结果信息' }));
    expect(trigger.getAttribute('aria-expanded')).toBe('false');
  });

  // it('runs read-aloud and cover generation only from explicit
  it('runs read-aloud and cover generation only from explicit result actions', async () => {
    const user = userEvent.setup();
    render(
      <ResultWorkspace
        distillation={distillation}
        savedPath="D:\\Notes\\result.md"
        transcriptionService="本地 Whisper · CUDA"
        summaryService="DeepSeek"
        onSavedPathChanged={vi.fn()}
        onOpenLibrary={vi.fn()}
        onNewTask={vi.fn()}
      />,
    );

    await user.click(await screen.findByRole('button', { name: '朗读当前笔记' }));
    await waitFor(() => expect(bridge.synthesizeSpeech).toHaveBeenCalledWith(expect.stringContaining('这是核心结论。')));
    expect(await screen.findByText('朗读文件已生成')).toBeTruthy();

    await user.click(screen.getByRole('button', { name: '生成笔记封面' }));
    await waitFor(() => expect(bridge.generateNoteImage).toHaveBeenCalledWith(expect.stringContaining('这是核心结论。')));
    expect(await screen.findByRole('img', { name: '生成的笔记封面' })).toBeTruthy();
  });

  it('shows the structured redacted TTS error and recovery instead of a generic failure', async () => {
    bridge.synthesizeSpeech.mockRejectedValueOnce({
      code: 'capability_provider_auth_error',
      message: '语音服务返回 HTTP 401，身份验证失败。',
      recovery: '请检查 API Key 是否与当前接口地址匹配。',
    });
    const user = userEvent.setup();
    render(
      <ResultWorkspace
        distillation={distillation}
        savedPath="D:\\Notes\\result.md"
        transcriptionService="本地 Whisper · CUDA"
        summaryService="DeepSeek"
        onSavedPathChanged={vi.fn()}
        onOpenLibrary={vi.fn()}
        onNewTask={vi.fn()}
      />,
    );

    await user.click(await screen.findByRole('button', { name: '朗读当前笔记' }));
    const failure = await screen.findByRole('alert');
    expect(failure.textContent).toContain('HTTP 401');
    expect(failure.textContent).toContain('请检查 API Key 是否与当前接口地址匹配');
    expect(failure.textContent).not.toContain('朗读生成失败，请检查语音服务配置');
  });

  it('uses working TOC buttons and opens the transcript before scrolling to it', async () => {
    const markdownDistillation = {
      ...distillation,
      schema_version: 1 as const,
      title: '完整测试笔记',
      markdown: '# 完整测试笔记\n\n正文',
    };
    const { container } = render(
      <ResultWorkspace
        distillation={markdownDistillation}
        savedPath="D:\\Notes\\result.md"
        transcriptionService="本地 Whisper · CUDA"
        summaryService="DeepSeek"
        onSavedPathChanged={vi.fn()}
        onOpenLibrary={vi.fn()}
        onNewTask={vi.fn()}
      />,
    );

    const transcript = container.querySelector('#result-transcript') as HTMLDetailsElement;
    expect(transcript.open).toBe(false);
    await userEvent.setup().click(screen.getByRole('button', { name: '完整转写' }));
    expect(transcript.open).toBe(true);
    expect(transcript.scrollIntoView).toHaveBeenCalled();

    await userEvent.setup().click(screen.getByRole('button', { name: '完整笔记' }));
    expect((container.querySelector('#result-markdown') as HTMLElement).scrollIntoView).toHaveBeenCalled();
  });

  it('merges the saved path and save-as action into the right local-file metadata', async () => {
    const savedPath = 'D:\\Notes\\result.md';
    const { container } = render(
      <ResultWorkspace
        distillation={distillation}
        savedPath={savedPath}
        transcriptionService="本地 Whisper · CUDA"
        summaryService="DeepSeek"
        onSavedPathChanged={vi.fn()}
        onOpenLibrary={vi.fn()}
        onNewTask={vi.fn()}
      />,
    );

    await screen.findByRole('button', { name: '朗读当前笔记' });

    const localFile = container.querySelector('.result-local-file');
    expect(localFile).toBeTruthy();
    expect(localFile?.textContent).toContain(savedPath);
    expect(localFile?.querySelector('button')?.textContent).toContain('另存为');
    expect(container.querySelector('.saved-info')).toBeNull();
  });
});
