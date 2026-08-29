/**
 *应用组件——ResultPanel 页面/功能对应的 React UI 组件。
 */

import { convertFileSrc } from '@tauri-apps/api/core';
import type { Distillation } from '../lib/types';
import SafeMarkdown from './SafeMarkdown';

interface Props {
  distillation: Distillation;
}

/** ResultPanel */
export default function ResultPanel({
  distillation,
}: Props) {
  return (
    <div className="result-panel">
      {distillation.schema_version === 1 && distillation.markdown ? (
        <section className="result-section result-markdown-section" id="result-markdown" aria-label="完整 Markdown 笔记">
          <SafeMarkdown content={distillation.markdown} />
        </section>
      ) : <>
      {/* Core conclusion */}
      <section className="result-section" id="result-conclusion">
        <h2 className="section-title">核心结论</h2>
        <p className="section-content">{distillation.core_conclusion}</p>
      </section>

      {/* Key evidence */}
      <section className="result-section" id="result-evidence">
        <h2 className="section-title">关键依据</h2>
        <ul className="evidence-list">
          {distillation.key_evidence.map((item, i) => (
            <li key={i} className="evidence-item"><span>{item.text}</span>{item.timestamp_seconds !== undefined && <Timestamp sourceUrl={item.source_url} seconds={item.timestamp_seconds} />}{item.source_url && <a href={item.source_url} className="evidence-source">来源</a>}{item.screenshot_path && <img src={convertFileSrc(item.screenshot_path)} alt={`${item.text} 截图`} className="evidence-thumbnail" />}</li>
          ))}
        </ul>
      </section>

      {/* Implications */}
      <section className="result-section" id="result-actions">
        <h2 className="section-title">启示/行动</h2>
        <ul className="implications-list">
          {distillation.implications.map((item, i) => (
            <li key={i}>{item}</li>
          ))}
        </ul>
      </section>
      </>}

      {/* Transcript (collapsible) */}
      {distillation.transcript && (
        <details className="transcript-details" id="result-transcript">
          <summary>完整转写</summary>
          <pre className="transcript-content">{distillation.transcript}</pre>
        </details>
      )}

    </div>
  );
}

/** formatTimestamp */
function formatTimestamp(seconds: number): string { return `${Math.floor(seconds / 60).toString().padStart(2, '0')}:${Math.floor(seconds % 60).toString().padStart(2, '0')}`; }

/** Timestamp */
function Timestamp({ sourceUrl, seconds }: { sourceUrl?: string; seconds: number }) {
  const href = timestampUrl(sourceUrl, seconds);
  return href ? <a href={href} className="evidence-time">{formatTimestamp(seconds)}</a> : <span className="evidence-time">{formatTimestamp(seconds)}</span>;
}

/** timestampUrl */
function timestampUrl(sourceUrl: string | undefined, seconds: number): string | null {
  if (!sourceUrl) return null;
  try {
    const url = new URL(sourceUrl);
    const host = url.hostname.toLowerCase();
    const isBilibili = host === 'bilibili.com' || host.endsWith('.bilibili.com') || host === 'b23.tv';
    const isYouTube = host === 'youtube.com' || host.endsWith('.youtube.com') || host === 'youtu.be';
    if (!isBilibili && !isYouTube) return null;
    url.searchParams.set('t', isYouTube ? `${seconds}s` : String(seconds));
    return url.toString();
  } catch { return null; }
}
