import { useEffect, useMemo, useState } from 'react';
import type { AppError, NoteStylePrompt, NoteStylesState, UpdateNoteStylePatch } from '../../../lib/types';
import { normalizeNoteStyleDraft, sortNoteStyles } from '../../../lib/noteStyles';
import { settingsPlatform } from '../../../platform/settings';
import { confirmSettingsNavigation, setSettingsUnsavedChanges } from '../unsavedChanges';
import SettingsConfirmDialog from './SettingsConfirmDialog';

type Draft = Pick<NoteStylePrompt, 'name' | 'description' | 'prompt'>;

interface PromptManagerPanelProps {
  state: NoteStylesState;
  onStateChange: (state: NoteStylesState) => void;
}

type PendingPromptAction =
  | { kind: 'discard-select'; item: NoteStylePrompt }
  | { kind: 'discard-create' }
  | { kind: 'delete'; item: NoteStylePrompt };

function draftFrom(item: NoteStylePrompt): Draft {
  return { name: item.name, description: item.description, prompt: item.prompt };
}

function sameDraft(left: Draft, right: Draft) {
  return JSON.stringify(normalizeNoteStyleDraft(left)) === JSON.stringify(normalizeNoteStyleDraft(right));
}

function errorMessage(error: unknown) {
  const appError = error as Partial<AppError>;
  return appError?.message || '操作失败，请稍后重试。';
}

export default function PromptManagerPanel({ state, onStateChange }: PromptManagerPanelProps) {
  const styles = useMemo(() => sortNoteStyles(state.styles), [state.styles]);
  const [editorSelectedStyleId, setEditorSelectedStyleId] = useState(() => state.selectedNoteStyleId || styles[0]?.id || '');
  const selectedItem = styles.find((style) => style.id === editorSelectedStyleId) ?? styles[0] ?? null;
  const [savedItem, setSavedItem] = useState<NoteStylePrompt | null>(selectedItem);
  const [draft, setDraft] = useState<Draft>(() => selectedItem ? draftFrom(selectedItem) : { name: '', description: '', prompt: '' });
  const [creating, setCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [externalRevision, setExternalRevision] = useState<number | null>(null);
  const [pendingAction, setPendingAction] = useState<PendingPromptAction | null>(null);
  const dirty = creating || Boolean(savedItem && !sameDraft(draft, draftFrom(savedItem)));

  useEffect(() => {
    setSettingsUnsavedChanges(dirty);
    const beforeUnload = (event: BeforeUnloadEvent) => {
      if (!dirty) return;
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('beforeunload', beforeUnload);
    return () => {
      window.removeEventListener('beforeunload', beforeUnload);
      setSettingsUnsavedChanges(false);
    };
  }, [dirty]);

  useEffect(() => {
    if (!dirty || !(window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void settingsPlatform.window.onCloseRequested(confirmSettingsNavigation).then((stop) => {
      if (!stop) return;
      if (active) unlisten = stop;
      else stop();
    }).catch(() => {});
    return () => { active = false; unlisten?.(); };
  }, [dirty]);

  useEffect(() => {
    if (creating) return;
    const incoming = styles.find((style) => style.id === editorSelectedStyleId) ?? styles[0] ?? null;
    if (!incoming) return;
    if (dirty) {
      if (savedItem && !sameDraft(draftFrom(incoming), draftFrom(savedItem))) {
        setExternalRevision(state.revision);
      }
      return;
    }
    if (!savedItem || savedItem.id !== incoming.id || !sameDraft(draftFrom(incoming), draftFrom(savedItem))) {
      setEditorSelectedStyleId(incoming.id);
      setSavedItem(incoming);
      setDraft(draftFrom(incoming));
      setExternalRevision(null);
    }
  }, [creating, dirty, editorSelectedStyleId, savedItem, state.revision, styles]);

  const currentTaskStyle = styles.find((style) => style.id === state.selectedNoteStyleId);

  const applyEditorItem = (item: NoteStylePrompt) => {
    setCreating(false);
    setEditorSelectedStyleId(item.id);
    setSavedItem(item);
    setDraft(draftFrom(item));
    setError(null);
    setMessage(null);
    setExternalRevision(null);
  };

  const chooseEditorItem = (item: NoteStylePrompt) => {
    if (dirty) {
      setPendingAction({ kind: 'discard-select', item });
      return;
    }
    applyEditorItem(item);
  };

  const applyStartCreate = () => {
    setCreating(true);
    setEditorSelectedStyleId('');
    setSavedItem(null);
    setDraft({ name: '', description: '', prompt: '' });
    setError(null);
    setMessage(null);
  };

  const startCreate = () => {
    if (dirty) {
      setPendingAction({ kind: 'discard-create' });
      return;
    }
    applyStartCreate();
  };

  const applyState = (next: NoteStylesState, preferredId?: string) => {
    onStateChange(next);
    const item = next.styles.find((style) => style.id === preferredId)
      ?? next.styles.find((style) => style.id === editorSelectedStyleId)
      ?? next.styles[0];
    if (item) {
      setEditorSelectedStyleId(item.id);
      setSavedItem(item);
      setDraft(draftFrom(item));
    }
    setCreating(false);
    setExternalRevision(null);
  };

  const save = async () => {
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      if (creating) {
        const next = await settingsPlatform.noteStyles.create({ ...normalizeNoteStyleDraft(draft), enabled: true }, state.revision);
        applyState(next, next.styles[next.styles.length - 1]?.id);
      } else if (savedItem) {
        const patch: UpdateNoteStylePatch = normalizeNoteStyleDraft(draft);
        const next = await settingsPlatform.noteStyles.update(savedItem.id, patch, state.revision);
        applyState(next, savedItem.id);
      }
      setMessage('提示词已保存');
    } catch (reason) {
      setError(errorMessage(reason));
    } finally {
      setSaving(false);
    }
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 's') return;
      event.preventDefault();
      if (dirty && !saving) void save();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [dirty, save, saving]);

  const toggleEnabled = async (item: NoteStylePrompt) => {
    setError(null);
    try {
      const next = await settingsPlatform.noteStyles.setEnabled(item.id, !item.enabled, state.revision);
      onStateChange(next);
      if (savedItem?.id === item.id) {
        const returned = next.styles.find((style) => style.id === item.id);
        if (returned && !dirty) {
          setSavedItem(returned);
          setDraft(draftFrom(returned));
        }
      }
    } catch (reason) {
      setError(errorMessage(reason));
    }
  };

  const restoreDefault = async () => {
    if (!savedItem || savedItem.kind !== 'builtin') return;
    try {
      const defaultItem = await settingsPlatform.noteStyles.getBuiltinDefault(savedItem.id);
      setDraft(draftFrom(defaultItem));
      setMessage('已载入默认内容，保存后生效');
      setError(null);
    } catch (reason) {
      setError(errorMessage(reason));
    }
  };

  const deleteCustomConfirmed = async (item: NoteStylePrompt) => {
    if (item.kind !== 'custom') return;
    setPendingAction(null);
    try {
      const next = await settingsPlatform.noteStyles.deleteCustom(item.id, state.revision);
      applyState(next);
      setMessage('自定义提示词已删除');
    } catch (reason) {
      setError(errorMessage(reason));
    }
  };

  const deleteCustom = () => {
    if (!savedItem || savedItem.kind !== 'custom') return;
    setPendingAction({ kind: 'delete', item: savedItem });
  };

  const confirmPendingAction = () => {
    const action = pendingAction;
    if (!action) return;
    if (action.kind === 'discard-select') {
      setPendingAction(null);
      applyEditorItem(action.item);
      return;
    }
    if (action.kind === 'discard-create') {
      setPendingAction(null);
      applyStartCreate();
      return;
    }
    void deleteCustomConfirmed(action.item);
  };

  const selectForTasks = async () => {
    if (!savedItem?.enabled) return;
    try {
      const next = await settingsPlatform.noteStyles.select(savedItem.id, state.revision);
      onStateChange(next);
      setMessage('已设为新任务默认风格');
    } catch (reason) {
      setError(errorMessage(reason));
    }
  };

  return (
    <section className="cipher-prompt-manager" aria-labelledby="cipher-prompt-title">
      <header className="cipher-prompt-header">
        <div>
          <h3 id="cipher-prompt-title">笔记风格提示词</h3>
          <p>管理新建视频提炼页面中可用的笔记风格及其生成要求。</p>
        </div>
        <button type="button" className="cipher-prompt-primary-button" onClick={startCreate}>新建自定义提示词</button>
      </header>

      <p className="cipher-prompt-current">任务当前使用：{currentTaskStyle?.name ?? '未选择'}</p>
      {error && <div className="cipher-prompt-message cipher-prompt-message--error" role="alert">{error}</div>}
      {message && <div className="cipher-prompt-message" role="status">{message}</div>}
      {externalRevision !== null && <div className="cipher-prompt-message cipher-prompt-message--warning" role="alert">服务端配置已更新，当前草稿未被覆盖。请复制草稿或刷新后重新编辑。</div>}

      <div className="cipher-prompt-layout">
        <div className="cipher-prompt-list" role="list" aria-label="笔记风格列表">
          {styles.map((item) => (
            <div className={`cipher-prompt-list-item${item.id === editorSelectedStyleId && !creating ? ' is-selected' : ''}`} role="listitem" key={item.id}>
              <button type="button" className="cipher-prompt-list-select" onClick={() => chooseEditorItem(item)} aria-current={item.id === editorSelectedStyleId && !creating ? 'true' : undefined}>
                <span className="cipher-prompt-list-title"><strong>{item.name}</strong><span>{item.kind === 'builtin' ? '内置' : '自定义'}</span></span>
                <span>{item.description}</span>
              </button>
              <label className="cipher-prompt-toggle">
                <input type="checkbox" checked={item.enabled} onChange={() => void toggleEnabled(item)} aria-label={`在新建页面显示${item.name}`} />
                <span aria-hidden>{item.enabled ? '显示' : '停用'}</span>
              </label>
            </div>
          ))}
        </div>

        <form className="cipher-prompt-editor" onSubmit={(event) => { event.preventDefault(); void save(); }}>
          <div className="cipher-prompt-editor-status">
            <strong>{creating ? '新建自定义提示词' : savedItem?.name ?? '选择提示词'}</strong>
            <span>{dirty ? '有未保存修改' : '已保存'}</span>
          </div>
          <label>风格名称<input aria-label="风格名称" value={draft.name} maxLength={40} onChange={(event) => setDraft((current) => ({ ...current, name: event.target.value }))} /></label>
          <label>卡片描述<input aria-label="卡片描述" value={draft.description} maxLength={120} onChange={(event) => setDraft((current) => ({ ...current, description: event.target.value }))} /></label>
          <label className="cipher-prompt-textarea-label">完整提示词<textarea aria-label="完整提示词" value={draft.prompt} maxLength={12000} onChange={(event) => setDraft((current) => ({ ...current, prompt: event.target.value }))} /></label>
          <div className="cipher-prompt-counter" aria-live="off">{draft.prompt.length} / 12000</div>
          <div className="cipher-prompt-actions">
            {!creating && savedItem?.enabled && savedItem.id !== state.selectedNoteStyleId && <button type="button" onClick={() => void selectForTasks()}>设为任务默认</button>}
            {!creating && savedItem?.kind === 'builtin' && <button type="button" onClick={() => void restoreDefault()}>恢复默认</button>}
            {!creating && savedItem?.kind === 'custom' && <button type="button" className="cipher-prompt-danger-button" onClick={deleteCustom}>删除</button>}
            <button type="submit" className="cipher-prompt-primary-button" disabled={!dirty || saving}>{saving ? '保存中…' : '保存提示词'}</button>
          </div>
        </form>
      </div>

      <SettingsConfirmDialog
        isOpen={pendingAction !== null}
        tone={pendingAction?.kind === 'delete' ? 'danger' : 'warning'}
        title={pendingAction?.kind === 'delete' ? '删除自定义提示词' : '放弃未保存修改'}
        description={pendingAction?.kind === 'delete'
          ? <>确定要删除“<strong>{pendingAction.item.name}</strong>”吗？历史任务中保存的提示词快照不会被删除。</>
          : '当前提示词有未保存修改。放弃后，本次编辑内容将无法恢复。'}
        confirmLabel={pendingAction?.kind === 'delete' ? '删除提示词' : '放弃修改'}
        onOpenChange={(open) => { if (!open) setPendingAction(null); }}
        onConfirm={confirmPendingAction}
      />
    </section>
  );
}
