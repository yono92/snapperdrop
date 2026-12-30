import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { applicationVersion } from './release-tools.mjs';

export function preflight(env, current, present) {
  if (env.PRIVATE_SOURCE !== 'true') throw Error('비공개 소스의 수동 실행만 허용합니다.');
  if (applicationVersion(env.REQUESTED_VERSION) !== current) throw Error('요청한 버전과 체크아웃한 버전이 다릅니다.');
  if (Object.keys(env).some(key => /^(TAURI_(?:SIGNING_)?PRIVATE_KEY(?:_PASSWORD|_PATH)?|SNAPPER_SIGN_CONFIG)$/i.test(key))) {
    throw Error('내부 검사에 서명 설정을 전달하지 마세요.');
  }
  if (!present('package-lock.json') || !present('src-tauri/Cargo.lock')) {
    throw Error('검토한 잠금 파일 두 개가 모두 있어야 합니다.');
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url),'utf8'));
    preflight(process.env,pkg.version,file => existsSync(new URL('../'+file,import.meta.url)));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
