/**
 *笔记风格选择器——用户选择想要的笔记风格（如极简、小红书风格等）。
 */

import type { NoteStyle, NoteStylePrompt } from '../lib/types';
import { enabledNoteStyles } from '../lib/noteStyles';
import ServicePicker, { type ServicePickerOption } from './ServicePicker';

type Props = {
  value: NoteStyle;
  styles: NoteStylePrompt[];
  onChange: (value: NoteStyle) => void;
  disabled?: boolean;
};

/** NoteStylePicker */
export default function NoteStylePicker({ value, styles, onChange, disabled = false }: Props) {
  const pickerOptions: ServicePickerOption[] = enabledNoteStyles(styles).map((option) => ({
    id: option.id,
    name: option.name,
    meta: option.description,
    group: option.kind === 'builtin' ? '内置风格' : '自定义风格',
  }));
  return (
    <div className="note-style-picker">
      <ServicePicker
        label="笔记风格"
        prefix="风格"
        value={value}
        options={pickerOptions}
        onSelect={onChange}
        disabled={disabled}
        searchable={false}
      />
    </div>
  );
}
