/**
 * 关于页适配层——封装应用版本/组件状态获取和本地目录打开.
 * 被 AboutTab 引用.
 */

import { openUrl } from '@tauri-apps/plugin-opener';
import {
  checkForUpdate,
  getAboutSnapshot,
  openAppDataDirectory,
  openExportDirectory,
  openLogDirectory,
  openDocumentation,
} from '../../lib/bridge';

async function openExternal(url: string): Promise<void> {
  await openUrl(url);
}

export const aboutPlatform = {
  getAboutSnapshot,
  checkForUpdate,
  openAppDataDirectory,
  openExportDirectory,
  openLogDirectory,
  openDocumentation,
  openExternal,
} as const;
