// 승인 기록과 네 파일만 선별한다. 저장소 생성, 네트워크 전송, 게시·회수는 수행하지 않는다.
import { constants, copyFileSync, existsSync, lstatSync, mkdirSync, readdirSync, renameSync, rmdirSync, unlinkSync, writeFileSync } from 'node:fs';
import { randomUUID } from 'node:crypto';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { applicationVersion, installerName, json, sha256 } from './release-tools.mjs';
import { utcMillis } from './acceptance.mjs';
import { channelSettings, UPDATE_TARGET } from './update-channel.mjs';
import { digest, nextRecord, verifyReport, canStage } from './update-artifacts.mjs';

const entry = fileURLToPath(import.meta.url);
const root = resolve(dirname(entry),'..');
const operations = new Map([['prepare','prepared'],['verify','verified'],['approve','approved'],
  ['record-published','published'],['record-withdrawn','withdrawn'],['reject','rejected']]);
const document = (file, obj) => writeFileSync(file,JSON.stringify(obj,null,2)+'\n',{flag:'wx'});
const validText = value => typeof value === 'string' && value.trim().length > 0;

export function decisionTemplate(candidate, status) {
  return {
    action:status, channel:candidate.update.channel, target:UPDATE_TARGET, version:candidate.version,
    installerSha256:candidate.sha256, manifestSha256:candidate.update.manifestSha256,
    reviewer:'', decidedUtc:'', evidence:'',
  };
}

export function verifyDecision(candidate, status, decision, previous) {
  const template = decisionTemplate(candidate,status);
  for (const [field,value] of Object.entries(template)) {
    if (value === '' ? !validText(decision?.[field]) : decision?.[field] !== value) {
      throw Error('담당자 결정문을 확인하세요 · '+field);
    }
  }
  const at = utcMillis(decision.decidedUtc);
  if (!(utcMillis(previous?.recordedUtc) <= at && at <= Date.now())) throw Error('결정 시각을 확인하세요.');
}

function requireVerification(folder, internal) {
  const result = spawnSync(process.execPath,[join(root,'scripts','verify-candidate.mjs'),folder,
    ...(internal ? ['--internal'] : [])],{windowsHide:true, stdio:'inherit',cwd:root});
  if (result.error || result.status !== 0) throw Error('004 설치 후보 검증 미통과');
}

export function history(dir, candidate) {
  const files = readdirSync(dir).sort();
  let prior = null;
  for (const [i,file] of files.entries()) {
    if (file !== String(i+1).padStart(3,'0')+'.json' || !lstatSync(join(dir,file)).isFile()) {
      throw Error('배포 이력 순서를 확인하세요.');
    }
    const item = json(join(dir,file));
    const expected = nextRecord(prior,candidate,item.status,item.proof);
    const previousDigest = prior && digest(JSON.stringify(prior));
    if (Object.entries(expected).some(([key,value]) => value !== item[key]) ||
        item.previousDigest !== previousDigest || !(utcMillis(prior?.recordedUtc ?? candidate.builtUtc) <=
          utcMillis(item.recordedUtc) && utcMillis(item.recordedUtc) <= Date.now())) {
      throw Error('후보 이력과 현재 파일이 일치하지 않습니다.');
    }
    if (['approved','published','withdrawn','rejected'].includes(item.status)) {
      verifyDecision(candidate,item.status,item.decision,prior);
      if (utcMillis(item.decision.decidedUtc) > utcMillis(item.recordedUtc)) throw Error('승인 순서를 확인하세요.');
    }
    prior = item;
  }
  return {prior, count:files.length};
}

export function appendRecord(dir,candidate,status,proof,decision) {
  const {prior, count} = history(dir,candidate);
  const record = nextRecord(prior,candidate,status,proof);
  if (['approved','published','withdrawn','rejected'].includes(status)) {
    verifyDecision(candidate,status,decision,prior);
    record.decision = decision;
  }
  record.previousDigest = prior && digest(JSON.stringify(prior));
  record.recordedUtc = new Date().toISOString();
  if (!(utcMillis(prior?.recordedUtc ?? candidate.builtUtc) <= utcMillis(record.recordedUtc))) {
    throw Error('기록 시각이 후보보다 과거입니다.');
  }
  document(join(dir,String(count+1).padStart(3,'0')+'.json'),record);
  return record;
}

export function publicFiles(candidate) {
  const file = installerName(candidate.version);
  return new Map([[file,candidate.sha256],[file+'.sig',candidate.update.signatureSha256],
    ['latest.json',candidate.update.manifestSha256],
    ['SHA256SUMS.txt',digest(candidate.sha256+'  '+file+'\n')]]);
}

export async function inspectOutbox(dir,candidate) {
  const files = publicFiles(candidate);
  if (!lstatSync(dir).isDirectory() || readdirSync(dir).length !== files.size) throw Error('공개 파일 수를 확인하세요.');
  for (const [name,expected] of files) {
    const path = join(dir,name);
    if (!lstatSync(path).isFile() || await sha256(path) !== expected) {
      throw Error('선별된 공개 파일의 해시가 다릅니다.');
    }
  }
}

export async function stage(dir, ledger, source, c, proof) {
  const check = () => {
    const {prior} = history(ledger,c);
    if (!canStage(prior) || prior.proof !== proof) throw Error('현재 실측표와 연결된 공개 승인이 필요합니다.');
  };
  check();
  if (existsSync(dir)) throw Error('같은 채널과 버전의 내보내기 폴더가 이미 있습니다.');
  mkdirSync(dirname(dir),{recursive:true});
  const pending = join(dirname(dir),'.pending-'+randomUUID());
  mkdirSync(pending);
  // 검사가 끝나기 전에는 정식 태그 이름으로 폴더가 나타나지 않는다.
  const copied = [];
  try {
    for (const name of publicFiles(c).keys()) {
      const input = join(source,name);
      if (!lstatSync(input).isFile()) throw Error('일반 파일만 선별할 수 있습니다.');
      const target = join(pending,name);
      copyFileSync(input,target,constants.COPYFILE_EXCL);
      copied.push(target);
    }
    await inspectOutbox(pending,c);
    check();
    renameSync(pending,dir);
  } catch (error) {
    for (const target of copied) {
      try { unlinkSync(target); } catch { /* 임시 폴더의 잔여 파일은 공개하지 않는다. */ }
    }
    try { rmdirSync(pending); } catch { /* 생성한 빈 폴더만 정리한다. */ }
    throw error;
  }
}

async function main() {
  const [verb,folder,decisionPath,...extra] = process.argv.slice(2);
  if (verb === 'form') {
    if (!folder || extra.length || !['approved','published','withdrawn','rejected'].includes(decisionPath)) {
      throw Error('update:release -- form <후보 폴더> <결정 상태>를 지정하세요.');
    }
    const source = resolve(root,folder);
    const c = json(join(source,'candidate.json'));
    const file = join(source,'decision-'+decisionPath+'.json');
    document(file,decisionTemplate(c,decisionPath));
    console.log('아직 결정되지 않은 빈 서식 ·',file);
    return;
  }
  const status = operations.get(verb);
  const needsDecision = ['approved','published','withdrawn','rejected'].includes(status);
  if (!folder || (!status && verb !== 'stage') || extra.length || Boolean(decisionPath) !== needsDecision) {
    throw Error('update:release -- <동작> <후보 폴더> [담당자 결정문] 형식을 확인하세요.');
  }
  const source = resolve(root,folder);
  const c = json(join(source,'candidate.json'));
  const mode = c.update?.channel;
  if (!['test','production'].includes(mode)) throw Error('서명된 005 설치 후보가 필요합니다.');
  const tag = 'v'+applicationVersion(c.version);
  const ledgerBase = resolve(root,process.env.SNAPPER_RELEASE_LEDGER || 'artifacts/release-ledger');
  const ledger = join(ledgerBase,mode,tag);
  const outbox = join(root,'artifacts','outbox',mode,tag);
  const withdrawn = status === 'withdrawn' || status === 'rejected';
  if (!withdrawn) {
    channelSettings(mode);
    requireVerification(source, status === 'prepared');
  }
  if (status === 'prepared') mkdirSync(ledger,{recursive:true});
  if (!lstatSync(ledger).isDirectory()) throw Error('비공개 승인 이력이 필요합니다.');
  history(ledger,c);
  let proof = null;
  if (!withdrawn && status !== 'prepared') {
    const report = json(join(source,'update-acceptance.json'));
    verifyReport(c,report);
    proof = digest(JSON.stringify([json(join(source,'acceptance.json')),report]));
  }
  if (verb === 'stage') {
    await stage(outbox, ledger, source, c, proof);
    console.log('로컬 선별 완료 ·',outbox,'· 게시하지 않았습니다.');
    return;
  }
  if (status === 'published') await inspectOutbox(outbox,c);
  const decision = needsDecision ? json(resolve(root,decisionPath)) : undefined;
  appendRecord(ledger,c,status,proof,decision);
  console.log('로컬 이력 기록 ·',tag,mode,status,'· 외부 게시 상태를 변경하지 않았습니다.');
}

if (process.argv[1] && resolve(process.argv[1]) === entry) {
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
}
