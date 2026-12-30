import { readFileSync } from 'node:fs';
import { isIP } from 'node:net';
import { URL } from 'node:url';

export const UPDATE_TARGET = 'windows-x86_64-nsis';
export const MAX_PACKAGE = 512 * 1024 * 1024;
export const MAX_MANIFEST = 64 * 1024;
export const suffix = '/releases/latest/download/latest.json';
const only = (obj, fields) => !!obj && typeof obj === 'object' && !Array.isArray(obj) &&
  Object.keys(obj).sort().join(',') === [...fields].sort().join(',');

export function decode64(value) {
  if (typeof value !== 'string' || !value.length || value.length > 8192 ||
      !/^[A-Za-z0-9+/]+={0,2}$/.test(value)) throw Error('서명 자료 형식을 확인하세요.');
  const bytes = Buffer.from(value, 'base64');
  if (bytes.toString('base64') !== value) throw Error('서명 자료 형식을 확인하세요.');
  return bytes;
}

export function publicKey(pubkey) {
  const lines = decode64(pubkey).toString('utf8').trimEnd().split(/\r?\n/);
  if (lines.length !== 2 || !lines[0].startsWith('untrusted comment: ')) throw Error('업데이트 공개 키가 필요합니다.');
  const bytes = decode64(lines[1]);
  if (bytes.length !== 42 || bytes.toString('latin1', 0, 2) !== 'Ed') throw Error('공개 키 형식을 확인하세요.');
  return bytes;
}

export function validateChannels(channels) {
  if (!only(channels, ['test','production'])) throw Error('채널 목록을 확인하세요.');
  for (const mode of ['test', 'production']) {
    const profile = channels[mode];
    if (profile === null) continue;
    if (!only(profile, ['endpoint','pubkey','publisher']) ||
        typeof profile.publisher !== 'string' || !/^[a-f0-9]{40}$/.test(profile.publisher) ||
        typeof profile.endpoint !== 'string' || !URL.canParse(profile.endpoint)) {
      throw Error('배포 설정의 주소와 게시자를 확인하세요.');
    }
    const url = new URL(profile.endpoint);
    const repo = url.pathname.slice(0, -suffix.length);
    if (url.protocol !== 'https:' || url.port || url.search || url.hash || url.username || url.password ||
        url.origin + repo + suffix !== profile.endpoint || !/^\/[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(repo) ||
        !url.hostname.includes('.') || isIP(url.hostname) || url.hostname.startsWith('[') ||
        url.hostname.endsWith('.') || repo.toLowerCase() === '/yono92/snapperdrop') {
      throw Error('검토한 HTTPS 배포 저장소가 필요합니다.');
    }
    if (mode === 'production' ? url.hostname !== 'github.com' :
        /(^|\.)(github\.com|githubusercontent\.com)$/.test(url.hostname)) {
      throw Error('시험용 원점과 공개 배포처를 분리하세요.');
    }
    publicKey(profile.pubkey);
  }
  if (channels.test && channels.production &&
    publicKey(channels.test.pubkey).subarray(10).equals(publicKey(channels.production.pubkey).subarray(10))) {
    throw Error('시험용과 운영용 업데이트 키를 분리하세요.');
  }
  return channels;
}

export function loadChannels() {
  return validateChannels(JSON.parse(readFileSync(new URL('../src-tauri/update-channels.json', import.meta.url), 'utf8')));
}

export function channelSettings(mode, channels = loadChannels()) {
  if (!['test','production'].includes(mode)) throw Error('배포 채널을 확인하세요.');
  const profile = validateChannels(channels)[mode];
  if (!profile) throw Error('해당 채널의 배포처, 게시자와 공개 키가 아직 승인되지 않았습니다.');
  return profile;
}

export function updaterConfig(profile) {
  return {
    pubkey: profile.pubkey, endpoints: [profile.endpoint], requireSignedVersion: true,
    allowDowngrades: false, windows: { installMode: 'passive' },
  };
}

export function installerUrl(profile, version, filename) {
  return profile.endpoint.slice(0, -suffix.length) + '/releases/download/v' + version + '/' + filename;
}
