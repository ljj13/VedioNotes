/**
 *"提炼结果"页面组件——任务完成后展示 AI 生成的笔记。
 * * 显示核心结论、关键依据、启示/行动，并支持导出和朗读。
 */

import { useEffect, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import type { AppError, CapabilityStatus, Distillation } from '../lib/types';
import { copyMarkdownResult, generateNoteImage, getCapabilityStatus, synthesizeSpeech } from '../lib/bridge';
import ResultPanel from './ResultPanel';

type Props = {
  distillation: Distillation;
  savedPath: string | null;
  transcriptionService: string;
  summaryService: string;
  onSavedPathChanged: (path: string) => void;
  onOpenLibrary: () => void;
  onNewTask: () => void;
  onCopy?: (content: string) => Promise<void> | void;
};

/** ResultWorkspace */
export default function ResultWorkspace({
  distillation,
  savedPath,
  transcriptionService,
  summaryService,
  onSavedPathChanged,
  onOpenLibrary,
  onNewTask,
  onCopy,
}: Props) {
  const [copyState, setCopyState] = useState<'idle' | 'copied' | 'error'>('idle');
  const [metadataOpen, setMetadataOpen] = useState(false);
  const [capabilityStatus, setCapabilityStatus] = useState<CapabilityStatus | null>(null);
  const [capabilityChecked, setCapabilityChecked] = useState(false);
  const [capabilityBusy, setCapabilityBusy] = useState<'tts' | 'image' | null>(null);
  const [capabilityMessage, setCapabilityMessage] = useState<CapabilityFeedbackMessage | null>(null);
  const [audioUrl, setAudioUrl] = useState<string | null>(null);
  const [coverUrl, setCoverUrl] = useState<string | null>(null);
  const [savingAs, setSavingAs] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const sections = distillation.schema_version === 1 && distillation.markdown ? [
    { id: 'result-markdown', label: '完整笔记' },
    ...(distillation.transcript ? [{ id: 'result-transcript', label: '完整转写' }] : []),
  ] : [
    { id: 'result-conclusion', label: '核心结论' },
    { id: 'result-evidence', label: '关键依据' },
    { id: 'result-actions', label: '启示/行动' },
    ...(distillation.transcript ? [{ id: 'result-transcript', label: '完整转写' }] : []),
  ];
  const markdown = serializeDistillation(distillation);

  useEffect(() => {
    if (!metadataOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setMetadataOpen(false);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [metadataOpen]);

  useEffect(() => {
    let active = true;
    void getCapabilityStatus()
      .then((next) => { if (active) setCapabilityStatus(next); })
      .catch(() => { if (active) setCapabilityStatus(null); })
      .finally(() => { if (active) setCapabilityChecked(true); });
    return () => { active = false; };
  }, []);

  const handleCopy = async () => {
    setCopyState('idle');
    try {
      if (onCopy) await onCopy(markdown);
      else await navigator.clipboard.writeText(markdown);
      setCopyState('copied');
    } catch {
      setCopyState('error');
    }
  };

  const readAloud = async () => {
    if (capabilityBusy) return;
    setCapabilityBusy('tts'); setCapabilityMessage(null);
    try { const path = await synthesizeSpeech(markdown); setAudioUrl(convertFileSrc(path)); setCapabilityMessage({ tone: 'success', text: '朗读文件已生成' }); }
    catch (reason) { setCapabilityMessage(capabilityFailure(reason, '朗读生成失败，请检查语音服务配置。')); }
    finally { setCapabilityBusy(null); }
  };

  const createCover = async () => {
    if (capabilityBusy) return;
    setCapabilityBusy('image'); setCapabilityMessage(null);
    try { const path = await generateNoteImage(`为下面的视频笔记生成简洁、清晰的封面：${distillation.core_conclusion}`); setCoverUrl(convertFileSrc(path)); setCapabilityMessage({ tone: 'success', text: '笔记封面已生成' }); }
    catch (reason) { setCapabilityMessage(capabilityFailure(reason, '封面生成失败，请检查作图服务配置。')); }
    finally { setCapabilityBusy(null); }
  };

  const ttsReady = Boolean(capabilityStatus?.tts.enabled && capabilityStatus.tts.configured && capabilityStatus.tts.credentialReady);
  const imageReady = Boolean(capabilityStatus?.image.enabled && capabilityStatus.image.configured && capabilityStatus.image.credentialReady);

  const handleSectionNavigation = (sectionId: string) => {
    const target = document.getElementById(sectionId);
    if (!target) return;
    if (target instanceof HTMLDetailsElement) target.open = true;
    target.scrollIntoView({ behavior: 'smooth', block: 'start' });
  };

  const handleSaveAs = async () => {
    if (!savedPath || savingAs) return;
    setSaveError(null);
    setSavingAs(true);
    try {
      const destination = await save({
        defaultPath: savedPath,
        filters: [{ name: 'Markdown', extensions: ['md'] }],
      });
      if (!destination) return;
      const copiedPath = await copyMarkdownResult(savedPath, destination);
      onSavedPathChanged(copiedPath);
    } catch (reason) {
      const error = reason as Partial<AppError> | Error | null;
      setSaveError(error?.message || '无法复制 Markdown 文件。');
    } finally {
      setSavingAs(false);
    }
  };

  return (
    <section className="result-workspace" aria-labelledby="result-workspace-title">
      <header className="result-workspace-header">
        <div>
          <span className="workspace-eyebrow">RESULT</span>
          <h1 id="result-workspace-title">提炼结果</h1>
          <p>结构化笔记已经生成并写入本地工作区。</p>
        </div>
        <div className="result-workspace-actions">
          <button type="button" className="secondary-action" onClick={handleCopy}>{copyState === 'copied' ? '已复制' : '复制全文'}</button>
          {capabilityChecked && <button type="button" className="secondary-action" disabled={!ttsReady || capabilityBusy !== null} title={ttsReady ? '使用已配置的语音服务生成朗读' : '请先在 AI 接入中启用并配置语音服务'} onClick={() => void readAloud()}>{capabilityBusy === 'tts' ? '生成中…' : '朗读当前笔记'}</button>}
          {capabilityChecked && <button type="button" className="secondary-action" disabled={!imageReady || capabilityBusy !== null} title={imageReady ? '使用已配置的作图服务生成封面' : '请先在 AI 接入中启用并配置作图服务'} onClick={() => void createCover()}>{capabilityBusy === 'image' ? '生成中…' : '生成笔记封面'}</button>}
          <button type="button" className="secondary-action result-metadata-trigger" aria-expanded={metadataOpen} aria-controls="result-metadata-drawer" onClick={() => setMetadataOpen(true)}>查看结果信息</button>
          <button type="button" className="primary-action" onClick={onOpenLibrary}>打开笔记库</button>
        </div>
        {copyState === 'error' && <span className="copy-result-error" role="alert">无法写入剪贴板，请重试。</span>}
        {capabilityMessage && (
          <div className={`result-capability-message is-${capabilityMessage.tone}`} role={capabilityMessage.tone === 'success' ? 'status' : 'alert'}>
            <strong>{capabilityMessage.text}</strong>
            {capabilityMessage.recovery && <small>{capabilityMessage.recovery}</small>}
          </div>
        )}
      </header>

      {(audioUrl || coverUrl) && <section className="result-generated-assets" aria-label="生成的笔记资源">
        {audioUrl && <audio controls aria-label="当前笔记朗读" src={audioUrl} />}
        {coverUrl && <img src={coverUrl} alt="生成的笔记封面" />}
      </section>}

      <div className="result-workspace-layout">
        <nav className="result-toc" aria-label="文章目录">
          <span className="workspace-eyebrow">CONTENTS</span>
          <h2>文章目录</h2>
          {sections.map((section) => <button key={section.id} type="button" onClick={() => handleSectionNavigation(section.id)}>{section.label}</button>)}
        </nav>
        <article className="result-reading-pane" aria-label="提炼笔记正文">
          <ResultPanel distillation={distillation} />
        </article>
        <button type="button" className={`result-metadata-scrim ${metadataOpen ? 'is-open' : ''}`} aria-label="关闭结果信息抽屉" onClick={() => setMetadataOpen(false)} />
        <aside
          id="result-metadata-drawer"
          className={`result-metadata ${metadataOpen ? 'is-open' : ''}`}
          aria-label={metadataOpen ? '结果信息抽屉' : '结果信息'}
          role={metadataOpen ? 'dialog' : undefined}
          aria-modal={metadataOpen ? true : undefined}
        >
          <button type="button" className="result-metadata-close" aria-label="关闭结果信息" onClick={() => setMetadataOpen(false)}><CloseIcon /></button>
          <span className="workspace-eyebrow">DETAILS</span>
          <h2>结果信息</h2>
          <dl>
            <div><dt>转写服务</dt><dd>{transcriptionService}</dd></div>
            <div><dt>总结服务</dt><dd>{summaryService}</dd></div>
            <div><dt>关键依据</dt><dd>{distillation.key_evidence.length} 条</dd></div>
            <div className="result-local-file">
              <dt>本地文件</dt>
              <dd>
                <span className={`result-local-file-status ${savedPath ? 'is-saved' : ''}`}>{savedPath ? '已保存' : '待保存'}</span>
                {savedPath && <code className="result-local-file-path" title={savedPath}>{savedPath}</code>}
                {savedPath && <button type="button" className="secondary-action result-save-as" onClick={() => void handleSaveAs()} disabled={savingAs}>{savingAs ? '正在保存…' : '另存为'}</button>}
                {saveError && <span role="alert" className="save-as-error">{saveError}</span>}
              </dd>
            </div>
          </dl>
          <button type="button" className="secondary-action result-new-task" onClick={onNewTask}>提炼新视频</button>
        </aside>
      </div>
    </section>
  );
}

/** serializeDistillation */
export function serializeDistillation(distillation: Distillation) {
  if (distillation.schema_version === 1 && distillation.markdown) return distillation.markdown;
  const evidence = distillation.key_evidence.map((item) => `- ${item.text}`).join('\n');
  const actions = distillation.implications.map((item) => `- ${item}`).join('\n');
  return [
    '# 核心结论',
    distillation.core_conclusion,
    '## 关键依据',
    evidence,
    '## 启示/行动',
    actions,
    ...(distillation.transcript ? ['## 完整转写', distillation.transcript] : []),
  ].join('\n\n');
}

type CapabilityFeedbackMessage = {
  tone: 'success' | 'warning';
  text: string;
  recovery?: string;
};

function capabilityFailure(reason: unknown, fallback: string): CapabilityFeedbackMessage {
  const candidate = reason && typeof reason === 'object' ? reason as Partial<AppError> : null;
  const message = typeof candidate?.message === 'string' && candidate.message.trim() ? candidate.message.trim() : fallback;
  const recovery = typeof candidate?.recovery === 'string' && candidate.recovery.trim() ? candidate.recovery.trim() : '请检查当前能力配置后重试。';
  return { tone: 'warning', text: message, recovery };
}

/** CloseIcon */
function CloseIcon() {
  return <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18" /></svg>;
}
