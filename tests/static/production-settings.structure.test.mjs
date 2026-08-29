/** production-settings.structure.test 测试 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const read = (path) => readFileSync(resolve(path), 'utf8')
const settings = read('src/components/SettingsWorkspace.tsx')
const aiSettings = read('src/components/settings/AiAccessSettings.tsx')
const senseVoice = read('src/components/SenseVoiceManager.tsx')
const select = read('src/components/StyledSelect.tsx')
const searchableCombobox = read('src/components/SearchableCombobox.tsx')
const sidebar = read('src/components/WorkbenchSidebar.tsx')
const shell = read('src/components/WorkbenchShell.tsx')
const css = read('src/styles/app.css')
const navigation = read('src/lib/workbenchNavigation.ts')

for (const section of ['appearance', 'transcription', 'ai', 'data', 'about']) {
  assert.match(settings, new RegExp(`id: '${section}'`), `settings section ${section} exists`)
  assert.match(navigation, new RegExp(`'${section}'`), `navigation accepts ${section}`)
}
for (const mode of ['CPU 模式', 'GPU 模式', '在线模式']) assert.ok(settings.includes(mode), `${mode} exists`)
for (const mode of ['大模型', '向量', '重排', '联网', '语音', '作图', '本地智能体']) assert.ok(aiSettings.includes(mode), `${mode} exists`)
assert.ok(senseVoice.includes('SenseVoice 本地模型'), 'CPU mode is SenseVoice')
assert.ok(settings.includes('LocalModelManager'), 'GPU mode keeps local model manager')
assert.ok(settings.includes('CudaRuntimeManager'), 'GPU mode keeps CUDA manager')
assert.ok(aiSettings.includes('ProfileManager'), 'operational provider management stays connected')
assert.ok(settings.includes("setActiveProfile('transcription'"), 'online transcription selection calls the backend')
assert.ok(aiSettings.includes('getSummaryProviderCatalog'), 'summary provider catalog loads from the backend')
assert.ok(aiSettings.includes('saveAndActivateCatalogSummaryProfile'), 'summary provider and model save atomically')
assert.ok(!aiSettings.includes("setActiveProfile('summary'"), 'summary catalog selection remains a draft until save')

assert.match(select, /role="listbox"/, 'finite dropdown renders a listbox')
assert.match(select, /role="option"/, 'finite dropdown renders semantic options')
assert.match(searchableCombobox, /role="combobox"/, 'catalog dropdown renders a searchable combobox')
assert.match(searchableCombobox, /role="listbox"/, 'catalog dropdown renders a semantic listbox')
assert.match(searchableCombobox, /aria-disabled/, 'ineligible catalog models expose disabled state')
for (const key of ['ArrowDown', 'ArrowUp', 'Home', 'End', 'Enter', 'Escape']) assert.ok(select.includes(key), `dropdown supports ${key}`)
assert.match(css, /\.styled-select-menu\s*\{[^}]*border-radius:\s*16px/s, 'dropdown menu has custom rounded styling')
assert.match(css, /\.styled-select-option\[aria-selected='true'\]/, 'selected dropdown option has a visible state')

assert.doesNotMatch(shell, /WorkbenchTopbar/, 'redundant top bar is removed from the production shell')
assert.match(css, /grid-template-columns:\s*220px minmax\(0, 1fr\)/, 'expanded sidebar is 220px')
assert.match(css, /sidebar-collapsed[^}]*grid-template-columns:\s*88px/, 'collapsed sidebar is 88px')
assert.match(css, /is-collapsed \.sidebar-label[^}]*max-width:\s*0/, 'collapsed sidebar removes label width')
assert.match(sidebar, /ready-dot/, 'collapsed sidebar keeps the service status dot')

// ---- Cipher settings structure (new transplant) ----
const cipherEntry = read('src/features/settings/SettingsEntry.tsx')
const cipherShell = read('src/features/settings/CipherSettingsShell.tsx')
const cipherCss = read('src/styles/cipher-settings.css')
const conceptCss = read('src/styles/concept-workbench.css')
const sourceManifest = read('src/features/settings/sourceManifest.ts')
const app = read('src/App.tsx')
const cipherAi = read('src/features/settings/tabs/AiAccessTab.tsx')
const cipherData = read('src/features/settings/tabs/DataManagementTab.tsx')
const cipherConfirmDialog = read('src/features/settings/components/SettingsConfirmDialog.tsx')
const cipherConfirmCss = read('src/features/settings/components/settings-confirm-dialog.css')

assert.match(cipherEntry, /'legacy' \? 'legacy' : 'cipher'/, 'SettingsEntry defaults to cipher')
assert.match(cipherShell, /settings-page/, 'CipherSettingsShell preserves CipherTalk settings-page class')
assert.match(cipherShell, /settings-tabs/, 'CipherSettingsShell preserves CipherTalk settings-tabs class')
assert.match(cipherShell, /settings-body/, 'CipherSettingsShell preserves CipherTalk settings-body scroll container')
assert.doesNotMatch(app, /settings-ciphertalk\.css/, 'App no longer globally imports the legacy settings approximation')
assert.match(cipherAi, /<Select/, 'AI settings use source HeroUI Select composition')
assert.match(cipherAi, /<ListBox/, 'AI settings use source HeroUI ListBox composition')
for (const slotClass of [
  'cipher-settings-select',
  'cipher-settings-select-trigger',
  'cipher-settings-select-popover',
  'cipher-settings-select-listbox',
  'cipher-settings-select-option',
  'cipher-settings-select-option-indicator',
]) {
  assert.ok(cipherAi.includes(slotClass), `AI settings expose explicit ${slotClass} slot class`)
  assert.ok(cipherCss.includes(slotClass), `cipher CSS styles explicit ${slotClass} slot class`)
}
for (const slotClass of ['cipher-settings-select', 'cipher-settings-select-trigger', 'cipher-settings-select-popover', 'cipher-settings-select-listbox', 'cipher-settings-select-option']) {
  assert.ok(cipherData.includes(slotClass), `data settings expose explicit ${slotClass} slot class`)
}
assert.doesNotMatch(cipherCss, /(^|,)\s*\[data-slot=/m, 'settings dropdown skin must not use an unscoped global data-slot selector')
assert.match(cipherCss, /\.cipher-settings-select-option\s*\{[^}]*min-height:\s*48px[^}]*border-radius:\s*10px/s, 'HeroUI settings options use the unified option geometry')
assert.match(conceptCss, /\.concept-workbench \.service-option,\s*\.concept-workbench \.styled-select-option,\s*\.concept-workbench \.searchable-combobox-option\s*\{[^}]*min-height:\s*48px[^}]*border-radius:\s*10px/s, 'hand-written dropdown options share the unified option geometry')
assert.match(cipherData, /<SettingsConfirmDialog/, 'data settings use the shared settings confirmation dialog')
assert.match(cipherConfirmDialog, /<AlertDialog/, 'shared settings confirmation uses source HeroUI AlertDialog composition')
assert.match(cipherConfirmDialog, /placement="center"/, 'shared settings confirmation requests explicit center placement')
assert.match(cipherConfirmCss, /\.cipher-settings-confirm-container\s*\{[^}]*align-items:\s*center[^}]*justify-content:\s*center/s, 'portal confirmation container centers the dialog explicitly')
assert.match(cipherConfirmCss, /\.cipher-settings-confirm-footer \.cipher-settings-confirm-danger\s*\{[^}]*background:\s*#c83f49/s, 'portal confirmation restores the semantic danger background')
assert.match(cipherConfirmCss, /\.cipher-settings-confirm-footer \.cipher-settings-confirm-danger\s*\{[^}]*color:\s*#fff/s, 'portal confirmation restores the semantic danger foreground')
assert.match(cipherCss, /\.cipher-settings-root\.settings-page/, 'cipher-settings.css scopes the source settings-page root')
assert.match(cipherCss, /\.cipher-settings-root \.settings-body/, 'cipher CSS assigns one settings scroll container')
assert.match(cipherCss, /scrollbar-width:\s*none/, 'settings body hides the duplicate native scrollbar')
assert.match(cipherCss, /\.cipher-error-banner/, 'cipher CSS has error banner')
assert.match(cipherCss, /\.cipher-success-banner/, 'cipher CSS has success banner')
assert.match(cipherCss, /\.cipher-empty-state/, 'cipher CSS has empty state')
assert.match(cipherCss, /\.cipher-capability-secret-control input::\-ms-reveal[^}]*display:\s*none/s, 'capability password fields suppress the duplicate WebView2 reveal control')
assert.ok(cipherCss.includes('@media'), 'cipher CSS has responsive breakpoints')

// Source manifest verifies CipherTalk commit
assert.match(sourceManifest, /b5b580c5af7672a729a0c7fc10b8b1511fe6d478/, 'source manifest locks CipherTalk commit')
assert.match(sourceManifest, /CC BY-NC-SA/, 'source manifest declares CC BY-NC-SA license')

console.log('production settings structure: pass')
