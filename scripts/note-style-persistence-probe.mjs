import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

const [endpoint = 'http://127.0.0.1:9341', action = 'create', output = 'outputs/note-style-prompts-evidence/persistence.json'] = process.argv.slice(2);
const outputPath = resolve(output);
mkdirSync(dirname(outputPath), { recursive: true });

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
const clickText = (selector, label) => evaluate(`([...document.querySelectorAll(${JSON.stringify(selector)})].find((item) => item.textContent?.trim() === ${JSON.stringify(label)}))?.click()`);

await send('Page.enable');
await send('Runtime.enable');
await waitFor(`Boolean(document.querySelector('.workbench-sidebar button[aria-label="设置"]'))`, 'settings navigation');
await evaluate(`document.querySelector('.workbench-sidebar button[aria-label="设置"]')?.click()`);
await waitFor(`Boolean([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.includes('AI 接入')))`, 'AI settings tab');
await evaluate(`([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.includes('AI 接入')))?.click()`);
await waitFor(`Boolean([...document.querySelectorAll('[role="tab"]')].find((item) => item.textContent?.trim() === '提示词'))`, 'prompt tab');
await clickText('[role="tab"]', '提示词');
await waitFor(`document.querySelectorAll('.cipher-prompt-list-item').length >= 9`, 'prompt list');

const customName = '持久化验收风格';
if (action === 'create') {
  await clickText('button', '新建自定义提示词');
  await waitFor(`document.querySelector('.cipher-prompt-editor-status strong')?.textContent?.trim() === '新建自定义提示词'`, 'custom editor');
  await evaluate(`(() => {
    const setValue = (element, value, prototype) => {
      Object.getOwnPropertyDescriptor(prototype, 'value').set.call(element, value);
      element.dispatchEvent(new Event('input', { bubbles: true }));
    };
    setValue(document.querySelector('[aria-label="风格名称"]'), ${JSON.stringify(customName)}, HTMLInputElement.prototype);
    setValue(document.querySelector('[aria-label="卡片描述"]'), '重启后必须保留', HTMLInputElement.prototype);
    setValue(document.querySelector('[aria-label="完整提示词"]'), '只基于转写事实生成完整 Markdown 笔记。', HTMLTextAreaElement.prototype);
  })()`);
  await clickText('button', '保存提示词');
  await waitFor(`document.querySelectorAll('.cipher-prompt-list-item').length === 10 && [...document.querySelectorAll('.cipher-prompt-list-title strong')].some((item) => item.textContent?.trim() === ${JSON.stringify(customName)})`, 'saved custom prompt');
  await clickText('button', '设为任务默认');
  await waitFor(`document.querySelector('.cipher-prompt-current')?.textContent?.includes(${JSON.stringify(customName)})`, 'custom prompt selected for tasks');
} else if (action === 'verify-delete') {
  await waitFor(`document.querySelectorAll('.cipher-prompt-list-item').length === 10 && [...document.querySelectorAll('.cipher-prompt-list-title strong')].some((item) => item.textContent?.trim() === ${JSON.stringify(customName)})`, 'persisted custom prompt');
  await waitFor(`document.querySelector('.cipher-prompt-current')?.textContent?.includes(${JSON.stringify(customName)})`, 'persisted task selection');
  await evaluate(`([...document.querySelectorAll('.cipher-prompt-list-select')].find((item) => item.querySelector('strong')?.textContent?.trim() === ${JSON.stringify(customName)}))?.click()`);
  await waitFor(`Boolean([...document.querySelectorAll('button')].find((item) => item.textContent?.trim() === '删除'))`, 'custom delete button');
  await evaluate(`window.confirm = () => true`);
  await clickText('button', '删除');
  await waitFor(`document.querySelectorAll('.cipher-prompt-list-item').length === 9 && ![...document.querySelectorAll('.cipher-prompt-list-title strong')].some((item) => item.textContent?.trim() === ${JSON.stringify(customName)})`, 'custom prompt deletion');
  await waitFor(`!document.querySelector('.cipher-prompt-current')?.textContent?.includes(${JSON.stringify(customName)})`, 'task selection fallback');
} else {
  throw new Error(`Unknown action: ${action}`);
}

const evidence = await evaluate(`(() => ({
  action: ${JSON.stringify(action)},
  count: document.querySelectorAll('.cipher-prompt-list-item').length,
  names: [...document.querySelectorAll('.cipher-prompt-list-title strong')].map((item) => item.textContent?.trim()),
  taskCurrent: document.querySelector('.cipher-prompt-current')?.textContent?.trim(),
  status: document.querySelector('[role="status"]')?.textContent?.trim() ?? '',
}))()`);
writeFileSync(outputPath, JSON.stringify(evidence, null, 2));
socket.close();
console.log(`Note-style persistence probe: ${action} pass (${outputPath})`);
