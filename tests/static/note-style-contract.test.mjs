import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (path) => readFileSync(path, 'utf8');
const preferences = read('src-tauri/src/preferences.rs');
const commands = read('src-tauri/src/commands.rs');
const taskStore = read('src-tauri/src/task_store.rs');
const aiTab = read('src/features/settings/tabs/AiAccessTab.tsx');
const input = read('src/components/InputPanel.tsx');
const safeMarkdown = read('src/components/SafeMarkdown.tsx');
const settingsStyles = read('src/styles/cipher-settings.css');
const promptStyles = settingsStyles.match(/\/\* Prompt management:[\s\S]*?(?=@container settings-panel \(max-width: 860px\))/)?.[0] ?? '';

assert.match(preferences, /PREFERENCES_SCHEMA_VERSION:\s*u32\s*=\s*2/);
assert.match(preferences, /note_styles/);
assert.match(preferences, /selected_note_style_id/);
assert.match(commands, /note-styles:\/\/changed/);
assert.match(commands, /NoteStylesChangedEvent\s*\{\s*revision:/s);
assert.doesNotMatch(commands, /NoteStylesChangedEvent\s*\{[^}]*prompt/s);
assert.match(commands, /task_prompt_snapshot\(/);
assert.match(taskStore, /note_style_prompt_sha256/);
assert.match(taskStore, /system_prompt_version/);
assert.match(taskStore, /output_schema_version/);
assert.match(input, /note_style_id/);
assert.match(aiTab, /提示词/);
assert.doesNotMatch(aiTab, /label:\s*['"]作图['"]/);
assert.doesNotMatch(safeMarkdown, /dangerouslySetInnerHTML/);
assert.match(safeMarkdown, /protocol === 'http:' \|\| protocol === 'https:'/);
assert.match(
  settingsStyles,
  /@container settings-panel \(max-width: 860px\)\s*\{[\s\S]*?\.cipher-prompt-layout\s*\{\s*grid-template-columns:\s*minmax\(0,\s*1fr\);/,
);
assert.match(promptStyles, /background:\s*var\(--surface\)/);
assert.match(promptStyles, /color:\s*var\(--text\)/);
assert.doesNotMatch(promptStyles, /background:\s*#fff\b/i);

console.log('Note-style contract: pass (schema v2, revision event, immutable task audit, prompt UI, safe Markdown, responsive and theme-safe layout)');
