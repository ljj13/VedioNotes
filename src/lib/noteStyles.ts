/**
 * 笔记风格配置——定义 9 种可选笔记风格（极简、详细、小红书等），每种风格对应一个标签和一段 AI 提示词.
 * 被 CreateWorkspace 和 InputPanel 导入.
 */

import type { NoteStylePrompt } from './types';

const LEGACY_NOTE_STYLE_LABELS: Readonly<Record<string, string>> = {
  minimal: '精简',
  concise: '精简',
  detailed: '详细',
  tutorial: '教程',
  academic: '学术',
  xiaohongshu: '小红书',
  lifestyle: '生活向',
  'task-oriented': '任务导向',
  business: '商业风格',
  'meeting-minutes': '会议纪要',
};

export function sortNoteStyles(styles: readonly NoteStylePrompt[]): NoteStylePrompt[] {
  return [...styles].sort((left, right) => left.order - right.order || left.id.localeCompare(right.id));
}

export function enabledNoteStyles(styles: readonly NoteStylePrompt[]): NoteStylePrompt[] {
  return sortNoteStyles(styles.filter((style) => style.enabled));
}

export function normalizeNoteStyleDraft(style: Pick<NoteStylePrompt, 'name' | 'description' | 'prompt'>) {
  return {
    name: style.name.trim(),
    description: style.description.trim(),
    prompt: style.prompt.trim().replace(/\r\n/g, '\n'),
  };
}

export function isNoteStyle(value: string, styles: readonly NoteStylePrompt[] = []): boolean {
  return styles.some((style) => style.id === value);
}

export function noteStyleLabel(value: string, styles: readonly NoteStylePrompt[] = []): string {
  return styles.find((style) => style.id === value)?.name ?? LEGACY_NOTE_STYLE_LABELS[value] ?? value;
}
