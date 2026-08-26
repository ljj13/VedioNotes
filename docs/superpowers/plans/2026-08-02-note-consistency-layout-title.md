# VedioNotes Note Consistency, Library Layout, and Title Management Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. The user explicitly requested inline execution, so do not delegate to subagents.

**Goal:** Make Home recent notes and Library use the same persisted notes, stack filters and note list in one left column, and persist/edit normalized note titles.

**Architecture:** Keep SQLite `history_entries` as the single NoteRepository. Reuse `get_home_snapshot`, add revisioned title updates and a redacted `notes://changed` event, then subscribe in App and Library so successful mutations refresh all consumers.

**Tech Stack:** Rust 2021, rusqlite, Tauri 2 events/commands, React 19, TypeScript 5.8, Vitest/Testing Library, CSS Grid.

## Global Constraints

- Do not introduce a UI library or a second notes cache.
- Do not delete task history when deleting a note.
- Do not use timers/page reloads for synchronization.
- Do not modify Tauri window behavior.
- Do not run `git reset --hard`, `git clean`, commit, or push.
- Preserve all unrelated dirty-worktree changes.

---

### Task 1: Characterize the Persisted Note Repository

**Files:**
- Modify: `src-tauri/tests/history_store_test.rs`
- Modify: `src-tauri/src/history_store.rs`

**Interfaces:**
- Produces: `HistoryStore::recent(limit)`, `LibraryEntry.updated_at`, `LibraryEntry.revision`.

- [ ] Add failing tests proving deletion removes a note from `search_library` and `recent` while a linked `task_records` row survives with `note_id = NULL`.
- [ ] Add failing migration tests for `updated_at`, `revision`, and empty-title H1/source/default backfill.
- [ ] Run `cargo test --offline --test history_store_test` and confirm failures are caused by missing fields/methods.
- [ ] Add the schema migration and direct recent-note query, preserving existing non-empty titles.
- [ ] Re-run the targeted test and confirm it passes.

### Task 2: Add Transactional Rename and Title Normalization

**Files:**
- Modify: `src-tauri/tests/history_store_test.rs`
- Modify: `src-tauri/src/history_store.rs`
- Modify: `src-tauri/tests/history_store_test.rs`
- Modify: `src-tauri/src/commands.rs`

**Interfaces:**
- Produces: `normalize_note_title`, `resolve_generated_note_title`, `HistoryStore::rename(id, title, expected_revision)`.

- [ ] Add failing literal tests for trim, newline collapse, Markdown heading removal, 120 Unicode character truncation, empty rejection, updated timestamp, revision increment, FTS search update, not-found and conflict errors.
- [ ] Add failing tests proving structured result title wins and fallback never uses an export filename.
- [ ] Run targeted Rust tests and confirm the intended failures.
- [ ] Implement the minimal normalization, fallback and rename transaction.
- [ ] Re-run targeted tests and confirm all pass.

### Task 3: Add Tauri Note Mutation Contract

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/bridge.ts`
- Modify: `src/lib/types.ts`
- Test: `src/lib/bridge.notes.test.ts`

**Interfaces:**
- Produces: `rename_note`, `onNotesChanged(callback)`, `NoteChangedEvent`.

- [ ] Add a failing bridge test that asserts rename sends only `id`, `newTitle`, `expectedRevision`, and that the listener maps the redacted event payload.
- [ ] Run the bridge test and confirm missing exports fail.
- [ ] Register the command and emit `notes://changed` after committed create/delete/rename/favorite/tags/open operations.
- [ ] Add TypeScript types and bridge wrappers.
- [ ] Re-run the targeted test and Rust command tests.

### Task 4: Replace Home History Cache with HomeSnapshot

**Files:**
- Modify: `tests/ui/App.test.tsx`
- Modify: `src/App.tsx`
- Modify: `src/components/HomeWorkspace.tsx`
- Modify: `src/components/HomeWorkspace.test.tsx`

**Interfaces:**
- Consumes: `getHomeSnapshot`, `onNotesChanged`.
- Produces: App-level authoritative `homeSnapshot` state.

- [ ] Add a failing App test where task history contains a ghost record but `get_home_snapshot.recentNotes` is empty; assert Home shows the empty state and zero notes.
- [ ] Add a failing event test proving `notes://changed` reloads the Home snapshot.
- [ ] Run the App tests and confirm failures come from `list_history` usage.
- [ ] Replace `historyOverview` with `homeSnapshot`; refresh it at startup, task completion and note-change events.
- [ ] Update the empty copy to “暂无最近笔记 / 完成一次提炼后，这里会显示最近保存的笔记。”
- [ ] Re-run App and Home tests.

### Task 5: Recompose the Library and Add Rename UI

**Files:**
- Modify: `src/components/LibraryWorkspace.test.tsx`
- Modify: `src/components/LibraryWorkspace.tsx`
- Modify: `src/styles/app.css`
- Modify: `src/styles/concept-workbench.css`

**Interfaces:**
- Consumes: `renameNote`, `onNotesChanged`.

- [ ] Add a failing DOM test proving filters and the one note-list element share `.library-sidebar` and precede the reader.
- [ ] Add failing tests for edit activation, Enter save, Escape cancel, empty-title validation, save failure retaining draft, success updating list/reader/inspector, and event-triggered reload.
- [ ] Run the component test and confirm the intended failures.
- [ ] Add the left-column wrapper without duplicating either child; update responsive Grid and internal list scrolling.
- [ ] Add title draft/save/error states and keyboard behavior, passing only id/title/revision.
- [ ] On deletion refresh the query, select the next existing note or clear the detail, and notify App through the backend event.
- [ ] Re-run the component tests.

### Task 6: Static Contracts and Full Regression

**Files:**
- Create: `tests/static/note-consistency-contract.test.mjs`
- Modify only failing files directly related to this feature.

**Interfaces:**
- Verifies command registration, HomeSnapshot use, no localStorage note list, one list instance, safe Markdown, event and rename payload boundaries.

- [ ] Write the executable static gate and first run it against the pre-fix source to record failure.
- [ ] Complete any missing production wiring required by the gate.
- [ ] Run `npm test`.
- [ ] Run every `tests/static/*.mjs` script.
- [ ] Run `npm run build`.
- [ ] Run `cargo check --offline --jobs 1` and `cargo test --offline --jobs 1` using the bundled Cargo path.

### Task 7: Release and Real Tauri Evidence

**Files:**
- Create: `scripts/note-consistency-visual-probe.mjs`
- Create: `scripts/note-consistency-persistence-probe.mjs`
- Create: `outputs/note-consistency-evidence/*`

**Interfaces:**
- Produces screenshots, getBoundingClientRect JSON, isolated SQLite query JSON, restart persistence JSON, final report.

- [ ] Build release with `npm run tauri -- build --no-bundle` and bundled Cargo on PATH.
- [ ] Launch the release EXE with isolated APPDATA/LOCALAPPDATA and connect through WebView2 CDP.
- [ ] Create three fixture notes through the real app/backend boundary; delete one and verify Home updates immediately.
- [ ] Delete all, verify Home zero/empty state, restart the EXE and verify it remains empty while task records remain.
- [ ] Create a note with a structured title, rename it in the UI, restart and confirm the new title persists while Markdown is byte-identical.
- [ ] Capture 1536, 1366, 1024 and narrow layouts; assert no horizontal overflow and list-only scrolling.
- [ ] Record EXE path, timestamp, size and SHA-256 in `outputs/note-consistency-evidence/final-report.md`.

