// 실제 브라우저에서 레이아웃과 HTML 파일 입력을 검사한다. 운영체제 드롭 실측은 별도다.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { compilePreview } from './build.mjs';

const folder = '.tools/ui';
const card = pathToFileURL(await compilePreview(folder)).href;
const channel = process.env.SNAPPER_BROWSER;
if (channel && !['msedge', 'chrome', 'chromium'].includes(channel)) throw Error('지원하지 않는 시험 브라우저');
const browser = await chromium.launch({ channel, headless: true, chromiumSandbox: true });
try {
  const page = await browser.newPage({ offline: true, reducedMotion: 'reduce' });
  page.setDefaultTimeout(5000);
  const issues = [];
  page.on('pageerror', error => issues.push(error.name));
  page.on('request', request => {
    if (!/^(file|blob|data):/.test(request.url())) issues.push('외부 요청');
  });

  for (const [width, height] of [[330, 425], [416, 490]]) {
    await page.setViewportSize({ width, height });
    for (const colorScheme of ['light', 'dark']) {
      await page.emulateMedia({ colorScheme });
      for (const count of [0, 1, 2, 3, 4, 5]) {
        await page.goto(card + '?count=' + count);
        await page.waitForFunction(n =>
          window.testCalls?.some(call => call.cmd === 'card_ready') &&
          document.querySelectorAll('.photo').length === n, count);
        await page.waitForFunction(() => Array.from(document.images).every(i => i.complete && i.naturalWidth));
        const layout = await page.evaluate(() => {
          const shell = document.querySelector('.shell');
          const bounds = element => element.getBoundingClientRect();
          const photos = Array.from(document.querySelectorAll('button.photo'), bounds);
          const controls = Array.from(document.querySelectorAll('button:not(.photo)'), bounds);
          return {
            visible: [...photos, ...controls].every(r => r.x >= 0 && r.y >= 0 &&
              r.width > 0 && r.height > 0 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1),
            overflow: shell.scrollWidth > shell.clientWidth || shell.scrollHeight > shell.clientHeight + 1,
            overlap: controls.some(c => photos.some(p => c.left < p.right && c.right > p.left &&
              c.top < p.bottom && c.bottom > p.top)),
          };
        });
        assert.deepEqual(layout, {visible: true, overflow: false, overlap: false},
          [width, height, colorScheme, count, JSON.stringify(layout)].join(' · '));
        assert.equal(await page.locator('.bundle').count(), Number(count > 1));
        await page.screenshot({ path: resolve(folder, [width, colorScheme, count].join('-') + '.png') });
      }
      await page.goto(card + '?count=3&updates=plain&no-tray');
      await page.waitForFunction(() => window.testCalls?.some(c => c.cmd === 'get_update_status'));
      await page.getByRole('button', { name:'단축키와 실행 설정' }).click();
      await page.getByRole('button', { name:/업데이트 설정/ }).click();
      const panel = page.locator('[aria-label="SnapperDrop 업데이트"]');
      await panel.getByRole('button', { name:'업데이트 확인' }).click();
      await panel.getByText('새 버전을 사용할 수 있어요').waitFor();
      assert.equal(await panel.locator('.notes p a, .notes p b').count(),0);
      assert.match(await panel.locator('.notes p').textContent(), /<b>테스트<\/b>/);
      assert.ok(await panel.evaluate(el => el.scrollWidth <= el.clientWidth + 1));
      await panel.getByRole('button', { name:'다운로드', exact:true }).click();
      await panel.getByRole('button', { name:'다운로드 취소' }).waitFor();
      await page.evaluate(() => window.testUpdates.ready());
      await panel.getByRole('button', { name:'설치 검토' }).click();
      await panel.getByRole('button', { name:'설치하고 다시 시작' }).waitFor();
      assert.ok(await panel.evaluate(el => el.scrollWidth <= el.clientWidth + 1));
      await page.screenshot({path:resolve(folder, [width,colorScheme,'update'].join('-')+'.png')});
      await page.keyboard.press('Escape');
      await panel.getByRole('button', { name:'설치 검토' }).waitFor();
      await panel.getByRole('button', { name:'나중에' }).click();
      assert.equal(await page.evaluate(() => window.testCalls.filter(c => c.cmd === 'install_update').length),0);

      await page.goto(card+'?count=5&editor=real');
      await page.getByRole('button',{name:'사진 편집',exact:true}).click();
      const editor = page.locator('.studio');
      const fits = () => editor.evaluate(el => {
        const root = el.closest('.shell');
        return root.scrollWidth <= root.clientWidth+1 && root.scrollHeight <= root.clientHeight+1 &&
          [...el.querySelectorAll('button')].every(button => {
            const box = button.getBoundingClientRect();
            return box.x>=0 && box.y>=0 && box.right<=innerWidth+1 && box.bottom<=innerHeight+1;
          });
      });
      const surface = editor.locator('.surface');
      await surface.waitFor();
      assert.ok(await fits(), '작은 화면에서 편집 도구가 잘립니다.');
      await editor.getByRole('button',{name:'2번 사진만 편집'}).click();
      await editor.getByRole('button',{name:'가리기',exact:true}).click();
      await surface.focus();
      for (const key of ['Enter','ArrowRight','ArrowDown','Enter']) await page.keyboard.press(key);
      await editor.locator('svg rect[fill="#17252b"]').waitFor({state:'attached'});
      await page.screenshot({path:resolve(folder,[width,colorScheme,'edit'].join('-')+'.png')});
      await editor.getByRole('button',{name:'결과 만들기'}).click();
      await page.getByRole('button',{name:'원본으로'}).click();
      assert.equal(await page.locator('button.photo').count(),1);
      await page.getByRole('button',{name:'원본 보기',exact:true}).click();
      await page.getByRole('button',{name:'사진 편집',exact:true}).click();
      await editor.getByRole('button',{name:'세로 합치기'}).click();
      assert.ok(await fits());
      await editor.getByRole('button',{name:'결과 만들기'}).click();
      await page.getByRole('button',{name:'원본으로'}).waitFor();
      assert.equal(await page.locator('button.photo').count(),1);
      assert.equal(await page.evaluate(() => window.testCalls.filter(c => ['copy_photo','start_drag'].includes(c.cmd)).length),0);
    }
  }

  await page.goto(card + '?count=3');
  const photos = page.locator('.photo');
  for (const source of [photos.nth(1), page.locator('.bundle')]) {
    await source.waitFor();
    const bounds = await source.boundingBox();
    assert.ok(bounds);
    const [x, y] = [bounds.x + bounds.width / 2, bounds.y + bounds.height / 2];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + 12, y, { steps: 4 });
    await page.mouse.up();
    await page.getByText(/취소했습니다/).waitFor();
  }
  const drag = await page.evaluate(() => window.testCalls.filter(c => c.cmd === 'start_drag'));
  assert.deepEqual(drag.map(c => c.args.photoIds), [['p3-1'], ['p2-0', 'p3-1', 'p4-2']]);
  await page.getByRole('button', { name: '02번 사진 복사' }).click();
  await page.getByText('원본 크기로 복사했습니다.').waitFor();

  await page.goto(card + '?overlay');
  await page.locator('.surface').waitFor();
  await page.mouse.move(260, 190);
  await page.mouse.down();
  await page.mouse.move(20, 40, { steps: 3 });
  await page.mouse.up();
  await page.waitForFunction(() => window.testCalls.some(c => c.cmd === 'submit_region'));
  const rect = await page.evaluate(() => window.testCalls.find(c => c.cmd === 'submit_region').args.rect);
  assert.deepEqual(rect, { x1: 260, y1: 190, x2: 20, y2: 40 });

  await page.goto(pathToFileURL(resolve('tests/receiver/index.html')).href);
  const file = n => resolve('tests/fixtures/SnapperDrop-test-0' + n + '.png');
  for (const [expected, received, pass] of [
    ['1', [1], true], ['2', [2], true], ['all3', [3, 1, 2], true],
    ['all5', [1, 2, 3, 4, 5], true], ['all3', [1, 2], false], ['1', [2], false],
  ]) {
    await page.selectOption('#expected', expected);
    await page.setInputFiles('#files', received.map(file));
    const row = page.locator('#results li').first();
    await page.waitForFunction(() => !!document.querySelector('#results li')?.className);
    assert.equal(await row.getAttribute('class'), pass ? 'pass' : 'fail');
    await page.click('#clear');
  }
  await page.goto(pathToFileURL(resolve('tests/region/index.html')).href);
  await page.waitForSelector('#pattern');
  const baseline = await page.locator('#pattern').evaluate(canvas => canvas.toDataURL('image/png'));
  await page.setInputFiles('#file', {
    name: '기준 패턴.png', mimeType: 'image/png', buffer: Buffer.from(baseline.split(',')[1], 'base64'),
  });
  await page.waitForSelector('#results li.pass');
  await page.setInputFiles('#file', file(1));
  await page.waitForSelector('#results li.fail');
  assert.equal(await page.locator('#count').innerText(), '2회 중 1회 일치');
  const patterns = [];
  for (const n of [1, 2, 3, 4, 5]) {
    await page.selectOption('#number', String(n));
    const data = await page.locator('#pattern').evaluate(canvas => canvas.toDataURL('image/png'));
    patterns.push(Buffer.from(data.split(',')[1], 'base64'));
  }
  await page.goto(pathToFileURL(resolve('tests/receiver/index.html')).href);
  await page.selectOption('#basis', 'pattern');
  for (const [expected, ids, pass] of [
    ['1', [1], true], ['all5', [1, 2, 3, 4, 5], true], ['edited', [1, 3], true],
    ['edited', [1, 2], false], ['all3', [1, 2, 4], false],
  ]) {
    await page.selectOption('#expected', expected);
    await page.setInputFiles('#files', ids.map((n, i) => ({
      name: 'SnapperDrop-test-0' + (i + 1) + '.png', mimeType: 'image/png', buffer: patterns[n - 1],
    })));
    await page.waitForSelector('#results li.' + (pass ? 'pass' : 'fail'));
    await page.click('#clear');
  }
  assert.deepEqual(issues, []);
  console.log('브라우저 레이아웃 24개, 업데이트·사진 편집, 모의 드래그, 선택 창과 파일 입력·픽셀 검사를 통과했습니다.');
} finally {
  await browser.close();
}
