import { run } from '@tauri-apps/cli';
import { copyFile, mkdir } from 'node:fs/promises';
import { join } from 'node:path';

// 모바일용 출력은 작업 폴더에 두고 앱에서 쓰는 파일만 가져온다.
const build = '.tools/icons';
const dest = 'src-tauri/icons';
await mkdir(dest, { recursive: true });
await run(['icon', 'assets/snapper.svg', '--output', build]);
for (const name of ['32x32.png', '128x128.png', '128x128@2x.png', 'icon.png', 'icon.ico', 'icon.icns']) {
  await copyFile(join(build, name), join(dest, name));
}
await copyFile(join(build, '64x64.png'), join(dest, 'tray.png'));
