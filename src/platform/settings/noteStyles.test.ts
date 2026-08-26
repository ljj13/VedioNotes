import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const listen = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));

describe('noteStylesPlatform', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listen.mockResolvedValue(() => undefined);
  });

  it('uses only granular Rust commands and passes expected revision', async () => {
    const { noteStylesPlatform } = await import('./noteStyles');
    invoke.mockResolvedValue({ styles: [], selectedNoteStyleId: 'concise', revision: 4 });

    await noteStylesPlatform.update('concise', { prompt: 'changed' }, 3);

    expect(invoke).toHaveBeenCalledWith('update_note_style', {
      id: 'concise',
      patch: { prompt: 'changed' },
      expectedRevision: 3,
    });
  });

  it('subscribes to revision-only change events', async () => {
    const { noteStylesPlatform } = await import('./noteStyles');
    const callback = vi.fn();
    await noteStylesPlatform.onChanged(callback);

    const handler = listen.mock.calls[0][1];
    handler({ payload: { revision: 9 } });
    expect(callback).toHaveBeenCalledWith(9);
    expect(JSON.stringify(listen.mock.calls[0])).not.toContain('prompt');
  });
});
