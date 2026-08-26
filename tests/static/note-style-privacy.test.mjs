import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const commands = readFileSync('src-tauri/src/commands.rs', 'utf8');
const distillation = readFileSync('src-tauri/src/services/distillation.rs', 'utf8');
const promptManager = readFileSync('src/features/settings/components/PromptManagerPanel.tsx', 'utf8');

assert.match(commands, /NoteStylesChangedEvent\s*\{\s*revision:\s*state\.revision/s);
assert.doesNotMatch(commands, /NoteStylesChangedEvent\s*\{[^}]*(?:prompt|transcript|api_key|secret)/is);
assert.doesNotMatch(commands, /(?:println!|dbg!|tracing::\w+!)[^\n]*(?:prompt_snapshot|note_style_prompt|transcript)/i);
assert.doesNotMatch(distillation, /(?:println!|dbg!|tracing::\w+!)[^\n]*(?:body|prompt|transcript)/i);
assert.doesNotMatch(promptManager, /localStorage|sessionStorage/);
assert.match(distillation, /NOTE_RESULT_REPAIR_FAILED/);
const repairError = distillation.slice(
  distillation.indexOf('NOTE_RESULT_REPAIR_FAILED'),
  distillation.indexOf('fn first_balanced_json_object'),
);
assert.doesNotMatch(repairError, /format!|\{body\}|\{candidate\}/);

console.log('Note-style privacy: pass (revision-only events, no prompt/transcript logging, no browser storage)');
