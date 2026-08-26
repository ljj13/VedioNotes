let settingsDirty = false;

export function setSettingsUnsavedChanges(value: boolean) {
  settingsDirty = value;
}

export function hasSettingsUnsavedChanges() {
  return settingsDirty;
}

export function confirmSettingsNavigation(): boolean {
  return !settingsDirty || window.confirm('提示词有未保存修改，确定放弃并离开吗？');
}
