import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const app = read('src/App.tsx');
const library = read('src/components/LibraryWorkspace.tsx');
const bridge = read('src/lib/bridge.ts');
const css = `${read('src/styles/app.css')}\n${read('src/styles/concept-workbench.css')}`;

assert.match(app, /getHomeSnapshot/);
assert.doesNotMatch(app, /listHistory\(/, 'Home recent notes must not come from task/history snapshots');
assert.match(app, /onNotesChanged/);
assert.match(library, /className="library-sidebar"/);
assert.equal((library.match(/aria-label="笔记列表"/g) ?? []).length, 1);
assert.match(library, /<SafeMarkdown content=/);
assert.match(library, /renameNote\(selected\.id, titleDraft, selected\.revision\)/);
assert.doesNotMatch(library, /localStorage/);
assert.match(bridge, /invoke<LibraryEntry>\('rename_note', \{ id, newTitle, expectedRevision \}\)/);
assert.match(bridge, /listen<NoteChangedEvent>\('notes:\/\/changed'/);
assert.match(css, /\.library-layout[^}]*grid-template-columns:[^;]*minmax\(235px, 285px\)[^;]*minmax\(420px, 1fr\)[^;]*minmax\(210px, 250px\)/s);
assert.match(css, /\.library-entry-list[^}]*overflow:\s*auto/s);

console.log('note-consistency-contract: pass (12 assertions)');
