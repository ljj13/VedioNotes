import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const cargoToml = fs.readFileSync(path.join(root, 'src-tauri', 'Cargo.toml'), 'utf8');
const tauriConfig = JSON.parse(
  fs.readFileSync(path.join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'),
);

assert.match(
  cargoToml,
  /\[features\][\s\S]*?default\s*=\s*\[[^\]]*["']custom-protocol["'][^\]]*\]/,
  'ordinary release cargo builds must enable custom-protocol by default',
);
assert.match(
  cargoToml,
  /custom-protocol\s*=\s*\[[^\]]*["']tauri\/custom-protocol["'][^\]]*\]/,
  'the app custom-protocol feature must forward to tauri/custom-protocol',
);
assert.equal(
  tauriConfig.build.frontendDist,
  '../dist',
  'release builds must embed the Vite dist directory',
);
assert.match(
  tauriConfig.build.devUrl,
  /^http:\/\/localhost:/,
  'localhost is allowed only as the development URL',
);

console.log('tauri-release-frontend: pass (4 assertions)');
