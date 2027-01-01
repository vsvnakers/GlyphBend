// 仅启动隔离的无头浏览器，不连接现有桌面或浏览器。
import { spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import assert from 'node:assert/strict';
import { once } from 'node:events';
const dir = path.resolve('test-results');
await fs.mkdir(dir, { recursive: true });
const work = await fs.mkdtemp(path.join(dir, 'ui-workspace-'));
const app = spawn(process.env.GB_EXE || 'target/release/GlyphBend.exe', ['--serve'], {
  windowsHide: true,
  env: { ...process.env, GLYPHBEND_DATA_DIR: work },
});
app.stderr.on('data', (d) => console.log(String(d).slice(0, 100)));
let chrome;
try {
  const url = (await once(app.stdout, 'data'))[0].toString().trim();
  assert.match(url, /^http:\/\/127\.0\.0\.1:/);
  const profile = await fs.mkdtemp(path.join(dir, 'headless-'));
  chrome = spawn(
    process.env.GB_CHROME || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    [
      '--headless=new',
      '--disable-crashpad-for-testing',
      '--disable-breakpad',
      '--disable-crash-reporter',
      '--disable-extensions',
      '--no-first-run',
      '--disable-background-networking',
      '--disable-sync',
      '--user-data-dir=' + profile,
      '--remote-debugging-port=0',
      url,
    ],
    { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] },
  );
  chrome.stderr.on('data', (d) => {
    if (process.env.DEBUG) console.log(String(d).slice(0, 500));
  });
  let id = 0,
    session,
    buf = '',
    pending = new Map(),
    errors = [];
  const urlWs = await new Promise((ok, no) => {
    let t = setTimeout(() => no(Error('no browser')), 10000);
    chrome.stderr.on('data', (d) => {
      let m = String(d).match(/ws:.*?[^\s]+/);
      if (m) {
        clearTimeout(t);
        ok(m[0]);
      }
    });
    chrome.on('exit', (c) => {
      clearTimeout(t);
      no(Error('headless exited ' + c));
    });
  });
  const ws = new WebSocket(urlWs);
  await once(ws, 'open');
  ws.onmessage = (e) => {
    let msg = JSON.parse(e.data);
    if (msg.id) pending.get(msg.id)?.(msg);
    else if (msg.method === 'Runtime.exceptionThrown')
      errors.push(msg.params.exceptionDetails.exception?.description);
  };
  function send(method, params = {}, sessionId = session) {
    return new Promise((resolve, reject) => {
      let n = ++id,
        t = setTimeout(() => reject(Error('timeout ' + method)), 60000);
      pending.set(n, (m) => {
        clearTimeout(t);
        pending.delete(n);
        m.error ? reject(Error(m.error.message)) : resolve(m.result);
      });
      ws.send(JSON.stringify({ id: n, method, params, sessionId }));
    });
  }
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  await wait(2300);
  let target = (await send('Target.getTargets')).targetInfos.find(
    (t) => t.type === 'page' && t.url.startsWith(url),
  )?.targetId;
  if (!target) throw Error('No app page');
  session = (await send('Target.attachToTarget', { targetId: target, flatten: true })).sessionId;
  await send('Runtime.enable');
  await send('Page.enable');
  async function size(width, height) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(200);
  }
  await size(1440, 900);
  await wait(900);
  async function ev(expression) {
    let r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  }
  async function shot(name) {
    let r = await send('Page.captureScreenshot', { format: 'png' });
    await fs.writeFile(path.join(dir, name + '.png'), Buffer.from(r.data, 'base64'));
  }
  async function ready() {
    for (let i = 0; i < 100; i++) {
      if (await ev("!!document.querySelector('#paper path') && !paintTimer && !busyPreview && !queued"))
        return;
      await wait(40);
    }
    throw Error(
      'no rendering ' +
        (await ev("document.getElementById('notice')?.textContent+' '+document.body.innerText.slice(-190)")),
    );
  }
  console.log('UI', await ev("document.title+' '+document.body.innerText.slice(-260)"), errors);
  for (let i = 0; i < 10 && !(await ev("document.title.includes('GlyphBend')")); i++) await wait(300);
  if (!(await ev("document.title.includes('GlyphBend')"))) throw Error('Edge first load failed');
  await ready();
  const version = (await fs.readFile('Cargo.toml', 'utf8')).match(/^version = "([^"]+)"/m)[1];
  assert.equal(await ev("document.querySelector('.version').textContent.split('/').pop().trim()"), version);
  await ev("document.querySelector('.brand img').decode()");
  for (const asset of ['glyphbend.svg', 'glyphbend.ico']) {
    const res = await fetch(new URL(asset, url));
    assert.equal(res.status, 200);
    assert.deepEqual(Buffer.from(await res.arrayBuffer()), await fs.readFile('assets/' + asset));
  }
  assert.equal(await ev("document.querySelector('link[rel=icon]').getAttribute('href')"), 'glyphbend.ico');
  await shot('editor');
  await ev(
    "$('controlsList').querySelector('input[type=range]').value=83;let sld=$('controlsList').querySelector('input[type=range]');sld.oninput();sld.onchange()",
  );
  await wait(100);
  assert.equal(await ev('params.width'), 83);
  await ev("$('undo').click()");
  assert.equal(await ev('params.width'), 100);
  await ev("$('redo').click()");
  assert.equal(await ev('params.width'), 83);
  await ev('setMode(1)');
  await wait(250);
  await shot('nodes');
  assert(await ev("document.querySelectorAll('.node').length>1"));
  await ev('setMode(2)');
  await wait(130);
  await shot('blend');
  await ev('setMode(0)');
  await ev('setMode(1)');
  await wait(180);
  const node = await ev(
    "(()=>{let r=document.querySelector('.node').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()",
  );
  for (const [type, dx] of [
    ['mousePressed', 0],
    ['mouseMoved', 8],
    ['mouseReleased', 8],
  ])
    await send('Input.dispatchMouseEvent', {
      type,
      x: node[0] + dx,
      y: node[1],
      button: 'left',
      buttons: type === 'mouseReleased' ? 0 : 1,
      clickCount: 1,
    });
  await wait(150);
  assert(await ev('Object.keys(params.edits).length===1'));
  await ev('undo(-1);setMode(0)');
  await wait(130);
  assert(await ev('Object.keys(params.edits).length===0'));
  await ev("$('larger').click()");
  const saved = await ev('JSON.stringify(project())');
  assert.equal(JSON.parse(saved).zoom, 1.2);
  await ev('params.width=120;record(true);restore(JSON.parse(' + JSON.stringify(saved) + '))');
  await ready();
  assert.equal(await ev('params.width'), 83);
  assert.equal(await ev("$('fit').textContent"), '120%');
  assert.equal(await ev("$('dirty').hidden"), true);
  await ev("$('discover').click();$('scanSystem').checked=false;$('scan').click()");
  await wait(650);
  assert(await ev("document.querySelectorAll('.result').length>0"));
  await shot('match');
  await ev("$('modal').close()");
  await ev("$('proof').click()");
  await wait(450);
  assert.equal(await ev("$('proofBox').children.length"), 6);
  await shot('proof');
  await ev("$('modal').close()");
  let system = await ev(
    "(async()=>{let start=performance.now();let r=await api('match',{...query(),text:'Forma',includeSystem:true});return [r.scanned,r.hits.length,Math.round(performance.now()-start)]})()",
  );
  console.log('Local matching scanned / shortlist / ms', system);
  let bundles = await ev(
    "(async()=>{let result=[];for(let format of ['variable','woff','otf','woff2']){let b=await api('export',{...query(),name:'Web Trial',format},true);let f=new FontFace('GBTrial',await b.arrayBuffer());await f.load();result.push([format,f.status])}return result})()",
  );
  console.log('Format acceptance', bundles);
  let frames = await ev(
    '(async()=>{let timings=[];for(let n=0;n<35;n++){let t=performance.now(); params.slant=n%15;await render();await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));timings.push(performance.now()-t)}return timings.sort((a,b)=>a-b)})()',
  );
  console.log('Frame boundary preview ms P50 / P95', frames[17], frames[33]);
  let times = await ev(
    "(async()=>{let times=[];for(let i=0;i<75;i++){let t=performance.now();await api('preview',{...query({...def(),slant:i%20}),text:'FormaABCDEFGHIJKL'});times.push(performance.now()-t)}return times.sort((a,b)=>a-b)})()",
  );
  console.log('Warm preview ms P50 / P95 / P99', times[37], times[71], times[74]);
  let files = await ev('fonts.filter(x=>x.sample!=null).map(x=>x.name)');
  for (let i = 0; i < files.length; i++) {
    let result = await ev(
      '(async()=>{let f=await getFont(fonts[' +
        i +
        "]);let p={...def(),slant:6,width:95};let t=performance.now();let info=await api('preview',{...query(p,f),text:'Forma永'});let time=performance.now()-t;let blob=await api('export',{...query(p,f),name:'Preview QA',format:'ttf'},true);let ff=new FontFace('Test',await blob.arrayBuffer());await ff.load();return [f.count,Math.round(time),Math.round(performance.now()-t),ff.status]})()",
    );
    console.log(files[i], result);
    assert.equal(result[3], 'loaded');
  }
  await ev('record(true);choose(fonts[2])');
  await wait(450);
  await ready();
  await shot('chinese');
  await size(1100, 700);
  await shot('compact');
  await ev("$('export').click()");
  await wait(150);
  await shot('export');
  await ev("$('modal').close()");
  const examples = process.env.GB_EXAMPLES || 'examples';
  for (const name of ['InkMotion', 'Editorial', 'MonoGrid']) {
    const file = name + '.gbend';
    const source = await fs.readFile(path.join(examples, file), 'utf8');
    const expected = JSON.parse(source);
    await ev(`receive(new File([${JSON.stringify(source)}], '${file}'))`);
    await ready();
    const actual = await ev('project()');
    assert.equal(actual.source.id, expected.source.id);
    for (const key of ['name', 'text', 'choice', 'dark', 'zoom']) assert.equal(actual[key], expected[key]);
    for (const [key, value] of Object.entries(expected.params)) assert.deepEqual(actual.params[key], value);
    assert.equal(await ev("$('dirty').hidden && !$('modal').open"), true);
    console.log(file, 'restored');
  }
  // 模拟文件选择器取消和磁盘提交失败，校验真实的草稿接口与确认时机。
  const saves = await ev(`(async()=>{
    const picker=window.showSaveFilePicker, originalDownload=download;
    const result=[];
    try {
      params.width=91; change();
      const key=draftKey;
      window.showSaveFilePicker=async()=>{throw new DOMException('取消','AbortError')};
      await saveProject();
      result.push(!$('dirty').hidden);
      let fail=true;
      window.showSaveFilePicker=async()=>({name:'sample.gbend',createWritable:async()=>({
        write:async()=>{},close:async()=>{if(fail)throw Error('无法写入')},abort:async()=>{}
      })});
      await saveProject();
      result.push(!$('dirty').hidden);
      await new Promise(ok=>setTimeout(ok,600)); await draftQueue;
      const doc=await workspace('read',key);
      result.push(doc.params.width);
      const before=sessionStorage.getItem('draft');
      await restore({...doc,source:{id:'missing',filename:'absent.ttf',index:0}},{draft:true});
      result.push(!!$('relink')&&$('modal').open&&sessionStorage.getItem('draft')===before);
      $('modal').close();
      fail=false;await saveProject();await draftQueue;
      const {items}=await workspace('list');
      result.push($('dirty').hidden&&!items.some(i=>i.key===key)&&items.some(i=>i.key===recentKey));
      window.showSaveFilePicker=undefined;
      download=()=>{};
      params.width=97;change();await saveProject();
      result.push(!$('dirty').hidden);
      $('confirmDownload').click();
      result.push($('dirty').hidden);
    } finally {window.showSaveFilePicker=picker;download=originalDownload}
    return result;
  })()`);
  assert.deepEqual(saves, [true, true, 91, true, true, true, true]);
  await wait(100);
  await ev("$('export').click()");
  for (let i = 0; i < 100 && (await ev("!!$('consent')?.disabled")); i++) await wait(40);
  const retry = await ev(`(async()=>{
    $('consent').click(); $('outputFormat').value='family';
    const task=$('make').onclick(); $('abort').click(); await task;
    const stopped=$('progress').textContent.includes('已取消')&&!$('make').disabled;
    const request=api,weights=[];
    try{
      api=(route,body,binary)=>{
        if(route==='export')weights.push(body.params.axes.wght);
        return request(route,body,binary)
      };
      await $('make').onclick();
    }finally{api=request}
    return [stopped,$('progress').querySelectorAll('button').length,$('err')?.textContent||'',weights];
  })()`);
  assert.deepEqual(retry, [true, 3, '', [300, 400, 700]]);
  await ev("$('modal').close();$('preferences').click();$('night').click()");
  await ev(
    `document.querySelector('#bindings input').dispatchEvent(new KeyboardEvent('keydown',{key:'m',ctrlKey:true}));$('prefsDone').onclick()`,
  );
  assert(await ev("document.documentElement.classList.contains('night')&&prefs.keys.save==='Ctrl+M'"));
  await ev(`(async()=>{
    const files=await Promise.all([0,1].map(async sample=>new File([await api('raw',{sample},true)],sample+'.ttf')));
    await acceptFiles(files);
  })()`);
  for (
    let i = 0;
    i < 100 && !(await ev("document.querySelectorAll('#comparisons svg:has(path)').length===2"));
    i++
  )
    await wait(40);
  assert.equal(await ev("document.querySelectorAll('#comparisons svg:has(path)').length"), 2);
  await shot('comparison');
  await ev("$('modal').close()");
  const warning = await ev(
    `inspectSample('AA!',{A:{bounds:[0,0,100,100],advance:50,contours:[[[0,0],[100,100],[100,0],[0,100]]]}})`,
  );
  for (const term of ['相碰', '自交', '缺字']) assert(warning.includes(term), warning);
  // 从单字模式试排，再验证所有应用场景和画布检查。
  await size(1440, 900);
  await ev('record(true);choose(fonts[1])');
  await ready();
  await ev("$('sample').value='ABCDEFGHIJKLMNOP';sel='A';setMode(1)");
  await ready();
  await ev("$('proof').onclick()");
  assert(
    await ev("Array.from($('proofBox').children).every(row=>row.lastChild.textContent==='ABCDEFGHIJKLMNOP')"),
  );
  for (let i = 1; i <= 4; i++) {
    await ev("document.querySelector('.proofTabs').children[" + i + '].click()');
    assert(
      await ev(
        "!$('proofScene').hidden && $('proofScene').querySelector('strong').textContent==='ABCDEFGHIJKLMNOP'",
      ),
    );
  }
  await ev("document.querySelector('.proofTabs').children[2].click()");
  assert(
    await ev(
      "(()=>{let e=document.querySelector('.sceneSize input');e.value=64;e.oninput();return $('proofScene').querySelector('strong').style.fontSize==='64px'})()",
    ),
  );
  await shot('scenes');
  await ev("$('modal').close();setMode(0);$('sample').value='AVATAR';params.pairs.AV=-400;change()");
  await ready();
  assert.equal(await ev('renderedGaps.AV'), -113);
  const measured = await ev(`(async()=>{
    let result=[];
    for(const pairs of [{},{AV:-27}]){
      const blob=await api('export',{...query({...def(),pairs}),name:'GB Check Pair',format:'ttf'},true);
      const face=await new FontFace('Pair'+result.length,await blob.arrayBuffer()).load();
      document.fonts.add(face);
      const ctx=document.createElement('canvas').getContext('2d');
      ctx.font='1000px '+face.family;ctx.fontKerning='none';
      const plain=ctx.measureText('AV').width;
      ctx.fontKerning='normal';result.push(Math.round(ctx.measureText('AV').width-plain));
      document.fonts.delete(face);
    }return result;
  })()`);
  console.log('Edge AV advance deltas', measured);
  assert.deepEqual(measured, [-113, -27]);
  await ev("$('issues').click()");
  assert(await ev("!!$('paper').querySelector('g[fill=\"#ec4133\"]')"));
  await shot('diagnostics');
  await ev(
    "$('issues').click();params.pairs={};$('sample').value='A'+Array.from({length:511},(_,i)=>String.fromCodePoint(0x4e00+i)).join('');offset=512;refresh()",
  );
  await ready();
  assert(await ev('Object.keys(glyphs).length>512'));
  await ev("$('sample').value='ABCDEFGHIJKLMNOPQR';page=0;offset=0;refresh()");
  await ready();
  await ev('offset=Math.floor(25/pageCapacity)*pageCapacity;refresh()');
  await ready();
  const lastOffset = await ev('offset-pageCapacity');
  await ev('step(-1)');
  await ready();
  assert.equal(await ev('offset'), lastOffset);
  await ev(
    "record(true);$('star').click();$('favoriteGroup').value='标题';$('favoriteTags').value='现代, 字塑';$('keepStar').onclick()",
  );
  await ev("$('libtabs').lastElementChild.click();$('filter').value='现代';library()");
  assert.equal(await ev("$('list').querySelectorAll('.fontitem').length"), 1);
  await ev(
    "$('libtabs').firstElementChild.click();$('sample').value='Forma AVATAR';setMode(2);choose(fonts[3],0,true)",
  );
  await ready();
  const prior = await ev('JSON.stringify(params)');
  await ev('match()');
  assert(await ev("$('modal').open&&$('modalBody').textContent.includes('几何误差')"));
  assert.equal(await ev("document.querySelectorAll('#fitPreview svg:has(path)').length"), 3);
  await shot('fit');
  await ev("$('peek').click();$('modal').close()");
  await wait(130);
  await ready();
  assert.equal(await ev('JSON.stringify(params)'), prior);
  await ev('match()');
  await ev("$('use').click()");
  await ready();
  assert.notEqual(await ev('JSON.stringify(params)'), prior);
  await ev('undo(-1)');
  await ready();
  assert.equal(await ev('JSON.stringify(params)'), prior);
  await ev('params.width=92;record(true);recentProjects()');
  await ev("$('checkpoint').onclick()");
  assert(await ev("$('modalTitle').textContent==='历史版本'"));
  await ev("params.width=114;record(true);$('recentList').firstChild.firstChild.onclick()");
  await ready();
  assert(await ev("params.width===92&&!$('dirty').hidden"));
  await ev('record(true)');
  console.log('GPOS / scenes / full text / pagination / favorite tags / fitting / snapshots passed');
  // 用真实刷新覆盖启动时默认字体覆盖草稿、取消定位后自动保存失效的问题。
  await ev(
    "sessionStorage.setItem('draft', JSON.stringify({key:newKey('draft'),doc:{...project(),source:{filename:'missing.ttf',id:'missing',index:0}}}))",
  );
  await send('Page.reload', { ignoreCache: true });
  await wait(600);
  await ready();
  assert(
    await ev(
      "favorites[0].group==='标题'&&!!$('relink')&&prefs.keys.save==='Ctrl+M'&&document.documentElement.classList.contains('night')",
    ),
  );
  await ev("$('modal').close();params.width=88;change()");
  await wait(600);
  const recovery = await ev(
    `(async()=>{
    await draftQueue;
    const {items}=await workspace('list');
    const drafts=items.filter(item=>item.key.startsWith('draft'));
    const docs=await Promise.all(drafts.map(item=>workspace('read',item.key)));
    return [docs.some(d=>d.source.id==='missing'),docs.some(d=>d.params.width===88)];
  })()`.trim(),
  );
  assert.deepEqual(recovery, [true, true]);
  await ev('window.onbeforeunload=null');
  await send('Page.reload', { ignoreCache: true });
  await wait(700);
  await ready();
  assert(await ev("params.width===88&&!$('dirty').hidden"));
  const removed = await ev(`(async()=>{
    const oldConfirm=window.confirm;
    try {
      window.confirm=()=>true;
      await recentProjects();
      const row=[...document.querySelectorAll('.projectRow')].find(el=>el.innerText.includes(font.name));
      await row.lastChild.onclick();
      $('modal').close();
      return !sessionStorage.getItem('draft') && !(await workspace('list')).items.some(i=>i.key===draftKey);
    } finally {window.confirm=oldConfirm}
  })()`);
  assert(removed);
  await ev('record(true)');
  await send('Page.reload', { ignoreCache: true });
  await wait(600);
  await ready();
  assert(await ev("!$('modal').open&&$('recent').classList.contains('hasDraft')"));
  const reconnect = await ev(`(async()=>{
    const request=api;
    let count=0;
    try {
      api=async(route,...args)=>{
        if(route==='fonts'&&count++===0)throw Error('模拟暂时断开');
        return request(route,...args);
      };
      await connect();
      return [count,$('retry').hidden];
    } finally {api=request}
  })()`);
  assert.deepEqual(reconnect, [2, true]);
  console.log(
    'Save recovery / export retry / shortcuts / comparison / preflight / reload / reconnect passed',
  );
  assert.deepEqual(errors, []);
  console.log('UI checks passed');
} finally {
  chrome?.kill();
  app.kill();
}
