import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const migration = readFileSync(resolve('src-tauri/src/storage_migration.rs'), 'utf8');
const commands = readFileSync(resolve('src-tauri/src/commands.rs'), 'utf8');
const dialog = readFileSync(resolve('src/features/storage/StorageMigrationDialog.tsx'), 'utf8');

const progressBody = migration.match(/pub struct StorageMigrationProgress \{([\s\S]*?)\n\}/)?.[1] ?? '';
for (const forbidden of ['source', 'target', 'path', 'file_name', 'message']) {
  assert.doesNotMatch(progressBody, new RegExp(`\\b${forbidden}\\b`, 'i'), `progress payload leaks ${forbidden}`);
}
for (const required of ['processed_files', 'total_files', 'processed_bytes', 'total_bytes', 'cancellable']) {
  assert.match(progressBody, new RegExp(`\\b${required}\\b`), `progress payload lacks redacted counter ${required}`);
}

assert.match(commands, /emit\("storage-migration:\/\/progress", progress\)/, 'backend must emit only the redacted progress object');
assert.doesNotMatch(commands, /storage-migration:\/\/progress"\s*,\s*&?plan/, 'private migration plans must never be emitted as progress');
assert.doesNotMatch(dialog, /console\.(?:log|warn|error)/, 'directory plans must not be written to the WebView console');

const sentinels = [
  String.raw`D:\PRIVATE_STORAGE_SENTINEL\User Notes\secret-name.md`,
  String.raw`\\private-server\VedioNotes\PROMPT_SENTINEL_PRIVATE_TEXT`,
];
for (const sentinel of sentinels) {
  assert.doesNotMatch(migration, new RegExp(sentinel.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')), 'privacy sentinel leaked into production source');
  assert.doesNotMatch(commands, new RegExp(sentinel.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')), 'privacy sentinel leaked into command/log source');
}

console.log('storage-migration-privacy: pass (progress is counter-only; plans are not logged or emitted)');
