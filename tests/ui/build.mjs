import { build } from 'vite';
import { resolve } from 'node:path';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { applicationVersion } from '../../scripts/release-tools.mjs';

export async function compilePreview(folder) {
  const bundle = await build({
    configLoader: Number(process.versions.node.split('.')[0]) >= 24 ? 'native' : 'bundle',
    configFile: resolve('vite.config.ts'),
    build: {
      write: false,
      lib: { entry: resolve('tests/ui/harness.ts'), name: 'SnapperDropTest', formats: ['iife'] },
      cssCodeSplit: false,
    },
  });
  const output = (Array.isArray(bundle) ? bundle[0] : bundle).output;
  const js = output.filter(f => f.type === 'chunk');
  const css = output.filter(f => f.fileName.endsWith('.css'));
  if (js.length !== 1 || !css.length) throw new Error('단일 화면 시험 번들을 만들 수 없습니다.');
  const filename = resolve(folder, 'card.html');
  await mkdir(folder, { recursive: true });
  const html = '<!doctype html><html lang="ko"><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width, initial-scale=1">' +
    '<title>SnapperDrop · 화면 시험</title><style>body{margin:0}' +
    css.map(c => c.source).join('\n') + '</style></head><body><div id="app"></div><script>' +
    js[0].code.replaceAll(/<\/script/gi, '<\\/script') + '</script></body></html>';
  await writeFile(filename, html);
  return filename;
}

export async function demoPage(card, folder) {
  const html = await readFile(card, 'utf8');
  const version = applicationVersion(JSON.parse(await readFile('package.json', 'utf8')).version);
  const [template, logo] = await Promise.all([
    readFile('tests/ui/preview.html', 'utf8'), readFile('assets/snapper.svg', 'base64'),
  ]);
  const result = template
    .replace('<!--VERSION-->', version)
    .replace('<!--LOGO-->', () => '<img alt="" src="data:image/svg+xml;base64,' + logo + '">')
    .replace('<!--APP_STYLES-->', () => html.slice(html.indexOf('<style>'), html.indexOf('</head>')))
    .replace('<!--APP_CODE-->', () => html.slice(html.indexOf('<script>'), html.lastIndexOf('</body>')));
  const file = resolve(folder, 'SnapperDrop-' + version + '-UI.html');
  await mkdir(folder, { recursive: true });
  await writeFile(file, result);
  return file;
}

if (process.argv.includes('--preview')) {
  const card = await compilePreview('.tools/ui');
  console.log('오프라인 UI 미리보기 ·', await demoPage(card, 'artifacts'));
}
