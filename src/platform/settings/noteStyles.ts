import {
  createNoteStyle,
  deleteCustomNoteStyle,
  getBuiltinNoteStyleDefault,
  listNoteStyles,
  onNoteStylesChanged,
  restoreBuiltinNoteStyle,
  selectNoteStyle,
  setNoteStyleEnabled,
  updateNoteStyle,
} from '../../lib/bridge';
import type { CreateNoteStyleInput, UpdateNoteStylePatch } from '../../lib/types';

export const noteStylesPlatform = {
  list: listNoteStyles,
  getBuiltinDefault: getBuiltinNoteStyleDefault,
  create: (input: CreateNoteStyleInput, expectedRevision: number) => createNoteStyle(input, expectedRevision),
  update: (id: string, patch: UpdateNoteStylePatch, expectedRevision: number) => updateNoteStyle(id, patch, expectedRevision),
  setEnabled: (id: string, enabled: boolean, expectedRevision: number) => setNoteStyleEnabled(id, enabled, expectedRevision),
  restoreBuiltin: (id: string, expectedRevision: number) => restoreBuiltinNoteStyle(id, expectedRevision),
  deleteCustom: (id: string, expectedRevision: number) => deleteCustomNoteStyle(id, expectedRevision),
  select: (id: string, expectedRevision: number) => selectNoteStyle(id, expectedRevision),
  onChanged: onNoteStylesChanged,
} as const;
