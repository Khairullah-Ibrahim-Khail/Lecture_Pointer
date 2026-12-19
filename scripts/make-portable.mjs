// Build a portable folder + zip from the release executable:
//   npm run app:build   (once)
//   npm run portable
// Result: release/Lecture-Pointer-<version>-portable.zip
// The portable copy needs no installer; it still stores settings in
// %APPDATA%\app.lecturepointer.desktop like the installed one.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const exe = join(root, 'src-tauri', 'target', 'release', 'lecture-pointer.exe');
if (!existsSync(exe)) {
  console.error(`Not found: ${exe}\nRun "npm run app:build" first.`);
  process.exit(1);
}
const outDir = join(root, 'release');
const name = `Lecture-Pointer-${version}-portable`;
const folder = join(outDir, name);
rmSync(folder, { recursive: true, force: true });
mkdirSync(folder, { recursive: true });
copyFileSync(exe, join(folder, 'Lecture Pointer.exe'));
copyFileSync(join(root, 'LICENSE'), join(folder, 'LICENSE.txt'));
writeFileSync(
  join(folder, 'README.txt'),
  [
    `Lecture Pointer ${version} (portable)`,
    '',
    'Double-click "Lecture Pointer.exe". No installation and no administrator rights are needed.',
    'Requires the Microsoft Edge WebView2 Runtime, which is already part of Windows 10 (updated) and Windows 11.',
    '',
    'Ctrl+Shift+1  draw on screen (Esc = back to the mouse)',
    'Ctrl+Shift+2  highlight pointer     Ctrl+Shift+3  spotlight',
    'Ctrl+Shift+4  magnifier             Ctrl+Shift+5  keystrokes',
    'Ctrl+Shift+6  laser pointer         Ctrl+Shift+7/8 whiteboard / blackboard',
    'Ctrl+Shift+9  freeze screen         Ctrl+Shift+0  clear drawings',
    'Ctrl+Shift+F12 show / hide the toolbar',
    '',
    'Settings: %APPDATA%\\app.lecturepointer.desktop\\settings.json',
  ].join('\r\n'),
);
const zip = join(outDir, `${name}.zip`);
rmSync(zip, { force: true });
// Windows 10+ ships tar.exe (bsdtar), which writes zip files with -a.
// Use the Windows copy by full path: Git's GNU tar (often first on PATH) reads "C:" as a remote host.
const winTar = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe');
execFileSync(existsSync(winTar) ? winTar : 'tar.exe', ['-a', '-c', '-f', basename(zip), name], { cwd: outDir, stdio: 'inherit' });
console.log(`Portable build: ${zip}`);
