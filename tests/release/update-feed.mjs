// 시험 담당자가 별도로 실행하는 로컬 HTTPS 서버. 인증서 신뢰 설정이나 호스트 파일을 변경하지 않는다.
import { createServer } from 'node:https';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { channelSettings, UPDATE_TARGET, installerUrl } from '../../scripts/update-channel.mjs';
import { installerName, json } from '../../scripts/release-tools.mjs';
import { checkCandidate, inspectPackage } from '../../scripts/update-artifacts.mjs';

const modes = ['normal','withdrawn','missing','interrupted','corrupt','unsigned','offline',
  'same','older','prerelease','other-target','changed','untrusted','timeout','malformed'];
const missing = () => ({status:404,data:Buffer.alloc(0),length:0});

export function acceptRequest(req, host) {
  const h = req.headers;
  return req.method === 'GET' && h.host === host && /^\/[^?#\s]*$/.test(req.url) &&
    Object.keys(h).every(k => ['host','accept','accept-encoding','cache-control','user-agent','connection'].includes(k)) &&
    h['user-agent'] === 'SnapperDrop-Updater' && h['accept-encoding'] === 'identity' &&
    h['cache-control'] === 'no-cache, no-store' && (!h.accept || h.accept === '*/*');
}

export function serveUpdate(files, profile, requestUrl, mode) {
  if (!modes.includes(mode) || ['missing','withdrawn','offline'].includes(mode)) return missing();
  const feed = JSON.parse(files.manifest);
  const file = installerName(feed.version);
  const url = installerUrl(profile, feed.version, file);
  if (file !== files.filename) return missing();
  if (requestUrl === profile.endpoint) {
    const asset = feed.platforms[UPDATE_TARGET];
    asset.url = url;
    if (files.testSignature) asset.signature = files.testSignature;
    if (mode === 'unsigned') delete asset.signature;
    if (mode === 'same') feed.version = '0.1.0';
    if (mode === 'older') feed.version = '0.0.9';
    if (mode === 'prerelease') feed.version += '-rc.1';
    if (mode === 'other-target') feed.platforms = { 'linux-x86_64':asset };
    if (mode === 'changed') {
      feed.version = '0.2.0';
      asset.url = installerUrl(profile,feed.version,installerName(feed.version));
    }
    if (mode === 'untrusted') {
      const lines = Buffer.from(asset.signature,'base64').toString().split('\n');
      if (lines.length < 4) return missing();
      lines[3] = (lines[3][0] === 'A' ? 'B' : 'A')+lines[3].slice(1);
      asset.signature = Buffer.from(lines.join('\n')).toString('base64');
    }
    const data = Buffer.from(mode === 'malformed' ? '{' : JSON.stringify(feed));
    return {status:200, data, length:data.length};
  }
  if (requestUrl !== url) return missing();
  const length = files.body.length;
  let data = files.body;
  if (mode === 'interrupted') data = data.subarray(0,Math.floor(length / 2));
  if (mode === 'corrupt') {
    data = Buffer.from(data);
    data[data.length-1] ^= 1;
  }
  return {status:200,data,length};
}

function run() {
  const [folder,mode = 'normal',...extra] = process.argv.slice(2);
  if (!folder || extra.length || !modes.includes(mode)) throw Error('시험 후보 폴더와 모드를 확인하세요.');
  const source = channelSettings('test');
  const origin = new URL(source.endpoint);
  const candidate = json(join(folder,'candidate.json'));
  const filename = installerName(candidate.version);
  const manifest = readFileSync(join(folder,'latest.json'),'utf8');
  const files = {filename,manifest,body:readFileSync(join(folder,filename))};
  const actual = channelSettings(candidate.update.channel);
  checkCandidate(candidate,actual,files.body,readFileSync(join(folder,filename+'.sig'),'utf8'),manifest);
  // 운영 설치 파일은 원본을 바꾸지 않고 해당 바이트에 대한 별도 시험 키 서명만 제공한다.
  if (candidate.update.channel === 'production') {
    files.testSignature = readFileSync(process.env.SNAPPER_TEST_SIGNATURE,'utf8');
    inspectPackage(files.body,source,candidate.version,files.testSignature);
  }
  const cert = readFileSync(process.env.SNAPPER_TEST_CERT);
  const key = readFileSync(process.env.SNAPPER_TEST_TLS_KEY);
  const server = createServer({cert,key}, (req,res) => {
    if (mode === 'offline') { req.destroy(); return; }
    const allowed = acceptRequest(req,origin.host);
    if (allowed && mode === 'timeout') {
      const timer = setTimeout(() => req.destroy(), 20_000);
      res.on('close',() => clearTimeout(timer));
      return;
    }
    const response = allowed ? serveUpdate(files, source, origin.origin+req.url, mode) : missing();
    res.writeHead(response.status, {'Content-Type':req.url.endsWith('.json') ? 'application/json' : 'application/octet-stream',
      'Content-Length':response.length, 'Cache-Control':'no-store', Connection:'close'});
    res.end(response.data);
  });
  server.on('error', () => { console.error('로컬 HTTPS 시험 서버를 시작할 수 없습니다.'); process.exitCode = 1; });
  server.listen(443,'127.0.0.1',() => console.log('로컬 HTTPS 업데이트 시험 ·',mode));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try { run(); } catch { console.error('시험용 채널·후보·TLS 설정을 확인하세요.'); process.exitCode = 1; }
}
