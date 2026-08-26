import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const [endpoint = 'http://127.0.0.1:9337', output = 'outputs/storage-migration-evidence/dialog-refinement'] = process.argv.slice(2);
const outputDir = resolve(output);
const targetDir = join(outputDir, 'planned-log-target');
mkdirSync(outputDir, { recursive: true });
mkdirSync(targetDir, { recursive: true });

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

if (!await evaluate(`Boolean(document.querySelector('[role="alertdialog"]'))`)) {
  await evaluate(`document.querySelector('.workbench-sidebar button[aria-label="设置"]')?.click(); true`);
  await waitFor(`Boolean(document.querySelector('.cipher-settings-root'))`, 'settings');
  await waitFor(`document.querySelectorAll('.cipher-settings-root [role="tab"]').length >= 5`, 'settings tabs');
  const aboutTabFound = await evaluate(`(() => {
    const tab = [...document.querySelectorAll('[role="tab"]')].find(node => node.textContent?.trim() === '关于');
    tab?.click();
    return Boolean(tab);
  })()`);
  if (!aboutTabFound) throw new Error('About tab not found');
  await waitFor(`Boolean(document.querySelector('button[aria-label="更改诊断日志目录"]'))`, 'log directory action');
  const triggerState = await evaluate(`(() => {
    const button = document.querySelector('button[aria-label="更改诊断日志目录"]');
    const original = window.__TAURI_INTERNALS__.invoke;
    window.__storageProbeOriginalInvoke = original;
    window.__TAURI_INTERNALS__.invoke = (command, args, options) => {
      if (command === 'plugin:dialog|open') return Promise.resolve(${JSON.stringify(targetDir)});
      return original(command, args, options);
    };
    button?.click();
    return { found: Boolean(button), disabled: Boolean(button?.disabled), ariaDisabled: button?.getAttribute('aria-disabled') };
  })()`);
  console.log(`storage migration trigger: ${JSON.stringify(triggerState)}`);
}

await waitFor(`Boolean(document.querySelector('[role="alertdialog"]'))`, 'migration dialog');
const initialDialog = await evaluate(`(() => {
  const dialog = document.querySelector('[role="alertdialog"]');
  return {
    heading: dialog.querySelector('[data-slot="alert-dialog-heading"]')?.textContent?.trim() ?? '',
    text: dialog.textContent?.trim() ?? '',
  };
})()`);
if (initialDialog.heading !== '确认迁移数据目录') {
  throw new Error(`unexpected migration dialog: ${JSON.stringify(initialDialog)}`);
}

const results = [];
for (const width of [1280, 760]) {
  await send('Emulation.setDeviceMetricsOverride', { width, height: 800, deviceScaleFactor: 1, mobile: false });
  await new Promise(resolveWait => setTimeout(resolveWait, 350));

  const geometry = await evaluate(`(() => {
    const dialog = document.querySelector('[role="alertdialog"]');
    const header = dialog.querySelector('.storage-migration-dialog-header');
    const body = dialog.querySelector('.storage-migration-dialog-body');
    const footer = dialog.querySelector('.storage-migration-dialog-footer');
    const headingCopy = dialog.querySelector('.storage-migration-dialog-heading-copy');
    const close = dialog.querySelector('.storage-migration-close');
    const target = dialog.querySelector('.storage-migration-target-path');
    const impact = dialog.querySelector('.storage-migration-impact');
    const rect = element => {
      if (!element) return null;
      const value = element.getBoundingClientRect();
      return {
        x: +value.x.toFixed(2), y: +value.y.toFixed(2), width: +value.width.toFixed(2), height: +value.height.toFixed(2),
        right: +value.right.toFixed(2), bottom: +value.bottom.toFixed(2),
      };
    };
    const overlaps = (left, right) => left && right && !(left.right <= right.x || right.right <= left.x || left.bottom <= right.y || right.bottom <= left.y);
    const buttons = [...footer.querySelectorAll('button')].map(button => ({ label: button.textContent.trim(), rect: rect(button) }));
    const sourceItems = [...dialog.querySelectorAll('.storage-migration-source-list li')].map(item => ({ text: item.textContent.trim(), rect: rect(item) }));
    const dialogRect = rect(dialog);
    const headerRect = rect(header);
    const bodyRect = rect(body);
    const footerRect = rect(footer);
    const headingCopyRect = rect(headingCopy);
    const closeRect = rect(close);
    return {
      url: location.href,
      viewport: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio },
      heading: dialog.querySelector('[data-slot="alert-dialog-heading"]')?.textContent?.trim(),
      subtitle: headingCopy.querySelector('p')?.textContent?.trim(),
      dialog: dialogRect,
      header: headerRect,
      body: bodyRect,
      footer: footerRect,
      headingCopy: headingCopyRect,
      close: closeRect,
      target: rect(target),
      impact: rect(impact),
      sourceItems,
      buttons,
      pageOverflowX: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      dialogOverflowX: dialog.scrollWidth - dialog.clientWidth,
      bodyOverflowX: body.scrollWidth - body.clientWidth,
      dialogWithinViewport: dialogRect.x >= 0 && dialogRect.y >= 0 && dialogRect.right <= innerWidth && dialogRect.bottom <= innerHeight,
      headingCloseOverlap: overlaps(headingCopyRect, closeRect),
      sourceItemsWithinBody: sourceItems.every(item => item.rect.x >= bodyRect.x && item.rect.right <= bodyRect.right),
      actionsWithinFooter: buttons.every(button => button.rect.x >= footerRect.x && button.rect.right <= footerRect.right && button.rect.y >= footerRect.y && button.rect.bottom <= footerRect.bottom),
      computed: {
        borderRadius: getComputedStyle(dialog).borderRadius,
        bodyPadding: getComputedStyle(body).padding,
        footerPadding: getComputedStyle(footer).padding,
        confirmBackground: getComputedStyle([...footer.querySelectorAll('button')].find(button => button.textContent.includes('确认迁移'))).backgroundColor,
      },
    };
  })()`);

  const screenshot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  writeFileSync(join(outputDir, `migration-dialog-${width}.png`), Buffer.from(screenshot.data, 'base64'));
  writeFileSync(join(outputDir, `migration-dialog-${width}.json`), JSON.stringify(geometry, null, 2));
  results.push(geometry);
}

await send('Emulation.clearDeviceMetricsOverride');

for (const result of results) {
  if (result.url !== 'http://tauri.localhost/') throw new Error(`unexpected URL: ${result.url}`);
  if (result.heading !== '确认迁移数据目录' || result.subtitle !== '迁移前请确认以下位置') {
    throw new Error(`unexpected dialog copy at ${result.viewport.width}`);
  }
  if (result.sourceItems.length < 1) throw new Error(`expected at least one source path at ${result.viewport.width}`);
  if (result.pageOverflowX !== 0 || result.dialogOverflowX !== 0 || result.bodyOverflowX !== 0) {
    throw new Error(`horizontal overflow at ${result.viewport.width}`);
  }
  if (!result.dialogWithinViewport || result.headingCloseOverlap || !result.sourceItemsWithinBody || !result.actionsWithinFooter) {
    throw new Error(`geometry containment failed at ${result.viewport.width}`);
  }
}

await evaluate(`(() => {
  const button = [...document.querySelectorAll('[role="alertdialog"] button')].find(node => node.textContent?.includes('暂不迁移'));
  button?.click();
  if (window.__storageProbeOriginalInvoke) {
    window.__TAURI_INTERNALS__.invoke = window.__storageProbeOriginalInvoke;
    delete window.__storageProbeOriginalInvoke;
  }
  return Boolean(button);
})()`);
await waitFor(`!document.querySelector('[role="alertdialog"]')`, 'migration dialog dismissal');
socket.close();

writeFileSync(join(outputDir, 'summary.json'), JSON.stringify(results, null, 2));
console.log(`storage migration dialog probe: pass (${results.map(result => result.viewport.width).join(', ')} px)`);
