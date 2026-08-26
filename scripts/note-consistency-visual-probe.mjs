import { spawn } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';

const edge = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
const outputRoot = path.resolve('outputs', 'note-consistency-evidence');
const profileRoot = path.join(process.env.TEMP ?? outputRoot, `note-consistency-edge-${process.pid}`);
const port = 9362;
const serverPort = 4175;

await mkdir(outputRoot, { recursive: true });
await mkdir(profileRoot, { recursive: true });

const browser = spawn(edge, [
  '--headless=new', '--no-first-run', '--no-sandbox', '--disable-gpu', '--disable-software-rasterizer',
  '--in-process-gpu', '--disable-extensions', '--disable-background-networking',
  `--remote-debugging-port=${port}`, `--user-data-dir=${profileRoot}`, '--window-size=1536,1000',
  `http://127.0.0.1:${serverPort}/scripts/fixtures/task05.html?view=library`,
], { stdio: 'ignore', windowsHide: true });

try {
  const page = await waitForPage();
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  let nextId = 0;
  const pending = new Map();
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (!message.id) return;
    const waiter = pending.get(message.id);
    if (!waiter) return;
    pending.delete(message.id);
    if (message.error) waiter.reject(new Error(message.error.message));
    else waiter.resolve(message.result);
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });

  await send('Page.enable');
  await send('Runtime.enable');
  await settle(send, '.library-workspace');

  const matrix = [];
  for (const width of [1536, 1366, 1024, 760]) {
    await resize(send, width, 1000);
    const geometry = await evaluate(send, `(() => {
      const rect = (selector) => {
        const node = document.querySelector(selector);
        if (!node) return null;
        const value = node.getBoundingClientRect();
        return { x: value.x, y: value.y, width: value.width, height: value.height, right: value.right, bottom: value.bottom };
      };
      const root = document.documentElement;
      const list = document.querySelector('.library-entry-list');
      return {
        viewport: { width: innerWidth, height: innerHeight },
        layout: rect('.library-layout'), sidebar: rect('.library-sidebar'), filters: rect('.library-sources'),
        listCard: rect('.library-browser'), reader: rect('.library-note'), info: rect('.library-inspector'),
        documentOverflow: root.scrollWidth - root.clientWidth,
        listOverflowY: list ? getComputedStyle(list).overflowY : null,
        listScrollHeight: list?.scrollHeight ?? 0,
        listClientHeight: list?.clientHeight ?? 0,
      };
    })()`);
    matrix.push(geometry);
    await capture(send, `library-${width}.png`);
  }

  await resize(send, 1536, 1000);
  await evaluate(send, `[...document.querySelectorAll('button')].find((node) => node.textContent?.trim() === '编辑标题')?.click()`);
  await delay(100);
  await evaluate(send, `(() => {
    const input = document.querySelector('input[aria-label="笔记标题"]');
    if (!input) return false;
    input.value = '边值问题与格林函数：重命名验证';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    return true;
  })()`);
  await delay(400);
  const renamed = await evaluate(send, `({
    reader: document.querySelector('.library-title-display h2')?.textContent?.trim(),
    list: document.querySelector('.library-entry-open strong')?.textContent?.trim(),
    inspector: document.querySelector('.library-inspector-title strong')?.textContent?.trim(),
    markdownHeading: document.querySelector('.saved-markdown h1')?.textContent?.trim(),
  })`);
  await capture(send, 'library-renamed.png');

  await navigate(send, `http://127.0.0.1:${serverPort}/scripts/fixtures/task05.html?view=library&empty=1`, '.library-workspace');
  const libraryEmpty = await evaluate(send, `({
    count: document.querySelector('.workspace-count')?.textContent?.trim(),
    title: document.querySelector('.library-state strong')?.textContent?.trim(),
    copy: document.querySelector('.library-state span')?.textContent?.trim(),
  })`);
  await capture(send, 'library-empty.png');

  await navigate(send, `http://127.0.0.1:${serverPort}/scripts/fixtures/task05.html?view=home`, '.home-workspace');
  const homeEmpty = await evaluate(send, `({
    noteCount: [...document.querySelectorAll('.home-metrics strong')].at(-1)?.textContent?.trim(),
    title: document.querySelector('.home-recent-empty strong')?.textContent?.trim(),
    copy: document.querySelector('.home-recent-empty span')?.textContent?.trim(),
  })`);
  await capture(send, 'home-empty.png');

  const evidence = { generatedAt: new Date().toISOString(), matrix, renamed, libraryEmpty, homeEmpty };
  await writeFile(path.join(outputRoot, 'geometry.json'), `${JSON.stringify(evidence, null, 2)}\n`);
  socket.close();
} finally {
  browser.kill();
}

async function evaluate(send, expression) {
  const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
  return result.result?.value;
}

async function settle(send, selector) {
  for (let attempt = 0; attempt < 80; attempt += 1) {
    if (await evaluate(send, `Boolean(document.querySelector(${JSON.stringify(selector)}))`)) {
      await evaluate(send, `document.head.insertAdjacentHTML('beforeend', '<style>*{animation:none!important;transition:none!important}</style>')`);
      await delay(900);
      return;
    }
    await delay(100);
  }
  throw new Error(`Fixture did not render ${selector}.`);
}

async function resize(send, width, height) {
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await delay(250);
}

async function navigate(send, url, selector) {
  await resize(send, 1536, 1000);
  await send('Page.navigate', { url });
  await settle(send, selector);
}

async function capture(send, name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false, fromSurface: true });
  await writeFile(path.join(outputRoot, name), Buffer.from(data, 'base64'));
}

async function waitForPage() {
  let lastError;
  for (let attempt = 0; attempt < 80; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/list`);
      const pages = await response.json();
      const page = pages.find((entry) => entry.type === 'page' && entry.url.includes('/scripts/fixtures/task05.html'));
      if (page) return page;
    } catch (error) { lastError = error; }
    await delay(100);
  }
  throw lastError ?? new Error('Headless Edge did not expose the fixture target.');
}

function delay(milliseconds) { return new Promise((resolve) => setTimeout(resolve, milliseconds)); }
