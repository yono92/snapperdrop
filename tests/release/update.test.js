import { afterEach, expect, test } from 'vitest';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmdirSync, unlinkSync, writeFileSync } from 'node:fs';
import { randomUUID } from 'node:crypto';
import { join } from 'node:path';
import { history, appendRecord, decisionTemplate, publicFiles, inspectOutbox, stage } from '../../scripts/update-release.mjs';
import { createHash, generateKeyPairSync, sign } from 'node:crypto';
import { installerName } from '../../scripts/release-tools.mjs';
import { createFeed, inspectPackage, updateReport, verifyReport, digest, checkCandidate,
  nextRecord, canStage } from '../../scripts/update-artifacts.mjs';
import { acceptRequest, serveUpdate } from './update-feed.mjs';

const b64 = data => Buffer.from(data).toString('base64');
const version = '0.1.1';
const filename = installerName(version);
const body = Buffer.from('MZ SnapperDrop unit test payload');
const builtUtc = '2024-01-01T00:00:00.000Z';
const notes = '개선한 배율 처리\n자동 확인을 선택할 수 있습니다.';
const signPair = generateKeyPairSync('ed25519');
const keyId = Buffer.alloc(8, 9);
const raw = Buffer.from(signPair.publicKey.export({format:'jwk'}).x, 'base64url');
const channel = {
  endpoint:'https://updates.example.test/demo/app/releases/latest/download/latest.json',
  pubkey:b64('untrusted comment: isolated fixture\n'+b64(Buffer.concat([Buffer.from('Ed'), keyId, raw]))+'\n'),
  publisher:'13'.repeat(20),
};
function signed(candidate = version, name = filename) {
  const data = createHash('blake2b512').update(body).digest();
  const sig = sign(null, data, signPair.privateKey);
  const comment = 'timestamp:1704067200\tfile:'+name+'\tversion:'+candidate;
  const whole = sign(null, Buffer.concat([sig,Buffer.from(comment)]), signPair.privateKey);
  return b64('untrusted comment: unit test\n'+b64(Buffer.concat([Buffer.from('ED'),keyId,sig]))+
    '\ntrusted comment: '+comment+'\n'+b64(whole)+'\n');
}
const signature = signed();
const manifest = createFeed(channel, version, notes, builtUtc, signature);
const candidate = {
  product:'SnapperDrop', version, filename, target:'x86_64-pc-windows-msvc', builtUtc,
  packageLockSha256:digest('npm'), cargoLockSha256:digest('cargo'),
  signature:'Valid', appSignature:'Valid', bytes:body.length, sha256:digest(body), appSha256:'aa'.repeat(32),
  update:{ channel:'test', manifestSha256:digest(manifest), signatureSha256:digest(signature),
    publisher:channel.publisher },
};
function reportFor(c = candidate) {
  const result = updateReport(c);
  result.testedUtc = '2024-01-02T10:00:00Z';
  result.peerVersion = '0.1.0';
  result.peerSha256 = '35'.repeat(32);
  result.environment = 'Windows 11 x64 test';
  for (const check of result.checks) {
    check.passed = check.minimum;
    check.failed = 0;
    check.evidence = '시험용 모의 기록';
  }
  for (const row of result.upgrades) {
    Object.assign(row, {firstReadSeconds:899, restarts:1, recentJobs:0, settingsPreserved:true,
      pixelsMatched:true, userFilesIntact:true, captureAndDrop:true, unsolicitedCaptures:0,
      evidence:'독립 실측 형식 시험 '+row.run});
  }
  return result;
}

test('최종 바이트와 게시자, 공개 키, 서명에 포함된 파일명과 버전을 독립적으로 대조한다', () => {
  expect(() => inspectPackage(body, channel, version, signature)).not.toThrow();
  for (const [data, value] of [
    [body,''], [Buffer.concat([body,Buffer.from('changed')]),signature],
    [body,signed('0.1.0')], [body,signed(version,'Other.exe')], [body,'INVALID-SAMPLE'],
    [body,b64(Buffer.from(signature,'base64').toString().replace('0.1.1','0.1.2'))],
  ]) expect(() => inspectPackage(data,channel,version,value)).toThrow();
  expect(() => inspectPackage(body, {...channel,pubkey:'unknown'},version,signature)).toThrow();
});

test('준비된 파일과 버전·대상·양쪽 서명·처음 검증한 해시의 일치를 요구한다', () => {
  const inspect = (meta, feed = manifest) => checkCandidate(meta, channel, body, signature, feed);
  expect(() => inspect(candidate)).not.toThrow();
  for (const wrong of [
    {signature:'Unverified'}, {appSignature:'NoTimestamp'}, {target:'other'}, {version:'0.1.0'},
    {sha256:'0'.repeat(64)}, {bytes:0}, {update:{ ...candidate.update, publisher:'22'.repeat(20) }},
  ]) expect(() => inspect({...candidate,...wrong})).toThrow();
  for (const feed of [manifest+' ', manifest.replace('windows-x86_64-nsis','linux-x86_64'),
    manifest.replace('개선한','바뀐'), manifest.replace('updates.example.test','other.example.test')]) {
    expect(() => inspect(candidate,feed)).toThrow();
    if (!feed.includes('바뀐')) {
      expect(() => inspect({...candidate, update:{ ...candidate.update,manifestSha256:digest(feed) }}, feed)).toThrow();
    }
  }
});

test('평문 변경 요약만 받고 비공개 경로·제어 문자·토큰·잘못된 시각은 거부한다', () => {
  for (const value of ['', 'x'.repeat(2001), 'line\u0000end','C:\\Users\\private', 'https://internal.example/test',
    '/home/demo/app', 'ghp_'+'x'.repeat(36)]) {
    expect(() => createFeed(channel,version,value,builtUtc,signature)).toThrow();
  }
  expect(() => createFeed(channel,version,notes,'now',signature)).toThrow();
});

test('아직 관측하지 않은 결과나 다른 해시, 틀린 기준, 899초 경계 미달은 승인 근거가 될 수 없다', () => {
  expect(() => verifyReport(candidate, updateReport(candidate))).toThrow();
  expect(() => verifyReport(candidate, reportFor())).not.toThrow();
  for (const change of [
    r => {r.peerVersion = '0.1.2';}, r => {r.peerSha256 = candidate.sha256;},
    r => {r.installerSha256 = '33'.repeat(32);}, r => {r.manifestSha256 = '01'.repeat(32);},
    r => {r.upgrades[0].firstReadSeconds = 898;}, r => {r.upgrades.pop();},
    r => {r.upgrades[2].run = 1;}, r => {r.upgrades[0].pixelsMatched = false;},
    r => {r.checks[0].failed = 1;}, r => {r.checks[0].minimum = 0;},
    r => {r.testedUtc = '2023-12-01T00:00:00Z';},
  ]) {
    const report = reportFor();
    change(report);
    expect(() => verifyReport(candidate, report)).toThrow();
  }
});

test('정상 후보만 승인을 거쳐 내보내며 거부·철회·다른 바이트로 같은 버전 재사용을 차단한다', () => {
  const testDigest = digest('private proof');
  const prepared = nextRecord(null,candidate,'prepared');
  expect(canStage(prepared)).toBe(false);
  expect(() => nextRecord(prepared,candidate,'approved',testDigest)).toThrow();
  const rejected = nextRecord(prepared,candidate,'rejected',testDigest);
  expect(() => nextRecord(rejected,candidate,'prepared')).toThrow();
  expect(() => nextRecord(rejected,candidate,'approved',testDigest)).toThrow();
  const verified = nextRecord(prepared,candidate,'verified',testDigest);
  expect(canStage(verified)).toBe(false);
  for (const change of [{ packageLockSha256:digest('다른 npm') }, { cargoLockSha256:digest('다른 cargo') },
    { builtUtc:'2024-01-01T00:00:01.000Z' }]) {
    expect(() => nextRecord(verified,{...candidate,...change},'approved',testDigest)).toThrow();
  }
  expect(() => nextRecord(verified,{...candidate,sha256:'01'.repeat(32)},'approved',testDigest)).toThrow();
  expect(() => nextRecord(verified,candidate,'approved',digest('changed'))).toThrow();
  const approved = nextRecord(verified,candidate,'approved',testDigest);
  expect(canStage(approved)).toBe(true);
  const published = nextRecord(approved,candidate,'published',testDigest);
  const withdrawn = nextRecord(published,candidate,'withdrawn',testDigest);
  expect(canStage(withdrawn)).toBe(false);
  for (const state of ['published','approved','prepared','verified']) {
    expect(() => nextRecord(withdrawn,candidate,state,testDigest)).toThrow();
  }
});

test('시험 전용 응답은 다른 주소를 거부하고 누락·철회·끊김을 재현한다', () => {
  const test = (file, mode) => serveUpdate({filename,manifest,body},channel,file,mode);
  expect(test(channel.endpoint,'normal').status).toBe(200);
  for (const mode of ['withdrawn','missing']) expect(test(channel.endpoint,mode).status).toBe(404);
  expect(test('https://other.example.test/demo/app/releases/latest/download/latest.json','normal').status).toBe(404);
  const url = JSON.parse(manifest).platforms['windows-x86_64-nsis'].url;
  const cut = test(url,'interrupted');
  expect(cut.data.length).toBeLessThan(cut.length);
  expect(test(url,'normal').data.equals(body)).toBe(true);
});

test('요청 필드에 식별 정보, 토큰, 쿠키, 매개변수, 본문과 다른 원점을 허용하지 않는다', () => {
  const headers = {host:'updates.example.test','user-agent':'SnapperDrop-Updater',
    'cache-control':'no-cache, no-store','accept-encoding':'identity',accept:'*/*'};
  const req = {method:'GET',headers,url:new URL(channel.endpoint).pathname};
  expect(acceptRequest(req,headers.host)).toBe(true);
  for (const name of ['referer','cookie','authorization','content-length','transfer-encoding',
    'x-device-id','x-path','x-filename','x-extra','user-agent','host']) {
    expect(acceptRequest({...req,headers:{...headers,[name]:'금지된 값'}},headers.host)).toBe(false);
  }
  for (const change of [{method:'POST'},{url:req.url+'?uid=1'},{url:channel.endpoint}]) {
    expect(acceptRequest({...req,...change},headers.host)).toBe(false);
  }
});

test('두 진입점에서 시험할 버전·대상·서명·응답 오류를 동일한 시료로 만든다', () => {
  const read = mode => JSON.parse(serveUpdate({filename,manifest,body},channel,channel.endpoint,mode).data);
  expect(read('same').version).toBe('0.1.0');
  expect(read('older').version).toBe('0.0.9');
  expect(read('prerelease').version).toBe('0.1.1-rc.1');
  expect(read('other-target').platforms['windows-x86_64-nsis']).toBeUndefined();
  expect(read('changed').version).not.toBe(version);
  expect(() => read('malformed')).toThrow();
  for (const mode of ['untrusted','unsigned']) {
    const sig = read(mode).platforms['windows-x86_64-nsis'].signature;
    expect(() => inspectPackage(body,channel,version,sig)).toThrow();
  }
  const rotated = signed();
  const feed = serveUpdate({filename,manifest,body,testSignature:rotated},channel,channel.endpoint,'normal');
  const asset = JSON.parse(feed.data).platforms['windows-x86_64-nsis'];
  expect(asset.signature).toBe(rotated);
  expect(serveUpdate({filename,manifest,body},channel,asset.url,'corrupt').data.equals(body)).toBe(false);
});

const workspace = [];
function ledgerFixture() {
  const dir = join(process.cwd(),'.tools','승인 기록 '+randomUUID());
  const ledger = join(dir,'ledger');
  const outbox = join(dir,'v'+version);
  mkdirSync(ledger,{recursive:true});
  workspace.push({dir,ledger,outbox});
  const decision = action => ({...decisionTemplate(candidate,action),reviewer:'테스트 담당자',
    evidence:'시험용 검토 기록',decidedUtc:new Date().toISOString()});
  const proof = digest('004/005 검증 근거');
  const record = (status,review) => appendRecord(ledger,candidate,status,
    ['verified','approved','published'].includes(status) ? proof : null,review);
  record('prepared');
  return {dir,ledger,outbox,proof,record,decision};
}
afterEach(() => {
  for (const {dir,ledger,outbox} of workspace.splice(0)) {
    for (const folder of [outbox,ledger,dir]) {
      if (!existsSync(folder)) continue;
      for (const file of readdirSync(folder, {withFileTypes:true})) {
        if (file.isFile()) unlinkSync(join(folder,file.name));
      }
      rmdirSync(folder);
    }
  }
});

test('저장한 승인 이력에서 순서·결정문·실측 해시가 바뀌면 후보를 거부한다', () => {
  const {ledger,record,decision} = ledgerFixture();
  expect(() => record('prepared')).toThrow();
  record('verified');
  for (const change of [{reviewer:''},{evidence:''},{decidedUtc:builtUtc},{version:'0.1.0'},
    {installerSha256:digest('다른 후보')},{action:'published'},{channel:'production'}]) {
    expect(() => record('approved',{...decision('approved'),...change})).toThrow();
  }
  record('approved',decision('approved'));
  expect(history(ledger,candidate).count).toBe(3);
  expect(() => history(ledger,{...candidate,sha256:digest('다른 파일')})).toThrow();
  const file = join(ledger,'002.json');
  const original = JSON.parse(readFileSync(file,'utf8'));
  writeFileSync(file,JSON.stringify({...original,proof:digest('수정된 검증표')}));
  expect(() => history(ledger,candidate)).toThrow();
  unlinkSync(file);
  expect(() => history(ledger,candidate)).toThrow();
});

test('실측 승인 후 지정한 네 파일만 선별하고 중복 내보내기와 철회 후 재공개를 차단한다', async () => {
  const {ledger,record,decision,dir,outbox,proof} = ledgerFixture();
  const exportTo = (hash = proof) => stage(outbox,ledger,dir,candidate,hash);
  writeFileSync(join(dir,'비공개 증거.txt'),'시험용 문서');
  writeFileSync(join(dir,filename),body);
  writeFileSync(join(dir,filename+'.sig'),signature);
  writeFileSync(join(dir,'SHA256SUMS.txt'),candidate.sha256+'  '+filename+'\n');
  writeFileSync(join(dir,'latest.json'),manifest+' ');
  record('verified');
  await expect(exportTo()).rejects.toThrow();
  record('approved',decision('approved'));
  await expect(exportTo(digest('변경된 실측표'))).rejects.toThrow();
  await expect(exportTo()).rejects.toThrow();
  expect(existsSync(outbox)).toBe(false);
  writeFileSync(join(dir,'latest.json'),manifest);
  await exportTo();
  expect(readdirSync(outbox).sort()).toEqual([...publicFiles(candidate).keys()].sort());
  expect(readdirSync(outbox)).toHaveLength(4);
  await inspectOutbox(outbox,candidate);
  await expect(exportTo()).rejects.toThrow();
  record('published',decision('published'));
  record('withdrawn',decision('withdrawn'));
  expect(history(ledger,candidate).prior.status).toBe('withdrawn');
  await expect(stage(join(dir,'v2'),ledger,dir,candidate,proof)).rejects.toThrow();
  writeFileSync(join(outbox,filename),'손상됨');
  await expect(inspectOutbox(outbox,candidate)).rejects.toThrow();
  writeFileSync(join(outbox,'private.txt'),'기밀');
  await expect(inspectOutbox(outbox,candidate)).rejects.toThrow();
});
