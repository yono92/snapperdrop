import { test,expect } from 'vitest';
import { randomUUID } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmdirSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { appRecord, recordApp } from '../../scripts/record-app.mjs';

test('빌드 원본이 복원돼도 NSIS에 전달한 바이트와 해시 대상은 보존한다', () => {
  const id = randomUUID();
  const root = join(process.cwd(),'.tools','패키지 검증 '+id);
  const tree = ['src-tauri','target','x86_64-pc-windows-msvc','release'];
  const release = join(root,...tree);
  const folder = join(root,'.tools','bundle');
  mkdirSync(release,{recursive:true});
  mkdirSync(folder,{recursive:true});
  const exe = join(release,'snapperdrop.exe');
  const other = join(root,'other.exe');
  const output = appRecord(root,id);
  try {
    const source = 'MZ fixture __TAURI_BUNDLE_TYPE_VAR_UNK';
    const included = 'MZ fixture __TAURI_BUNDLE_TYPE_VAR_NSS';
    writeFileSync(exe,source);
    writeFileSync(other,included);
    expect(() => appRecord(root,'../invalid')).toThrow();
    expect(() => recordApp(root,id,other,true)).toThrow();
    expect(() => recordApp(root,id,exe,true)).toThrow();
    expect(existsSync(output)).toBe(false);
    writeFileSync(exe,included);
    recordApp(root,id,exe,true);
    expect(() => recordApp(root,id,exe,true)).toThrow();
    writeFileSync(exe,source);
    expect(readFileSync(output,'utf8')).toBe(included);
    const hook = readFileSync('src-tauri/windows/record-app.nsh','utf8');
    expect(hook).toContain('!macro NSIS_HOOK_PREINSTALL');
    expect(hook).toContain('"${MAINBINARYSRCPATH}"');
    expect(hook).toContain('!execute');
    expect(hook).not.toMatch(/^\s*(?:Exec|ExecWait|Run|File|Delete|!system)\b/im);
  } finally {
    for (const file of [output,other,exe]) if (existsSync(file)) unlinkSync(file);
    for (let i=tree.length;i>0;i--) rmdirSync(join(root,...tree.slice(0,i)));
    rmdirSync(folder);
    rmdirSync(join(root,'.tools'));
    rmdirSync(root);
  }
});
