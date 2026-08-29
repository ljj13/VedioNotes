/**
 *测试文件——测试 LibraryWorkspace 组件/模块的行为是否符合预期。
 */

import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { LibraryEntry, LibrarySnapshot } from '../lib/types';
import LibraryWorkspace from './LibraryWorkspace';

const bridge = vi.hoisted(() => ({
  searchLibrary: vi.fn(),
  getHistoryMarkdown: vi.fn(),
  markNoteOpened: vi.fn(),
  setNoteFavorite: vi.fn(),
  setNoteTags: vi.fn(),
  deleteHistory: vi.fn(),
  renameNote: vi.fn(),
  onNotesChanged: vi.fn(),
  askHistoryNote: vi.fn(),
  getCapabilityStatus: vi.fn(),
  semanticSearch: vi.fn(),
  indexNote: vi.fn(),
  runLocalAgent: vi.fn(),
  synthesizeSpeech: vi.fn(),
}));
vi.mock('../lib/bridge', () => bridge);
vi.mock('@tauri-apps/api/core', () => ({ convertFileSrc: (path: string) => `asset://${path}` }));

const entry: LibraryEntry = {
  id: 7,
  title: '矩阵课程笔记',
  source: 'https://www.bilibili.com/video/BV1',
  noteTemplate: 'core_distillation',
  noteStyle: 'minimal',
  createdAt: '2026-07-15T08:00:00Z',
  updatedAt: '2026-07-15T08:00:00Z',
  revision: 0,
  markdownPath: 'owned.md',
  transcriptPath: 'owned.txt',
  thumbnailPath: null,
  screenshotPaths: [],
  favorite: false,
  tags: ['数学'],
  lastOpenedAt: null,
};

const snapshot: LibrarySnapshot = {
  entries: [entry],
  tags: [{ id: 1, name: '数学', noteCount: 1 }],
  total: 1,
};

// describe('LibraryWorkspace', () => {
describe('LibraryWorkspace', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    bridge.searchLibrary.mockResolvedValue(snapshot);
    bridge.getHistoryMarkdown.mockResolvedValue('## 核心结论\n\n- 第一条依据');
    bridge.markNoteOpened.mockResolvedValue({ ...entry, lastOpenedAt: '2026-07-15T09:00:00Z' });
    bridge.setNoteFavorite.mockResolvedValue({ ...entry, favorite: true });
    bridge.setNoteTags.mockResolvedValue(entry);
    bridge.deleteHistory.mockResolvedValue(undefined);
    bridge.renameNote.mockResolvedValue({ ...entry, title: '重命名后的课程笔记', revision: 1, updatedAt: '2026-07-15T10:00:00Z' });
    bridge.onNotesChanged.mockImplementation((callback: (event: { revision: number; changeType: string; noteId: number }) => void) => {
      (bridge as typeof bridge & { notesChangedCallback?: typeof callback }).notesChangedCallback = callback;
      return Promise.resolve(() => undefined);
    });
    bridge.askHistoryNote.mockResolvedValue([]);
    bridge.getCapabilityStatus.mockResolvedValue({
      vector: { enabled: true, configured: true, credentialReady: true, providerId: 'vector' },
      rerank: { enabled: true, configured: true, credentialReady: true, providerId: 'rerank' },
      webSearch: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      tts: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      image: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      localAgent: { enabled: true, configured: true, credentialReady: true, providerId: 'codex' },
    });
    bridge.semanticSearch.mockResolvedValue([{ id: '7#0', score: 0.92, text: '向量命中片段' }]);
    bridge.indexNote.mockResolvedValue(undefined);
    bridge.runLocalAgent.mockResolvedValue({ answer: '本地智能体处理完成。' });
    bridge.synthesizeSpeech.mockResolvedValue('D:\\AppData\\speech.wav');
  });

  // it('filters through the typed backend query and renders owne
  it('filters through the typed backend query and renders owned Markdown semantically', async () => {
    const user = userEvent.setup();
    render(<LibraryWorkspace />);

    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    expect(await screen.findByRole('heading', { level: 2, name: '核心结论' })).toBeTruthy();
    expect(screen.getByRole('list').textContent).toContain('第一条依据');
    expect(bridge.markNoteOpened).toHaveBeenCalledWith(7);

    await user.click(screen.getByRole('button', { name: '已收藏' }));
    await waitFor(() => expect(bridge.searchLibrary).toHaveBeenCalledWith(expect.objectContaining({ favorite: true })));
  });

  // it('reserves a real note Q&A region instead of covering the
  it('reserves a real note Q&A region instead of covering the Markdown', async () => {
    const user = userEvent.setup();
    render(<LibraryWorkspace />);
    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    await user.click(await screen.findByRole('button', { name: '向笔记提问' }));

    const workspace = screen.getByRole('region', { name: '笔记库工作区' });
    const chat = screen.getByRole('complementary', { name: '笔记问答' });
    expect(workspace.contains(chat)).toBe(true);
    expect(chat.parentElement?.classList.contains('with-chat')).toBe(true);
  });

  // it('supports semantic retrieval, reindexing, and explicit lo
  it('supports semantic retrieval, reindexing, and explicit local-agent handoff', async () => {
    const user = userEvent.setup();
    render(<LibraryWorkspace />);

    await user.type(screen.getByRole('textbox', { name: '搜索笔记' }), '矩阵');
    await user.click(screen.getByRole('button', { name: '语义检索' }));
    await waitFor(() => expect(bridge.semanticSearch).toHaveBeenCalledWith('矩阵', 20));
    expect(await screen.findByText('向量命中片段')).toBeTruthy();

    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    await user.click(await screen.findByRole('button', { name: '建立向量索引' }));
    await waitFor(() => expect(bridge.indexNote).toHaveBeenCalledWith('7', expect.stringContaining('核心结论')));

    await user.click(screen.getByRole('button', { name: '发送到本地智能体' }));
    await waitFor(() => expect(bridge.runLocalAgent).toHaveBeenCalledWith(expect.stringContaining('矩阵课程笔记')));
    expect(await screen.findByText('本地智能体处理完成。')).toBeTruthy();
  });

  it('separates real filters, note list, safe reader and selected-note inspector', async () => {
    const user = userEvent.setup();
    render(<LibraryWorkspace />);

    expect(await screen.findByRole('navigation', { name: '笔记分类' })).toBeTruthy();
    expect(screen.getByRole('complementary', { name: '笔记列表' })).toBeTruthy();
    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    expect(screen.getByRole('main', { name: '笔记正文' })).toBeTruthy();
    const inspector = screen.getByRole('complementary', { name: '笔记信息' });
    expect(inspector.textContent).toContain('矩阵课程笔记');
    expect(inspector.textContent).toContain('数学');
  });

  it('stacks the only note list directly under filters in one left sidebar', async () => {
    render(<LibraryWorkspace />);
    await screen.findByRole('navigation', { name: '笔记分类' });

    const sidebar = document.querySelector('.library-sidebar');
    const filters = screen.getByRole('navigation', { name: '笔记分类' });
    const list = screen.getByRole('complementary', { name: '笔记列表' });
    expect(sidebar).not.toBeNull();
    expect(sidebar?.children).toHaveLength(2);
    expect(sidebar?.children[0]).toBe(filters);
    expect(sidebar?.children[1]).toBe(list);
    expect(document.querySelectorAll('[aria-label="笔记列表"]')).toHaveLength(1);
  });

  it('renames with Enter and updates list, reader and inspector without changing Markdown', async () => {
    const user = userEvent.setup();
    render(<LibraryWorkspace />);
    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    const markdownBefore = screen.getByRole('list').textContent;

    await user.dblClick(screen.getByRole('heading', { level: 2, name: '矩阵课程笔记' }));
    const input = screen.getByRole('textbox', { name: '笔记标题' });
    await user.clear(input);
    await user.type(input, '重命名后的课程笔记{Enter}');

    await waitFor(() => expect(bridge.renameNote).toHaveBeenCalledWith(7, '重命名后的课程笔记', 0));
    expect(screen.getAllByText('重命名后的课程笔记').length).toBeGreaterThanOrEqual(2);
    expect(screen.getByRole('list').textContent).toBe(markdownBefore);
  });

  it('keeps the title draft after save failure and cancels it with Escape', async () => {
    bridge.renameNote.mockRejectedValueOnce({ code: 'NOTE_RENAME_FAILED', message: '保存失败' });
    const user = userEvent.setup();
    render(<LibraryWorkspace />);
    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    await user.dblClick(screen.getByRole('heading', { level: 2, name: '矩阵课程笔记' }));
    const input = screen.getByRole('textbox', { name: '笔记标题' });
    await user.clear(input);
    await user.type(input, '尚未保存的标题{Enter}');

    expect((await screen.findByRole('alert')).textContent).toContain('保存失败');
    expect((screen.getByRole('textbox', { name: '笔记标题' }) as HTMLInputElement).value).toBe('尚未保存的标题');

    await user.keyboard('{Escape}');
    expect(screen.queryByRole('textbox', { name: '笔记标题' })).toBeNull();
    expect(screen.getAllByText('矩阵课程笔记').length).toBeGreaterThanOrEqual(2);
  });

  it('edits the note title by double-clicking the title text without a separate edit button', async () => {
    const user = userEvent.setup();
    render(<LibraryWorkspace />);
    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));

    expect(screen.queryByRole('button', { name: '编辑标题' })).toBeNull();
    const title = screen.getByRole('heading', { level: 2, name: '矩阵课程笔记' });
    await user.dblClick(title);
    expect((screen.getByRole('textbox', { name: '笔记标题' }) as HTMLInputElement).value).toBe('矩阵课程笔记');
  });

  it('reads the selected note aloud and exposes the generated audio player', async () => {
    bridge.getCapabilityStatus.mockResolvedValueOnce({
      vector: { enabled: true, configured: true, credentialReady: true, providerId: 'vector' },
      rerank: { enabled: true, configured: true, credentialReady: true, providerId: 'rerank' },
      webSearch: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      tts: { enabled: true, configured: true, credentialReady: true, providerId: 'xiaomi' },
      image: { enabled: false, configured: false, credentialReady: false, providerId: '' },
      localAgent: { enabled: true, configured: true, credentialReady: true, providerId: 'codex' },
    });
    const user = userEvent.setup();
    render(<LibraryWorkspace />);
    await user.click(await screen.findByRole('button', { name: /打开笔记 矩阵课程笔记/ }));
    await user.click(await screen.findByRole('button', { name: '朗读' }));

    await waitFor(() => expect(bridge.synthesizeSpeech).toHaveBeenCalledWith('## 核心结论\n\n- 第一条依据'));
    expect((await screen.findByLabelText('当前笔记朗读')).getAttribute('src')).toBe('asset://D:\\AppData\\speech.wav');
  });

  it('reloads the current library query when another window changes a note', async () => {
    render(<LibraryWorkspace />);
    await screen.findByText('矩阵课程笔记');
    const callsBefore = bridge.searchLibrary.mock.calls.length;

    const callback = (bridge as typeof bridge & { notesChangedCallback?: (event: { revision: number; changeType: string; noteId: number }) => void }).notesChangedCallback;
    callback?.({ revision: 1, changeType: 'updated', noteId: 7 });

    await waitFor(() => expect(bridge.searchLibrary.mock.calls.length).toBeGreaterThan(callsBefore));
  });
});
