import { getCurrentWindow } from '@tauri-apps/api/window';
import type { SettingsUnlisten } from './types';

export async function onSettingsCloseRequested(
  shouldClose: () => boolean,
): Promise<SettingsUnlisten | undefined> {
  if (!(window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) return undefined;
  const appWindow = getCurrentWindow();
  if (typeof appWindow.onCloseRequested !== 'function') return undefined;
  return appWindow.onCloseRequested((event) => {
    if (!shouldClose()) event.preventDefault();
  });
}

export const settingsWindowPlatform = { onCloseRequested: onSettingsCloseRequested } as const;
