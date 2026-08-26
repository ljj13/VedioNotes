import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const [endpoint = 'http://127.0.0.1:9337', output = 'outputs/storage-migration-evidence/visual'] = process.argv.slice(2);
const outputDir = resolve(output);
mkdirSync(outputDir, { recursive: true });

const targets = await fetch(`${endpoint}/json/list`).then(response => response.json());
const target = targets.find(item => item.type === 'page' && item.url === 'http://tauri.localhost/');
if (!target) throw new Error(`Tauri page not found: ${targets.map(item => item.url).join(', ')}`);

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((accept, reject) => {
  socket.addEventListener('open', accept, { once: true });
  socket.addEventListener('error', reject, { once: true });
});
let nextId = 0;
const pending = new Map();
socket.addEventListener('message', event => {
  const message = JSON.parse(event.data);
  const promise = pending.get(message.id);
  if (!promise) return;
  pending.delete(message.id);
  if (message.error) promise.reject(new Error(message.error.message));
  else promise.resolve(message.result);
});
const send = (method, params = {}) => new Promise((accept, reject) => {
  const id = ++nextId;
  pending.set(id, { resolve: accept, reject });
  socket.send(JSON.stringify({ id, method, params }));
});
const evaluate = async expression => {
  const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
  return result.result.value;
};
const waitFor = async (expression, label, timeout = 20000) => {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if (await evaluate(expression)) return;
    await new Promise(resolveWait => setTimeout(resolveWait, 150));
  }
  throw new Error(`Timed out waiting for ${label}`);
};

await send('Page.enable');
await send('Runtime.enable');
await waitFor(`Boolean(document.querySelector('.workbench-sidebar button[aria-label="设置"]'))`, 'workbench');
await evaluate(`document.querySelector('.workbench-sidebar button[aria-label="设置"]')?.click(); true`);
await waitFor(`Boolean(document.querySelector('.cipher-settings-root'))`, 'settings');
await waitFor(`document.querySelectorAll('.cipher-settings-root [role="tab"]').length >= 5`, 'settings tabs');
const tabSelection = await evaluate(`(() => {
  const tab = [...document.querySelectorAll('[role="tab"]')].find(node => node.textContent?.trim() === '关于');
  tab?.click();
  return { found: Boolean(tab), tabs: [...document.querySelectorAll('[role="tab"]')].map(node => node.textContent?.trim()) };
})()`);
if (!tabSelection.found) throw new Error(`About tab not found: ${JSON.stringify(tabSelection.tabs)}`);
await waitFor(`document.querySelectorAll('.cipher-about-directory-card').length === 3`, 'directory cards');

await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
if (await evaluate(`Boolean(document.querySelector('[role="alertdialog"]'))`)) {
  const legacyDialog = await evaluate(`(() => {
    const dialog = document.querySelector('[role="alertdialog"]');
    const rect = dialog.getBoundingClientRect();
    return {
      url: location.href,
      heading: dialog.querySelector('h2, [data-slot="alert-dialog-heading"]')?.textContent?.trim() ?? '',
      rect: { x: +rect.x.toFixed(2), y: +rect.y.toFixed(2), width: +rect.width.toFixed(2), height: +rect.height.toFixed(2) },
      viewport: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio },
      overflowX: dialog.scrollWidth - dialog.clientWidth,
      cancelVisible: [...dialog.querySelectorAll('button')].some(button => button.textContent?.includes('暂不迁移')),
      confirmVisible: [...dialog.querySelectorAll('button')].some(button => button.textContent?.includes('确认迁移')),
    };
  })()`);
  const legacyScreenshot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  writeFileSync(join(outputDir, 'legacy-confirmation-1280.png'), Buffer.from(legacyScreenshot.data, 'base64'));
  writeFileSync(join(outputDir, 'legacy-confirmation-1280.json'), JSON.stringify(legacyDialog, null, 2));
  await evaluate(`(() => {
    const button = [...document.querySelectorAll('[role="alertdialog"] button')].find(node => node.textContent?.includes('暂不迁移'));
    button?.click();
    return Boolean(button);
  })()`);
  await waitFor(`!document.querySelector('[role="alertdialog"]')`, 'legacy dialog dismissal');
}

await evaluate(`document.querySelector('.cipher-about-directory-grid')?.scrollIntoView({ block: 'start' }); true`);
await new Promise(resolveWait => setTimeout(resolveWait, 400));

const results = [];
for (const width of [1536, 1024, 760]) {
  await send('Emulation.setDeviceMetricsOverride', { width, height: 800, deviceScaleFactor: 1, mobile: false });
  await evaluate(`document.querySelector('.cipher-about-directory-grid')?.scrollIntoView({ block: 'start' }); true`);
  await new Promise(resolveWait => setTimeout(resolveWait, 500));
  const geometry = await evaluate(`(() => {
    const rect = element => {
      const value = element.getBoundingClientRect();
      return { x: +value.x.toFixed(2), y: +value.y.toFixed(2), width: +value.width.toFixed(2), height: +value.height.toFixed(2), right: +value.right.toFixed(2), bottom: +value.bottom.toFixed(2) };
    };
    const cards = [...document.querySelectorAll('.cipher-about-directory-card')].map(card => ({
      rect: rect(card),
      title: card.querySelector('[data-slot="card-title"]')?.textContent?.trim(),
      path: card.querySelector('code')?.textContent?.trim(),
      actions: [...card.querySelectorAll('button')].map(button => ({ label: button.getAttribute('aria-label'), rect: rect(button), disabled: button.disabled })),
      overflowX: card.scrollWidth - card.clientWidth,
    }));
    return {
      url: location.href,
      viewport: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio },
      pageOverflowX: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      settingsOverflowX: document.querySelector('.cipher-settings-root').scrollWidth - document.querySelector('.cipher-settings-root').clientWidth,
      cards,
    };
  })()`);
  const screenshot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  writeFileSync(join(outputDir, `about-directories-${width}.png`), Buffer.from(screenshot.data, 'base64'));
  writeFileSync(join(outputDir, `about-directories-${width}.json`), JSON.stringify(geometry, null, 2));
  results.push(geometry);
}

await send('Emulation.clearDeviceMetricsOverride');
socket.close();

for (const result of results) {
  if (result.url !== 'http://tauri.localhost/') throw new Error(`unexpected URL: ${result.url}`);
  if (result.pageOverflowX !== 0 || result.settingsOverflowX !== 0) throw new Error(`horizontal overflow at ${result.viewport.width}`);
  if (result.cards.length !== 3 || result.cards.some(card => card.actions.length !== 3 || card.overflowX !== 0)) {
    throw new Error(`invalid directory cards at ${result.viewport.width}`);
  }
}
writeFileSync(join(outputDir, 'summary.json'), JSON.stringify(results, null, 2));
console.log(`storage visual probe: pass (${results.map(item => item.viewport.width).join(', ')} px)`);
