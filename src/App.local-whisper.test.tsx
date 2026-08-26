/**
 *测试文件——测试 App.local-whisper 组件/模块的行为是否符合预期。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import App from './App';

const bridge = vi.hoisted(() => ({
  getProfiles: vi.fn(), listLocalModels: vi.fn(), hasProfileCredential: vi.fn(), getMigrationState: vi.fn(),
  getHistory: vi.fn(), listHistory: vi.fn(), searchHistory: vi.fn(),
  getHomeSnapshot: vi.fn(), onNotesChanged: vi.fn(),
  getPreferences: vi.fn(), getSenseVoiceStatus: vi.fn(), getCudaRuntimeStatus: vi.fn(),
  selectNoteStyle: vi.fn(), onNoteStylesChanged: vi.fn(),
  discoverSummaryModels: vi.fn(),
  invokeStartDistillation: vi.fn(), cancelDistillation: vi.fn(),
  onTaskProgress: vi.fn(), onTaskComplete: vi.fn(), onTaskError: vi.fn(), onProviderFallback: vi.fn(),
}));
vi.mock('./lib/bridge', () => bridge);
vi.mock('@tauri-apps/api/core', () => ({ convertFileSrc: (path: string) => path }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('@tauri-apps/api/webview', () => ({ getCurrentWebview: () => ({ onDragDropEvent: vi.fn().mockResolvedValue(() => {}) }) }));

// describe('stale active local profile', () => {
describe('stale active local profile', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    bridge.getMigrationState.mockResolvedValue(false);
    bridge.getHistory.mockResolvedValue(null);
    bridge.listHistory.mockResolvedValue([]);
    bridge.searchHistory.mockResolvedValue([]);
    bridge.getHomeSnapshot.mockResolvedValue({ noteCount: 0, recentNotes: [], recentTasks: [] });
    bridge.onNotesChanged.mockResolvedValue(() => {});
    bridge.hasProfileCredential.mockResolvedValue(true);
    bridge.getPreferences.mockResolvedValue({
      schemaVersion: 2,
      markdownOutputDir: null,
      localComputeMode: 'auto',
      noteStyles: [{ id: 'concise', kind: 'builtin', name: '精简', description: '只保留重点', prompt: '生成完整 Markdown 笔记', enabled: true, order: 10 }],
      selectedNoteStyleId: 'concise',
      noteStylesRevision: 1,
    });
    bridge.selectNoteStyle.mockResolvedValue({
      styles: [{ id: 'concise', kind: 'builtin', name: '精简', description: '只保留重点', prompt: '生成完整 Markdown 笔记', enabled: true, order: 10 }],
      selectedNoteStyleId: 'concise',
      revision: 1,
    });
    bridge.onNoteStylesChanged.mockResolvedValue(() => {});
    bridge.getSenseVoiceStatus.mockResolvedValue(null);
    bridge.getCudaRuntimeStatus.mockResolvedValue({ state: 'unavailable', version: null, gpuName: null, error: null });
    bridge.discoverSummaryModels.mockResolvedValue([]);
    bridge.getProfiles.mockResolvedValue({
      schemaVersion: 1, activeTranscriptionProfileId: 'local-whisper-cpp', activeSummaryProfileId: 'summary', fallbackTranscriptionProfileId: null, migrationRequired: false,
      transcriptionProfiles: [
        { id: 'local-whisper-cpp', name: '本地 Whisper', provider: 'local_whisper_cpp', baseUrl: '', model: 'tiny', enabled: true, builtIn: true },
        { id: 'online', name: '在线转写', provider: 'mimo_asr', baseUrl: 'https://example.com', model: 'asr', enabled: true, builtIn: true },
      ],
      summaryProfiles: [{ id: 'summary', name: '总结', provider: 'mimo', baseUrl: 'https://example.com', model: 'summary', enabled: true, builtIn: true }],
    });
    bridge.listLocalModels.mockResolvedValue([{ id: 'tiny', state: 'not_downloaded', downloadedBytes: 0, totalBytes: 1, isCurrent: true }]);
  });

  // it('preserves a stale local active id, shows recovery, disab
  it('preserves a stale local active id, shows recovery, disables Start, and does not select online', async () => {
    render(<App />);
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText('视频链接'), 'https://v.douyin.com/example');
    await waitFor(() => expect(screen.getByText('请先下载并选择本地 Whisper 模型。')).toBeTruthy());
    expect((screen.getByRole('button', { name: '开始提炼' }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.queryByRole('button', { name: '转写服务' })).toBeNull();
    expect(bridge.getProfiles).toHaveBeenCalled();
  });

  // it('enables Start for the active local profile when its sele
  it('enables Start for the active local profile when its selected model is ready without selecting online', async () => {
    bridge.listLocalModels.mockResolvedValue([{ id: 'tiny', state: 'ready', downloadedBytes: 1, totalBytes: 1, isCurrent: true }]);
    render(<App />);
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText('视频链接'), 'https://v.douyin.com/example');
    await waitFor(() => expect((screen.getByRole('button', { name: '开始提炼' }) as HTMLButtonElement).disabled).toBe(false));
    expect(screen.queryByRole('button', { name: '转写服务' })).toBeNull();
    expect(screen.getByRole('status', { name: '服务正常' }).textContent).toContain('本地 Whisper');
    expect(screen.queryByText('请先下载并选择本地 Whisper 模型。')).toBeNull();
  });

  it('shows the active Q8 Whisper model name in the sidebar service status', async () => {
    bridge.getProfiles.mockResolvedValue({
      schemaVersion: 1, activeTranscriptionProfileId: 'local-whisper-cpp', activeSummaryProfileId: 'summary', fallbackTranscriptionProfileId: null, migrationRequired: false,
      transcriptionProfiles: [
        { id: 'local-whisper-cpp', name: '本地 Whisper', provider: 'local_whisper_cpp', baseUrl: '', model: 'large-v3-turbo-q8', enabled: true, builtIn: true },
      ],
      summaryProfiles: [{ id: 'summary', name: '总结', provider: 'mimo', baseUrl: 'https://example.com', model: 'summary', enabled: true, builtIn: true }],
    });
    bridge.listLocalModels.mockResolvedValue([
      { id: 'large-v3-turbo-q8', state: 'ready', downloadedBytes: 1, totalBytes: 1, isCurrent: true },
    ]);

    render(<App />);

    await waitFor(() => expect(screen.getByRole('status', { name: '服务正常' }).textContent)
      .toContain('本地 Whisper · Turbo-Q8 就绪'));
  });
});
