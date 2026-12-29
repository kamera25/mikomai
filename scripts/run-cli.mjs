#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const [profile = 'dev-release', ...cliArgs] = process.argv.slice(2);

function workerFilename() {
  const arch = process.arch === 'arm64' ? 'arm64' : 'x64';
  if (process.platform === 'win32') return `mikomai-device-worker-windows-${arch}.exe`;
  if (process.platform === 'darwin') return `mikomai-device-worker-macos-${arch}`;
  return `mikomai-device-worker-${process.platform}-${arch}`;
}

if (!process.env.MIKOMAI_DEVICE_WORKER) {
  const distDir = path.join(root, 'target', profile);
  const workerPath = path.join(distDir, workerFilename());
  const env = { ...process.env, MIKOMAI_WORKER_DIST_DIR: distDir };
  const buildResult =
    process.platform === 'win32'
      ? spawnSync(
          'pwsh',
          [
            '-NoProfile',
            '-ExecutionPolicy',
            'Bypass',
            '-File',
            path.join(root, 'scripts', 'build-device-worker.ps1'),
          ],
          { cwd: root, env, stdio: ['ignore', 'pipe', 'pipe'] },
        )
      : spawnSync('sh', [path.join(root, 'scripts', 'build-device-worker.sh')], {
          cwd: root,
          env,
          stdio: ['ignore', 'pipe', 'pipe'],
        });

  if (buildResult.status !== 0 && !fs.existsSync(workerPath)) {
    const detail = (buildResult.stderr || buildResult.stdout || '').toString().trim();
    if (detail) {
      process.stderr.write(`[mikomai-cli] device worker build skipped: ${detail}\n`);
    }
  }
}

const cargoArgs =
  profile === 'release'
    ? ['run', '--release', '-p', 'mikomai-cli', '--', ...cliArgs]
    : ['run', '--profile', profile, '-p', 'mikomai-cli', '--', ...cliArgs];

const cargo = spawnSync('cargo', cargoArgs, { cwd: root, stdio: 'inherit' });
if (cargo.error) {
  process.stderr.write(`failed to launch cargo: ${cargo.error.message}\n`);
  process.exit(1);
}
process.exit(cargo.status ?? 1);
