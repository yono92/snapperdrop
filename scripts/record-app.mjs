// Tauri가 패치·서명한 실행 파일은 NSIS 컴파일이 끝나면 원래 상태로 복원된다.
// NSIS File 지시문 직전에 별도 보관한다. 설치 시점의 동작은 추가하지 않는다.
import { lstatSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const entry = fileURLToPath(import.meta.url);
const root = fileURLToPath(new URL('../',import.meta.url));

export function appRecord(base, id) {
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id)) {
    throw Error('빌드 식별값을 확인하세요.');
  }
  return join(base,'.tools','bundle',id+'.exe');
}

export function recordApp(base, id, source, updating) {
  const file = appRecord(base,id);
  const expected = join(base,'src-tauri','target','x86_64-pc-windows-msvc','release','snapperdrop.exe');
  if (!source || !lstatSync(source).isFile() || !lstatSync(expected).isFile() ||
      realpathSync.native(source) !== realpathSync.native(expected)) {
    throw Error('NSIS의 실행 파일이 현재 빌드와 일치하지 않습니다.');
  }
  const bytes = readFileSync(source);
  if (bytes.length < 3 || bytes[0] !== 77 || bytes[1] !== 90 || updating &&
      (!bytes.includes('__TAURI_BUNDLE_TYPE_VAR_NSS') || bytes.includes('__TAURI_BUNDLE_TYPE_VAR_UNK'))) {
    throw Error('Windows 실행 파일 또는 업데이트용 NSIS 표시를 확인하세요.');
  }
  writeFileSync(file,bytes,{flag:'wx'});
}

if (process.argv[1] && resolve(process.argv[1]) === entry) {
  try {
    recordApp(root,process.env.SNAPPER_RECORD_ID,process.argv[2],process.env.SNAPPER_RECORD_UPDATES==='1');
  } catch {
    console.error('NSIS에 포함되는 실행 파일을 보관할 수 없습니다.');
    process.exitCode = 1;
  }
}
