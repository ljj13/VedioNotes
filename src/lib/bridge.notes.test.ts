import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const listen = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));

describe('note bridge contract', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listen.mockResolvedValue(() => undefined);
  });

  it('renames through a granular command without sending Markdown or a whole note', async () => {
    const { renameNote } = await import('./bridge');
    invoke.mockResolvedValue({ id: 7, title: '新标题', revision: 3 });

    await renameNote(7, ' 新标题 ', 2);

    expect(invoke).toHaveBeenCalledWith('rename_note', {
      id: 7,
      newTitle: ' 新标题 ',
      expectedRevision: 2,
    });
    expect(JSON.stringify(invoke.mock.calls[0])).not.toContain('markdown');
  });

  it('subscribes to redacted note change events', async () => {
    const { onNotesChanged } = await import('./bridge');
    const callback = vi.fn();
    await onNotesChanged(callback);

    expect(listen.mock.calls[0][0]).toBe('notes://changed');
    const handler = listen.mock.calls[0][1];
    handler({ payload: { revision: 4, changeType: 'updated', noteId: 7 } });
    expect(callback).toHaveBeenCalledWith({ revision: 4, changeType: 'updated', noteId: 7 });
    expect(JSON.stringify(listen.mock.calls[0])).not.toContain('title');
    expect(JSON.stringify(listen.mock.calls[0])).not.toContain('markdown');
  });
});
