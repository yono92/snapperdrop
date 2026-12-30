import { expect, test } from 'vitest';
import { validateChannels, channelSettings, updaterConfig } from '../../scripts/update-channel.mjs';
const key = id => Buffer.from('untrusted comment: test\n' +
  Buffer.concat([Buffer.from('Ed'), Buffer.alloc(40, id)]).toString('base64')).toString('base64');
const profile = {
  endpoint: 'https://updates.example.test/demo/app/releases/latest/download/latest.json',
  pubkey: key(1), publisher: 'aa'.repeat(20),
};
const pair = () => ({test: profile, production: { ...profile,
  endpoint: profile.endpoint.replace('updates.example.test', 'github.com'), pubkey: key(2) }});

test('승인 전 채널은 둘 다 꺼져 있으며 시험 설정을 운영으로 재사용하지 않는다', () => {
  const off = {test:null, production:null};
  expect(validateChannels(off)).toBe(off);
  for (const mode of ['test','production','default']) expect(() => channelSettings(mode, off)).toThrow();
  const settings = updaterConfig(channelSettings('test', pair()));
  expect(settings.requireSignedVersion).toBe(true);
  expect(settings.allowDowngrades).toBe(false);
  expect(settings.windows).toEqual({ installMode:'passive' });
  const same = pair();
  same.production.pubkey = profile.pubkey;
  expect(() => validateChannels(same)).toThrow();
  const sameMaterial = Buffer.concat([Buffer.from('Ed'),Buffer.alloc(8,9),Buffer.alloc(32,1)]);
  same.production.pubkey = Buffer.from('untrusted comment: other\n'+sameMaterial.toString('base64')).toString('base64');
  expect(() => validateChannels(same)).toThrow();
  expect(() => validateChannels({ ...pair(), test:pair().production })).toThrow();
});

test('임의 포트, 자격 증명, 비공개 소스 경로, 시험·운영 혼합과 추가 설정은 거부한다', () => {
  for (const override of [
    { endpoints:[] }, { pubkey:'INVALID' }, { publisher:'unknown' },
    ...['http://updates.example.test/demo/app','https://updates.example.test:8443/demo/app',
      'https://a@updates.example.test/demo/app', 'https://updates.example.test/yono92/snapperdrop',
      'https://127.0.0.1/demo/app', 'https://github.com/demo/app','https://updates.example.test/demo/../app',
    ].map(root => ({endpoint:root+'/releases/latest/download/latest.json'})),
    { endpoint: profile.endpoint+'?token=x' }, { endpoint:profile.endpoint+'#x' },
  ]) {
    expect(() => validateChannels({...pair(), test:{...profile,...override}})).toThrow();
  }
});
