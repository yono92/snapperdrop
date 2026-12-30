// 자동 공개 기능은 없다. 로컬 도구와 시험에서 동일한 파일·증거 판정 규칙을 공유한다.
import { createHash, createPublicKey, verify } from 'node:crypto';
import { installerName, applicationVersion } from './release-tools.mjs';
import { utcMillis } from './acceptance.mjs';
import { publicKey, decode64, installerUrl, UPDATE_TARGET, MAX_PACKAGE, MAX_MANIFEST } from './update-channel.mjs';

export const digest = content => createHash('sha256').update(content).digest('hex');
const hash = value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);
const requireValid = (condition, issue) => { if (!condition) throw Error(issue); };
const filled = s => typeof s === 'string' && s.trim().length > 0;
const iso = s => Number.isFinite(utcMillis(s));
const within = (value, limit) => filled(value) && [...value].length <= limit;

// Tauri CLI가 내보낸 Minisign 형식을 읽고 서명 2개를 Node의 표준 Ed25519 구현으로 검증한다.
// 원본 바이트와 신뢰 주석의 검증이 모두 끝나야 파일명과 버전을 신뢰한다.
export function inspectPackage(bytes, profile, version, signature) {
  requireValid(Buffer.isBuffer(bytes) && bytes.length > 2 && bytes.length <= MAX_PACKAGE &&
    bytes[0] === 77 && bytes[1] === 90,'Windows용 설치 파일을 확인하세요.');
  verifySignedFile(bytes,profile.pubkey,signature,installerName(version),version);
}

export function verifySignedFile(bytes, pubkey, signature, name, version) {
  try {
    const pk = publicKey(pubkey);
    const lines = decode64(signature).toString('utf8').trimEnd().split(/\r?\n/);
    requireValid(lines.length === 4 && lines[0].startsWith('untrusted comment: ') &&
      lines[2].startsWith('trusted comment: '));
    const encoded = decode64(lines[1]);
    const global = decode64(lines[3]);
    const comment = lines[2].slice('trusted comment: '.length);
    requireValid(encoded.length === 74 && global.length === 64 && encoded.subarray(2,10).equals(pk.subarray(2,10)));
    const key = createPublicKey({format:'jwk', key:{kty:'OKP',crv:'Ed25519',x:pk.subarray(10).toString('base64url')}});
    const algorithm = encoded.subarray(0,2).toString('latin1');
    requireValid(algorithm === 'ED' || algorithm === 'Ed');
    const payload = algorithm === 'ED' ? createHash('blake2b512').update(bytes).digest() : bytes;
    const sig = encoded.subarray(10);
    requireValid(verify(null,payload,key,sig) &&
      verify(null,Buffer.concat([sig,Buffer.from(comment)]),key,global));
    const fields = comment.split('\t');
    requireValid(fields.length === 3 && /^timestamp:\d+$/.test(fields[0]) &&
      fields[1] === 'file:' + name && fields[2] === 'version:' + version);
  } catch {
    throw Error('업데이트 서명과 게시자 키, 파일명 또는 서명된 버전이 일치하지 않습니다.');
  }
}

export function createFeed(profile, version, notes, published, signature) {
  const filename = installerName(version);
  requireValid(within(notes,2000) && notes === notes.trim() &&
    !/[\p{Cc}\p{Cf}]/u.test(notes.replaceAll('\n','')) &&
    !/https?:\/\/|[a-z]:[\\/]|\\\\|\/(?:Users|home|var|tmp)\/|github_pat_|gh[opsu]_|-----BEGIN /i.test(notes),
    '공개용 변경 요약에 민감한 값이나 지원하지 않는 문자가 있습니다.');
  requireValid(iso(published) && utcMillis(published) <= Date.now(), 'UTC 발행 시각을 확인하세요.');
  decode64(signature);
  const manifest = JSON.stringify({
    version, notes, pub_date:published,
    platforms:{ [UPDATE_TARGET]:{ url:installerUrl(profile,version,filename), signature } },
  },null,2)+'\n';
  requireValid(Buffer.byteLength(manifest) <= MAX_MANIFEST,'배포 정보가 너무 큽니다.');
  return manifest;
}

export function checkCandidate(c, channel, bytes, signature, manifest) {
  requireValid(c?.product === 'SnapperDrop' && c.target === 'x86_64-pc-windows-msvc' &&
    c.filename === installerName(c.version) && c.bytes === bytes.length &&
    c.sha256 === digest(bytes) && hash(c.appSha256) && c.signature === 'Valid' && c.appSignature === 'Valid' &&
    c.update?.publisher === channel.publisher && ['test','production'].includes(c.update.channel) &&
    c.update.manifestSha256 === digest(manifest) && c.update.signatureSha256 === digest(signature),
    '설치 후보와 서명·해시·플랫폼 정보가 일치하지 않습니다.');
  inspectPackage(bytes,channel,c.version,signature);
  const data = JSON.parse(manifest);
  requireValid(createFeed(channel,c.version,data.notes,c.builtUtc,signature) === manifest,
    '정식 배포 정보와 일치하지 않습니다.');
}

const checks = [
  ['SC-001',12], ['SC-002',1], ['SC-003',5], ['SC-004',16],
  ['SC-005',7], ['SC-007',2], ['SC-008',2],
];

export function updateReport(c) {
  return {
    version:c.version, installerSha256:c.sha256, manifestSha256:c.update.manifestSha256, target:UPDATE_TARGET,
    role:c.version === '0.1.0' ? 'baseline' : 'upgrade',
    environment:'', peerVersion:'', peerSha256:'', testedUtc:'',
    checks:checks.map(([id,minimum]) => ({id,minimum,passed:null,failed:null,evidence:''})),
    upgrades:[1,2,3].map(run => ({run, firstReadSeconds:null, restarts:null, recentJobs:null,
      unsolicitedCaptures:null, settingsPreserved:null, pixelsMatched:null, userFilesIntact:null,
      captureAndDrop:null,evidence:''})),
  };
}

function compare(a,b) {
  const v = applicationVersion(a).split('.').map(Number);
  const w = applicationVersion(b).split('.').map(Number);
  return v[0]-w[0] || v[1]-w[1] || v[2]-w[2];
}

export function verifyReport(c, report) {
  const base = updateReport(c);
  const requireEvidence = condition => requireValid(condition,'005 시험표의 대상·시간·실측 증거를 확인하세요.');
  for (const key of ['version','installerSha256','manifestSha256','target','role']) {
    requireEvidence(report?.[key] === base[key]);
  }
  requireEvidence(utcMillis(c.builtUtc) <= utcMillis(report.testedUtc) &&
    utcMillis(report.testedUtc) <= Date.now() && filled(report.environment) &&
    hash(report.peerSha256) && report.peerSha256 !== c.sha256);
  requireEvidence(base.role === 'baseline' ? compare(report.peerVersion, c.version) > 0 :
    compare(report.peerVersion, c.version) < 0);
  if (c.version === '0.1.0') requireEvidence(report.peerVersion === '0.1.1');
  if (c.version === '0.1.1') requireEvidence(report.peerVersion === '0.1.0');
  requireEvidence(Array.isArray(report.checks) && report.checks.length === checks.length);
  for (const [id, minimum] of checks) {
    const row = report.checks.find(r => r?.id === id);
    requireEvidence(row?.minimum === minimum && Number.isSafeInteger(row.passed) &&
      row.passed >= minimum && row.failed === 0 && filled(row.evidence));
  }
  requireEvidence(Array.isArray(report.upgrades) && report.upgrades.length === 3);
  for (const run of [1,2,3]) {
    const row = report.upgrades.find(r => r?.run === run);
    requireEvidence(row?.firstReadSeconds === 899 && row.restarts === 1 && row.recentJobs === 0 &&
      row.unsolicitedCaptures === 0 && row.settingsPreserved === true && row.pixelsMatched === true &&
      row.userFilesIntact === true && row.captureAndDrop === true && filled(row.evidence));
  }
}

const next = {
  initial:['prepared'], prepared:['verified','rejected'], verified:['approved','rejected'],
  approved:['published','withdrawn'], published:['withdrawn'], withdrawn:[], rejected:[],
};

export function nextRecord(previous,c,status,proof = null) {
  const identity = { channel:c.update.channel, version:applicationVersion(c.version), target:UPDATE_TARGET,
    candidateSha256:digest(JSON.stringify(c)),
    sha256:c.sha256, manifestSha256:c.update.manifestSha256, appSha256:c.appSha256,
    signatureSha256:c.update.signatureSha256, publisher:c.update.publisher };
  const state = previous ? previous.status : 'initial';
  requireValid(next[state]?.includes(status), '후보의 승인 순서 또는 버전 재사용을 확인하세요.');
  if (previous) {
    requireValid(Object.keys(identity).every(key => identity[key] === previous[key]),
      '기록된 후보의 내용이나 채널을 바꿀 수 없습니다.');
  }
  if (['verified','approved','published'].includes(status)) {
    requireValid(hash(proof) && (!previous?.proof || proof === previous.proof), '후보의 실측 기록이 바뀌었습니다.');
  }
  return {...identity,status,proof:proof ?? previous?.proof ?? null};
}

export const canStage = record => record?.status === 'approved' && hash(record.proof);
