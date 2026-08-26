import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

const [endpoint = 'http://127.0.0.1:9333', output = 'outputs/release-frontend-evidence/release-home.png'] = process.argv.slice(2);
const outputPath = resolve(output);
mkdirSync(dirname(outputPath), { recursive: true });

const targets = await fetch(`${endpoint}/json/list`).then((response) => response.json());
const target = targets.find((entry) => entry.type === 'page');
assert.ok(target, `no WebView page target was exposed at ${endpoint}`);
assert.equal(target.url, 'http://tauri.localhost/', 'release WebView must use Tauri embedded assets');
assert.doesNotMatch(target.url, /^http:\/\/localhost:\d+/i, 'release WebView must not use the Vite dev server');

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((accept, reject) => {
  socket.addEventListener('open', accept, { once: true });
  socket.addEventListener('error', reject, { once: true });
});

let nextId = 0;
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
  const id = ++nextId;
  pending.set(id, { resolve: accept, reject });
  socket.send(JSON.stringify({ id, method, params }));
});
const evaluate = async (expression) => {
  const result = await send('Runtime.evaluate', { expression, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
  return result.result.value;
};

await send('Page.enable');
await send('Runtime.enable');
const deadline = Date.now() + 20_000;
while (!(await evaluate(`document.readyState === 'complete' && Boolean(document.querySelector('.workbench-app'))`))) {
  if (Date.now() >= deadline) throw new Error('release UI did not render the workbench within 20 seconds');
  await new Promise((accept) => setTimeout(accept, 150));
}

const page = await evaluate(`({
  title: document.title,
  href: location.href,
  readyState: document.readyState,
  hasWorkbench: Boolean(document.querySelector('.workbench-app')),
  bodyText: document.body.innerText.slice(0, 500),
  viewport: { width: innerWidth, height: innerHeight },
  horizontalOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
})`);
assert.equal(page.href, 'http://tauri.localhost/');
assert.equal(page.hasWorkbench, true);
assert.equal(page.horizontalOverflow, 0);

const screenshot = await send('Page.captureScreenshot', {
  format: 'png',
  fromSurface: true,
  captureBeyondViewport: false,
});
writeFileSync(outputPath, Buffer.from(screenshot.data, 'base64'));
writeFileSync(outputPath.replace(/\.png$/i, '.json'), JSON.stringify({ target: { title: target.title, url: target.url }, page }, null, 2));
socket.close();

console.log(`release-frontend: pass (${target.url}, ${page.viewport.width}x${page.viewport.height})`);
