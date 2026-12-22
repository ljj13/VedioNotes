/**
 *CipherTalk 风格设置settings模块——VedioNotes 的设置页面 UI 组件。
 */

import { lazy, Suspense } from 'react';
import type { SettingsEntryProps } from './settingsTypes';

const LegacySettingsWorkspace = lazy(() => import('../../components/SettingsWorkspace'));

let cipherSettingsModule: ReturnType<typeof importCipherSettings> | null = null;

function importCipherSettings() {
  return import('./CipherSettingsShell');
}

function loadCipherSettings() {
  cipherSettingsModule ??= importCipherSettings();
  return cipherSettingsModule;
}

const CipherSettingsShell = lazy(loadCipherSettings);

/** Warm the settings chunk after the main workbench has rendered. */
export function preloadSettings() {
  return loadCipherSettings().then(() => undefined);
}

/** SettingsEntry */
export default function SettingsEntry({
  implementation: override,
  ...props
}: SettingsEntryProps & { implementation?: 'legacy' | 'cipher' }) {
  const implementation = override
    ?? (import.meta.env.VITE_SETTINGS_IMPLEMENTATION === 'legacy' ? 'legacy' : 'cipher');
  const fallback = <div className="cipher-settings-root settings-loading-state" role="status">正在加载设置…</div>;
  if (implementation === 'legacy') {
    return (
      <Suspense fallback={fallback}>
        <LegacySettingsWorkspace {...props} />
      </Suspense>
    );
  }
  return (
    <Suspense fallback={fallback}>
      <CipherSettingsShell {...props} />
    </Suspense>
  );
}
