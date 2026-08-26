import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const read = (path) => readFileSync(resolve(path), 'utf8');
const layout = read('src-tauri/src/storage_layout.rs');
const migration = read('src-tauri/src/storage_migration.rs');
const commands = read('src-tauri/src/commands.rs');
const data = read('src-tauri/src/data_management.rs');
const diagnostics = read('src-tauri/src/diagnostics.rs');
const preferences = read('src-tauri/src/preferences.rs');
const lib = read('src-tauri/src/lib.rs');
const root = read('src/features/storage/StorageRoot.tsx');
const context = read('src/features/storage/storageContext.tsx');
const migrationCss = read('src/features/storage/storage-migration.css');

assert.match(layout, /parent\.join\("VedioNotesData"\)/, 'portable root must be beside the executable');
assert.match(layout, /root\.join\("AppData"\)/, 'AppData default is missing');
assert.match(layout, /root\.join\("Markdown"\)/, 'Markdown default is missing');
assert.match(layout, /root\.join\("Logs"\)/, 'Logs default is missing');
assert.match(commands, /storage-migration:\/\/progress/, 'Tauri migration progress event is missing');
assert.match(migration, /"STORAGE_PLAN_EXPIRED"/, 'one-time migration plan expiry is missing');
assert.match(migration, /PRAGMA integrity_check/, 'SQLite validation is missing');
assert.match(migration, /DeletingSource|DeletePending/, 'post-validation source deletion recovery is missing');
assert.match(context, /requestRestoreDefault[\s\S]*requestMigration/, 'restore default must use the migration plan flow');
assert.match(root, /storage_setup_required/, 'setup-required must block normal application mounting');
assert.match(root, /requestLegacyMigration/, 'legacy migration prompt is missing');
assert.match(migrationCss, /\.storage-migration-dialog\s*\{[^}]*max-height:\s*calc\(100vh - 32px\)[^}]*margin-block:\s*auto/s, 'migration dialog must remain vertically visible and centered');

for (const [name, source] of Object.entries({ commands, data, diagnostics })) {
  assert.doesNotMatch(source, /dirs::video_dir\(\)/, `${name} must not select the system Videos directory`);
  assert.doesNotMatch(source, /app\.path\(\)\.app_data_dir\(\)/, `${name} must use injected storage roots`);
  assert.doesNotMatch(source, /std::env::temp_dir\(\)/, `${name} must not place task media in the system temp directory`);
}

assert.equal((preferences.match(/dirs::video_dir\(\)/g) ?? []).length, 1, 'only the explicit legacy Markdown resolver may inspect Videos');
assert.match(preferences, /resolve_legacy_markdown_output_dir[\s\S]*dirs::video_dir\(\)/, 'Videos lookup must remain isolated to legacy discovery');
assert.equal((lib.match(/app\.path\(\)\.app_data_dir\(\)/g) ?? []).length, 1, 'only legacy discovery may inspect Tauri app-data');
assert.match(lib, /discover pre-portable legacy data[\s\S]*app\.path\(\)\.app_data_dir\(\)/, 'Tauri app-data lookup must be documented and isolated');

console.log('storage-migration-contract: pass (portable roots, confirmation, validation, recovery, no runtime system defaults)');
