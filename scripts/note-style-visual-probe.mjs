import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const [endpoint = 'http://127.0.0.1:9336', output = 'outputs/note-style-prompts-evidence'] = process.argv.slice(2);
const outputDir = resolve(output);
mkdirSync(outputDir, { recursive: true });

const targets = await fetch(`${endpoint}/json/list`).then((response) => response.json());
const target = targets.find((entry) => entry.type === 'page' && !/^(chrome|edge|devtools|about):/i.test(entry.url));
if (!target) throw new Error(`No application page target at ${endpoint}`);

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((accept, reject) => {
  socket.addEventListener('open', accept, { once: true });
  socket.addEventListener('error', reject, { once: true });
});
let id = 0;
const pending = new Map();
socket.addEventListener('message', ({ data }) => {
  const message = JSON.parse(data);
  const request = pending.get(message.id);
  if (!request) return;
  pending.delete(message.id);
  if (message.error) request.reject(new Error(message.error.message));
  else request.resolve(message.result);
});
const send = (method, params = {}) => new Promise((accept, reject) => {
  const requestId = ++id;
  pending.set(requestId, { resolve: accept, reject });
  socket.send(JSON.stringify({ id: requestId, method, params }));
});
const evaluate = async (expression) => {
  const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
  return result.result.value;
};
const waitFor = async (expression, label, timeout = 20000) => {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if (await evaluate(expression)) return;
    await new Promise((accept) => setTimeout(accept, 120));
  }
  throw new Error(`Timed out waiting for ${label}`);
};
const parseColor = (value) => {
  const text = String(value).trim().toLowerCase();
  const rgbMatch = text.match(/rgba?\(([^)]+)\)/i);
  if (rgbMatch) {
    const channels = rgbMatch[1].split(/[ ,/]+/).filter(Boolean).slice(0, 3).map(Number);
    if (channels.length === 3 && channels.every(Number.isFinite)) return channels;
  }
  if (text.startsWith('color(srgb')) {
    const channels = text.slice('color(srgb'.length, -1).trim().split('/')[0].trim().split(' ').filter(Boolean).slice(0, 3).map(Number);
    if (channels.length === 3 && channels.every(Number.isFinite)) return channels.map((channel) => channel * 255);
  }
  if (text.startsWith('oklch')) {
    const channels = text.slice('oklch('.length, -1).trim().split('/')[0].trim().split(' ').filter(Boolean);
    const lightness = channels[0]?.endsWith('%') ? Number(channels[0].slice(0, -1)) / 100 : Number(channels[0]);
    const chroma = Number(channels[1]);
    const hue = Number(channels[2]?.replace('deg', '')) * Math.PI / 180;
    if ([lightness, chroma, hue].every(Number.isFinite)) {
      const a = chroma * Math.cos(hue);
      const b = chroma * Math.sin(hue);
      const lRoot = lightness + 0.3963377774 * a + 0.2158037573 * b;
      const mRoot = lightness - 0.1055613458 * a - 0.0638541728 * b;
      const sRoot = lightness - 0.0894841775 * a - 1.291485548 * b;
      const [l, m, s] = [lRoot ** 3, mRoot ** 3, sRoot ** 3];
      const encode = (linear) => Math.min(1, Math.max(0, linear <= 0.0031308 ? 12.92 * linear : 1.055 * linear ** (1 / 2.4) - 0.055)) * 255;
      return [
        encode(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
        encode(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
        encode(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
      ];
    }
  }
  throw new Error(`Unsupported computed color: ${value}`);
};
const relativeLuminance = (value) => {
  const channels = parseColor(value).map((channel) => {
    const normalized = channel / 255;
    return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
};
const contrastRatio = (foreground, background) => {
  const [lighter, darker] = [relativeLuminance(foreground), relativeLuminance(background)].sort((a, b) => b - a);
  return (lighter + 0.05) / (darker + 0.05);
};

await send('Page.enable');
await send('Runtime.enable');
await waitFor(`Boolean(document.querySelector('.workbench-sidebar button[aria-label="设置"]'))`, 'settings navigation');
await evaluate(`document.querySelector('.workbench-sidebar button[aria-label="设置"]')?.click()`);
const openPrimaryTab = async (label) => {
  await waitFor(`Boolean([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.includes(${JSON.stringify(label)})))`, `${label} settings tab`);
  await evaluate(`([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.includes(${JSON.stringify(label)})))?.click()`);
};
const openPromptPanel = async () => {
  await openPrimaryTab('AI 接入');
  await waitFor(`Boolean([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.trim() === '提示词'))`, 'prompt subtab');
  await evaluate(`([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.trim() === '提示词'))?.click()`);
  await waitFor(`Boolean(document.querySelector('.cipher-prompt-manager') && document.querySelectorAll('.cipher-prompt-list-item').length === 9)`, 'nine prompt styles');
};
const selectTheme = async (label, theme) => {
  await openPrimaryTab('外观');
  await waitFor(`Boolean(document.querySelector('[aria-label="外观模式"]'))`, 'appearance theme tabs');
  await evaluate(`([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.trim() === ${JSON.stringify(label)}))?.click()`);
  await waitFor(`document.documentElement.dataset.theme === ${JSON.stringify(theme)}`, `${theme} theme`);
  await openPromptPanel();
};

const captureViewport = async (viewport) => {
  await send('Emulation.setDeviceMetricsOverride', { width: viewport.width, height: viewport.height, deviceScaleFactor: 1, mobile: false });
  if (viewport.dpr) {
    await send('Emulation.setDeviceMetricsOverride', { width: viewport.width, height: viewport.height, deviceScaleFactor: viewport.dpr, mobile: false });
  }
  await new Promise((accept) => setTimeout(accept, 500));
  const measurement = await evaluate(`(() => {
    const selectors = ['.cipher-settings-root', '.settings-body', '.cipher-ai-access-page', '.cipher-prompt-manager', '.cipher-prompt-header', '.cipher-prompt-layout', '.cipher-prompt-list', '.cipher-prompt-list-item.is-selected', '.cipher-prompt-list-item.is-selected .cipher-prompt-list-title strong', '.cipher-prompt-editor', '.cipher-prompt-editor label'];
    const inspect = (selector) => {
      const element = document.querySelector(selector);
      if (!element) return { selector, missing: true };
      const rect = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      return { selector, rect: { x: +rect.x.toFixed(2), y: +rect.y.toFixed(2), width: +rect.width.toFixed(2), height: +rect.height.toFixed(2), right: +rect.right.toFixed(2), bottom: +rect.bottom.toFixed(2) }, clientWidth: element.clientWidth, scrollWidth: element.scrollWidth, clientHeight: element.clientHeight, scrollHeight: element.scrollHeight, display: style.display, gridTemplateColumns: style.gridTemplateColumns, overflowX: style.overflowX, color: style.color, backgroundColor: style.backgroundColor, borderColor: style.borderColor };
    };
    const taskText = document.querySelector('.cipher-prompt-current')?.textContent?.trim() ?? '';
    return {
      viewport: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio },
      promptCount: document.querySelectorAll('.cipher-prompt-list-item').length,
      selectedCount: document.querySelectorAll('.cipher-prompt-list-item.is-selected').length,
      taskText,
      drawingTabPresent: [...document.querySelectorAll('[role="tab"]')].some((item) => item.textContent?.trim() === '作图'),
      pageOverflow: { clientWidth: document.documentElement.clientWidth, scrollWidth: document.documentElement.scrollWidth },
      elements: selectors.map(inspect),
    };
  })()`);
  if (measurement.promptCount !== 9 || measurement.selectedCount !== 1 || measurement.drawingTabPresent || measurement.pageOverflow.scrollWidth > measurement.pageOverflow.clientWidth) {
    throw new Error(`Visual contract failed for ${viewport.name}: ${JSON.stringify(measurement)}`);
  }
  for (const element of measurement.elements) {
    if (!element.missing && element.scrollWidth > element.clientWidth + 1 && element.selector !== '.settings-body') {
      throw new Error(`${viewport.name} horizontal overflow in ${element.selector}`);
    }
  }
  const promptLayout = measurement.elements.find((element) => element.selector === '.cipher-prompt-layout');
  if (viewport.singleColumn && promptLayout?.gridTemplateColumns.trim().split(/\s+/).length !== 1) {
    throw new Error(`narrow prompt layout did not collapse to one column: ${promptLayout?.gridTemplateColumns}`);
  }
  if (viewport.name.includes('dark')) {
    const bySelector = (selector) => measurement.elements.find((element) => element.selector === selector);
    const selectedCard = bySelector('.cipher-prompt-list-item.is-selected');
    const selectedTitle = bySelector('.cipher-prompt-list-item.is-selected .cipher-prompt-list-title strong');
    const editor = bySelector('.cipher-prompt-editor');
    const editorLabel = bySelector('.cipher-prompt-editor label');
    const selectedContrast = contrastRatio(selectedTitle.color, selectedCard.backgroundColor);
    const editorContrast = contrastRatio(editorLabel.color, editor.backgroundColor);
    measurement.darkContrast = {
      selectedCard: +selectedContrast.toFixed(2),
      editor: +editorContrast.toFixed(2),
      minimumRequired: 4.5,
    };
    if (selectedContrast < 4.5 || editorContrast < 4.5) {
      throw new Error(`dark theme contrast failed: selected=${selectedContrast.toFixed(2)}, editor=${editorContrast.toFixed(2)}`);
    }
  }
  writeFileSync(join(outputDir, `${viewport.name}.json`), JSON.stringify(measurement, null, 2));
  const screenshot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  writeFileSync(join(outputDir, `${viewport.name}.png`), Buffer.from(screenshot.data, 'base64'));
};

await selectTheme('浅色', 'light');
for (const viewport of [
  { name: 'desktop-1536-light', width: 1536, height: 864 },
  { name: 'desktop-1366-light', width: 1366, height: 768 },
  { name: 'desktop', width: 1280, height: 800 },
  { name: 'desktop-1024-light', width: 1024, height: 768 },
  { name: 'narrow', width: 960, height: 720, singleColumn: true },
  { name: 'desktop-1366-dpr15-light', width: 1366, height: 768, dpr: 1.5 },
]) await captureViewport(viewport);

await selectTheme('深色', 'dark');
for (const viewport of [
  { name: 'desktop-1366-dark', width: 1366, height: 768 },
  { name: 'narrow-960-dark', width: 960, height: 720, singleColumn: true },
]) await captureViewport(viewport);

await send('Emulation.clearDeviceMetricsOverride');
socket.close();
console.log(`Note-style visual probe: pass (${outputDir})`);
