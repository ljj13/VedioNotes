import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { extname, join, relative, resolve } from 'node:path';
import test from 'node:test';

const repoRoot = resolve('.');

function trackedIgnoredFiles() {
  const output = execFileSync(
    'git',
    ['-c', `safe.directory=${repoRoot.replace(/\\/g, '/')}`, 'ls-files', '-ci', '--exclude-standard'],
    { cwd: repoRoot, encoding: 'utf8' },
  );
  return output.split(/\r?\n/u).filter((path) => path && existsSync(resolve(path)));
}

function walk(path) {
  const files = [];
  for (const name of readdirSync(path)) {
    const child = join(path, name);
    if (statSync(child).isDirectory()) files.push(...walk(child));
    else files.push(child);
  }
  return files;
}

test('tracked source contains no ignored scratch artifacts', () => {
  assert.deepEqual(trackedIgnoredFiles(), []);
});

test('test sources contain no commented-out duplicate test declarations', () => {
  const roots = ['src', 'tests'].map((path) => resolve(path));
  const leftovers = roots
    .flatMap(walk)
    .filter((path) => /\.(?:test|spec)\.(?:ts|tsx|js|mjs)$/u.test(path))
    .flatMap((path) => readFileSync(path, 'utf8').split(/\r?\n/u)
      .map((line, index) => ({ line, index: index + 1 }))
      .filter(({ line }) => /^\s*\/\/\s*(?:describe|it|test)\(/u.test(line))
      .map(({ index }) => `${relative(repoRoot, path)}:${index}`));

  assert.deepEqual(leftovers, []);
});

test('one-off capture fixtures are not tracked as production tooling', () => {
  const forbidden = [
    'scripts/capture-task03.mjs',
    'scripts/capture-task05.mjs',
    'scripts/capture-task06.mjs',
    'scripts/capture-workbench.mjs',
    'scripts/fixtures/task03.html',
    'scripts/fixtures/task03.tsx',
    'scripts/fixtures/task06.html',
    'scripts/fixtures/task06.tsx',
    'task12-visual-matrix.mjs',
  ];
  const tracked = new Set(execFileSync(
    'git',
    ['-c', `safe.directory=${repoRoot.replace(/\\/g, '/')}`, 'ls-files'],
    { cwd: repoRoot, encoding: 'utf8' },
  ).split(/\r?\n/u).filter(Boolean));

  assert.deepEqual(forbidden.filter((path) => tracked.has(path) && existsSync(resolve(path))), []);
});
