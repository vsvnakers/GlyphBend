'use strict';
const $ = (id) => document.getElementById(id),
  all = (s, p = document) => [...p.querySelectorAll(s)],
  click = (id, fn) => ($(id).onclick = fn),
  html = (id, s) => ($(id).innerHTML = s),
  clone = structuredClone.bind(window);
const icons = {
  help: 'M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12M9 9A3 3 0 1 1 13 12Q12 12 12 14M12 17V17.1',
  file: 'M5 3H14L19 8V21H5ZM14 3V9H19',
  undo: 'M9 5L3 11L9 17M3 11H14Q21 11 20 19',
  redo: 'M15 5L21 11L15 17M21 11H10Q3 11 4 19',
  folder: 'M3 19V5H10L13 8H21V11M3 19H20L22 11H6Z',
  save: 'M4 3H17L21 7V21H4ZM8 3V10H16V3M8 21V14H16V21',
  export: 'M5 15V20H19V15M12 15V3M6 9L12 3L18 9',
  import: 'M5 15V20H19V15M12 3V15M6 9L12 15L18 9',
  plus: 'M5 12H19M12 5V19',
  minus: 'M5 12H19',
  search: 'M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10M15 15L21 21',
  type: 'M4 7V4H20V7M12 4V20M8 20H16',
  pen: 'M4 20L7 8L15 4L20 9L16 17Z M4 20L11 13M14 11A2 2 0 1 1 10 11A2 2 0 1 1 14 11 M14 4L16 2L22 8L20 10',
  blend: 'M15 10A6 6 0 1 1 3 10A6 6 0 1 1 15 10M21 14A6 6 0 1 1 9 14A6 6 0 1 1 21 14',
  compare: 'M12 2V22M9 5H3V19H9M15 5H21V19H15',
  grid: 'M8 3V21M16 3V21M3 8H21M3 16H21',
  moon: 'M20 15A9 9 0 0 1 9 4A9 9 0 1 0 20 15',
  left: 'M15 6L9 12L15 18',
  right: 'M9 6L15 12L9 18',
  reset: 'M3 4V10H9M3 10A9 9 0 1 1 5 18',
  info: 'M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12M12 8V8.4M12 11V16',
  shuffle: 'M3 6H7L17 18H21M3 18H7L11 13M14 9L17 6H21M18 3L21 6L18 9M18 15L21 18L18 21',
  spark: 'M10 4L12.6 11L19 13L12.6 15.5L10 22L7.5 15.5L1 13L7.5 11ZM19 2V8M16 5H22',
  x: 'M6 6L18 18M6 18L18 6',
};
all('[data-i]').forEach((e) =>
  e.insertAdjacentHTML(
    'afterbegin',
    '<svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="' +
      icons[e.dataset.i] +
      '"/></svg>',
  ),
);
const esc = (s) => String(s).replace(/[<>&"']/g, (x) => '&#' + x.charCodeAt(0) + ';');
const txt = (id, s) => ($(id).textContent = s);
let timer;
function note(s) {
  clearTimeout(timer);
  txt('notice', s);
  $('notice').hidden = false;
  timer = setTimeout(() => ($('notice').hidden = true), 4200);
}
function error(e) {
  let s = e.message || String(e);
  if ($('modal').open) {
    let msg = $('err') || document.createElement('p');
    msg.id = 'err';
    msg.className = 'warn';
    msg.textContent = s;
    $('modalBody').append(msg);
  } else note(s);
  txt('state', '操作未完成');
}
function modal(title, body) {
  txt('modalTitle', title);
  html('modalBody', body);
  $('modal').showModal();
}
click('close', () => $('modal').close());
window.onbeforeunload = (e) => {
  if (font && !$('dirty').hidden) {
    e.preventDefault();
    e.returnValue = true;
  }
};
window.onunhandledrejection = (e) => {
  e.preventDefault();
  error(e.reason);
};
async function api(route, body = {}, binary = false) {
  const r = await fetch(route, {
    method: 'POST',
    body: body instanceof Blob ? body : JSON.stringify(body),
  });
  if (!r.ok) throw Error((await r.text()) || '本地会话已结束，请重新启动');
  return binary ? r.blob() : r.json();
}
setInterval(() => api('ping').catch(() => txt('state', '本地会话已断开，请重新启动')), 25000);
function download(data, name) {
  let a = document.createElement('a');
  a.href = URL.createObjectURL(data instanceof Blob ? data : new Blob([data]));
  a.download = name.replace(/[<>:"/\\|?*]/g, '-');
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
function def() {
  return {
    width: 100,
    height: 100,
    weight: 0,
    slant: 0,
    tracking: 0,
    lift: 0,
    round: 0,
    waist: 0,
    contrast: 0,
    flare: 0,
    mix: 0,
    axes: {},
    edits: {},
    local: {},
    scripts: {},
    pairs: {},
  };
}
let font,
  ref,
  fonts = [],
  imported = [],
  kind = 0,
  params = def(),
  page = 0,
  mode = 0,
  zoom = 1,
  glyphs = {},
  base = {},
  sel = 'F',
  chosen = null,
  history = [],
  pos = -1,
  original = '',
  revision = 0,
  loading = false,
  paintTimer,
  overlay = false,
  compare = false,
  grid = true,
  action = 0,
  loadId = 0;
const samples = [
    'Forma',
    'GlyphBend',
    'Ag Rg',
    'Bend 0123',
    '字塑 设计',
    'Hamburgefonts',
    'AVATAR',
    '永和九年',
    'Aa Bb 123',
  ],
  scenes = [
    'Forma',
    'MODERN\nForm 01',
    'A line of type begins with a single letter. Design is the rhythm between ink and space.',
    '字塑 GlyphBend 0123',
    'fn main() {\n  let width = 95;\n}',
    '09:41\nGood morning\nToday · 24°',
    'Journal    Work    About\nMake it yours.',
    'GB',
  ],
  sets = [
    'ABCDEFGHIJKLMNOPQRSTUVWXYZ',
    'abcdefghijklmnopqrstuvwxyz',
    '0123456789&@#?!%',
    '永字塑美风格大小天地山水',
    'AaBbCcDdEeFfGgHh',
    'あアいイうウにほんご',
    '가나다라마바사아자차',
  ];
const featured = [
  ['georgia.ttf', 'Georgia', '衬线', 'Georgia'],
  ['arial.ttf', 'Arial', '无衬线', 'Arial'],
  ['times.ttf', 'Times New Roman', '经典衬线', 'Times New Roman'],
  ['msyh.ttc', '微软雅黑', '简体中文', 'Microsoft YaHei'],
  ['simhei.ttf', '黑体', '简体中文', 'SimHei'],
  ['simkai.ttf', '楷体', '简体中文', 'KaiTi'],
  ['simsun.ttc', '宋体', '简体中文', 'SimSun'],
  ['bahnschrift.ttf', 'Bahnschrift', '可变字体', 'Bahnschrift'],
  ['consola.ttf', 'Consolas', '等宽', 'Consolas'],
  ['MiSans-Regular.otf', 'MiSans', '简体中文', 'MiSans'],
  ['GOTHIC.TTF', 'Century Gothic', '几何', 'Century Gothic'],
];
const knownFile = (f) => featured.find((x) => x[0].toLowerCase() === f.toLowerCase());
const desc = (f) =>
  f && { id: f.id, index: f.index, file: f.file, sample: f.sample, name: f.name, filename: f.filename };
const query = (s = params, f = font) => ({
  id: f.id,
  index: f.index,
  params: s,
  refId: ref?.id,
  refIndex: ref?.index,
});
const project = () => ({
  version: 1,
  name: $('title').value || 'GlyphBend Custom',
  source: desc(font),
  reference: desc(ref),
  text: $('sample').value,
  params,
  choice: sel,
  scene: $('scene').selectedIndex,
  zoom,
  dark: $('canvas').classList.contains('dark'),
});
function updateHistory() {
  $('undo').disabled = pos < 1;
  $('redo').disabled = pos >= history.length - 1;
  let serialized = JSON.stringify(project());
  $('dirty').hidden = serialized === original;
  try {
    if (!$('dirty').hidden) sessionStorage.setItem('draft', serialized);
    else sessionStorage.removeItem('draft');
  } catch {}
  txt('history', pos > 0 ? '操作记录  ' + pos + ' / ' + (history.length - 1) : '');
}
function record(reset = false) {
  if (!font) return;
  let state = JSON.stringify({
    params,
    ref,
    sel,
    text: $('sample').value,
    scene: $('scene').selectedIndex,
  });
  if (reset) {
    history = [];
    pos = -1;
    original = JSON.stringify(project());
  }
  if (state !== history[pos]) {
    history.splice(pos + 1);
    history.push(state);
    if (history.length > 80) history.shift();
    pos = history.length - 1;
  }
  updateHistory();
}
function undo(dir) {
  if (!history[pos + dir]) return;
  let a = JSON.parse(history[(pos += dir)]);
  params = a.params;
  ref = a.ref;
  sel = a.sel;
  $('sample').value = a.text;
  $('scene').selectedIndex = a.scene;
  chosen = null;
  controls();
  updateHistory();
  refresh();
}
click('undo', () => undo(-1));
click('redo', () => undo(1));
function change() {
  record();
  refresh();
}
function switchOn(id, n) {
  all('button', $(id)).forEach((e, i) => e.classList.toggle('on', n === i));
}
function library() {
  switchOn('libtabs', kind);
  let filter = $('filter').value.toLowerCase().trim();
  let entries =
    kind === 2
      ? imported
      : kind === 1
        ? fonts.filter((f) => f.file != null)
        : kind === 0 && !filter
          ? fonts.filter((f) => f.rank >= 0).sort((a, b) => a.rank - b.rank)
          : fonts.concat(imported);
  entries = entries.filter((f) => (f.name + f.filename + f.type).toLowerCase().includes(filter));
  let list = $('list');
  list.replaceChildren();
  for (const entry of entries) {
    let row = document.createElement('button');
    row.className = 'fontitem' + (font && entry.filename === font.filename ? ' selected' : '');
    row.title = entry.filename;
    row.innerHTML =
      '<span class="aa">' +
      (/[\u4e00-\u9fff]/.test(entry.name) ? '永' : 'Aa') +
      '</span><div><div class="fontname">' +
      esc(entry.name) +
      '</div><small>' +
      esc(entry.type) +
      '</small></div>';
    row.firstChild.style.fontFamily = entry.family || 'Segoe UI';
    row.onclick = () => choose(entry);
    list.append(row);
  }
  if (!entries.length) list.innerHTML = '<p style="margin:18px">暂无匹配字体，可从本地导入。</p>';
}
all('button', $('libtabs')).forEach(
  (b, i) =>
    (b.onclick = () => {
      kind = i;
      $('filter').value = '';
      library();
    }),
);
$('filter').oninput = library;
async function getFont(entry, index = 0) {
  let f =
    entry.sample != null
      ? await api('sample', { sample: entry.sample })
      : entry.blob
        ? await api('import', entry.blob)
        : await api('system', { file: entry.file, index });
  if (f.index !== index) f = await api('face', { id: f.id, index });
  return { ...f, sample: entry.sample, file: entry.file, filename: entry.filename };
}
async function choose(entry, index = 0, asRef = false) {
  if (!asRef && font && font.filename === entry.filename && font.index === index && !entry.blob) return;
  let serial = ++loadId;
  txt('state', '读取字体…');
  try {
    let f = await getFont(entry, index);
    if (serial !== loadId) return;
    if (asRef) {
      ref = f;
      params.mix = 0;
      controls();
      change();
      return;
    }
    if (font && !$('dirty').hidden && !confirm('切换字体会新建工程。当前更改尚未保存，继续吗？')) {
      txt('state', '就绪');
      $('face').value = font.index;
      return;
    }
    let keepText =
      font && !scenes.includes($('sample').value) && $('sample').value !== '字塑之美'
        ? $('sample').value
        : null;
    let chinese =
      /[\u4e00-\u9fff]|msyh|simsun|simhei|simkai|notosanssc|zcool|mashan|longcang|misans/i.test(
        entry.name + entry.filename,
      );
    activate(f, null, {
      params: def(),
      text: keepText || (chinese ? '字塑之美' : 'Forma'),
      name: chinese ? '字塑 01' : 'Forma 01',
      choice: keepText ? [...keepText][0] : chinese ? '字' : 'F',
    });
  } catch (e) {
    error(e);
  }
}
function activate(f, r, doc) {
  offset = 0;
  baseKey = '';
  base = {};
  glyphs = {};
  font = f;
  ref = r;
  params = { ...def(), ...doc.params };
  sel = doc.choice || 'F';
  chosen = null;
  page = 0;
  $('sample').value = doc.text ?? 'Forma';
  $('scene').selectedIndex = doc.scene || 0;
  $('title').value = doc.name;
  $('canvas').classList.toggle('dark', !!doc.dark);
  $('theme').classList.toggle('active', !!doc.dark);
  txt('family', font.name);
  $('family').title = font.name;
  txt('format', font.filename.split('.').pop().toUpperCase());
  txt(
    'meta',
    font.count.toLocaleString() +
      ' 个字形   ·   ' +
      font.upm +
      ' UPM' +
      (font.axes.length ? '   ·   ' + font.axes.length + ' 轴' : ''),
  );
  $('face').hidden = font.faces.length < 2;
  html('face', font.faces.map((n, i) => '<option value="' + i + '">' + esc(n) + '</option>').join(''));
  $('face').value = font.index;
  library();
  setMode(0, doc.zoom ?? 1);
  record(true);
}
$('face').onchange = () =>
  choose(
    [...imported, ...fonts].find((x) => x.filename === font.filename),
    +$('face').value,
  );
function picker(type) {
  action = type;
  $('files').value = '';
  $('files').click();
}
for (let id of ['add', 'open', 'import']) click(id, () => picker(0));
async function receive(file, type = 0) {
  if (!file) return;
  if (/\.(json|gbend)$/i.test(file.name)) {
    if (file.size > 4 * 1024 * 1024) throw Error('工程文件过大');
    let doc = JSON.parse(await file.text());
    if (doc.preset) {
      applyPreset(doc.preset);
      return;
    }
    if (
      doc.version !== 1 ||
      !doc.source ||
      !doc.params ||
      typeof doc.text !== 'string' ||
      doc.text.length > 512 ||
      typeof doc.name !== 'string' ||
      (doc.zoom != null && (!Number.isFinite(doc.zoom) || doc.zoom < 0.1 || doc.zoom > 10)) ||
      (doc.choice != null && (typeof doc.choice !== 'string' || [...doc.choice].length !== 1))
    )
      throw Error('不支持的工程版本或数据');
    if (!$('dirty').hidden && !confirm('打开工程将替换未保存的修改，继续吗？')) return;
    await restore(doc);
    return;
  }
  if (file.size > 96 * 1024 * 1024) throw Error('文件超过 96 MB');
  let e = { blob: file, name: file.name.replace(/\.[^.]+$/, ''), filename: file.name, type: '本地导入' };
  imported = imported.filter((v) => v.filename !== file.name);
  imported.unshift(e);
  if (type !== 1) {
    kind = 2;
    $('filter').value = '';
  }
  library();
  await choose(e, 0, type === 1);
}
async function restore(doc) {
  async function resolve(s) {
    if (!s) return null;
    let entries = [...imported, ...fonts].filter((e) => e.filename === s.filename || e.blob);
    for (let e of entries) {
      let f;
      try {
        f = await getFont(e, s.index);
      } catch {
        continue;
      }
      if (f.id === s.id) return f;
    }
    throw Object.assign(Error('缺少原始字体或文件已变化'), { source: s });
  }
  try {
    let f = await resolve(doc.source),
      r = await resolve(doc.reference);
    await api('preview', {
      id: f.id,
      index: f.index,
      params: doc.params,
      text: doc.text.slice(0, 24),
      refId: r?.id,
      refIndex: r?.index,
    });
    $('modal').close();
    activate(f, r, doc);
    note('工程已恢复，来源校验通过');
  } catch (e) {
    if (!e.source) throw e;
    modal(
      '重新定位字体',
      '<p>' +
        esc(e.source.filename) +
        ' · 工程只保存引用与参数。请选择原始文件，匹配后继续。</p><input type="file" id="relink" class="input">',
    );
    $('relink').onchange = async () => {
      let file = $('relink').files[0];
      if (!file) return;
      let f = await api('import', file);
      if (f.id !== e.source.id) throw Error('指纹不一致，未替换当前工程');
      imported.unshift({ blob: file, name: f.name, filename: e.source.filename, type: '已定位' });
      await restore(doc);
    };
  }
}
$('files').onchange = () => receive($('files').files[0], action);
document.ondragover = (e) => e.preventDefault();
document.ondrop = (e) => {
  e.preventDefault();
  receive(e.dataTransfer.files[0]);
};
click('save', () => {
  if (!font) return;
  record();
  let doc = project();
  download(JSON.stringify(doc, null, 2), doc.name + '.gbend');
  original = JSON.stringify(doc);
  updateHistory();
  note('已请求保存工程 · 请保留来源字体');
});
$('title').oninput = updateHistory;
$('sample').oninput = () => {
  zoom = 1;
  refresh();
  updateHistory();
};
$('sample').onchange = () => record();
$('scene').onchange = () => {
  $('sample').value = scenes[$('scene').selectedIndex];
  zoom = 1;
  change();
};
click('random', () => {
  $('sample').value = samples[(samples.indexOf($('sample').value) + 1) % samples.length];
  zoom = 1;
  change();
});
click('details', () => {
  if (!font) return;
  modal(
    '字体信息',
    '<h3>' +
      esc(font.name) +
      '</h3><p>' +
      esc(font.filename) +
      ' · 第 ' +
      (font.index + 1) +
      ' 面</p><p>' +
      font.count +
      ' 个字形　' +
      font.upm +
      ' UPM<br>上行 ' +
      font.asc +
      '　下行 ' +
      font.desc +
      '<br>可见表　' +
      esc(font.tables.join(' · ')) +
      '</p><p>文件指纹 SHA-256<br>' +
      font.id +
      '</p><p>导入时只读访问源字体，工程不携带字体文件。请先核对修改、嵌入与分发授权。</p>',
  );
  if (font.sample != null)
    api('license', { sample: font.sample }).then((text) =>
      $('modalBody').insertAdjacentHTML(
        'beforeend',
        '<details><summary>查看 OFL 许可证</summary><pre style="white-space:pre-wrap">' +
          esc(text) +
          '</pre></details>',
      ),
    );
});
// 合并快速变更，只绘制当前版本。原稿与字形栏按需复用。
let letters = [],
  baseKey = '',
  offset = 0,
  queued = false,
  busyPreview = false,
  drag = null,
  view = null,
  pan = [0, 0],
  snapshot = '';
function path(g) {
  if (!g) return '';
  if (g.d !== undefined) return g.d;
  let d = '';
  for (let c of g.contours) {
    for (let [i, p] of c.entries()) {
      d += (!i ? 'M' : p[2] ? 'Q' : c[i - 1][2] ? ' ' : 'L') + p[0] + ' ' + p[1];
    }
    if (c.at(-1)[2]) d += ' ' + c[0][0] + ' ' + c[0][1];
    d += 'Z';
  }
  return (g.d = d);
}
function sampleChars() {
  return [...new Set([...(mode === 1 ? '' : $('sample').value), sel, ...letters])]
    .filter((c) => !['\n', '\r'].includes(c))
    .join('');
}
function refresh() {
  if (!font) return;
  revision++;
  if (paintTimer) return;
  paintTimer = requestAnimationFrame(() => {
    paintTimer = null;
    render();
  });
}
async function render() {
  if (busyPreview) {
    queued = true;
    return;
  }
  busyPreview = true;
  let ver = revision;
  try {
    let n = Math.max(4, Math.floor(($('strip').clientWidth + 7) / 67)),
      chars = [...sets[page]];
    if (page === 0) chars = [...new Set([...$('sample').value.replace(/\s/g, ''), ...chars])];
    letters = chars.slice(offset, offset + n);
    let text = sampleChars();
    let key = font.id + ':' + font.index + ':' + text;
    let [next, raw] = await Promise.all([
      api('preview', { ...query(), text }),
      baseKey === key ? base : api('preview', { ...query(def()), text }),
    ]);
    if (ver !== revision && key !== font.id + ':' + font.index + ':' + sampleChars()) return;
    glyphs = next;
    base = raw;
    baseKey = key;
    draw();
    strip();
    txt('state', '本地就绪');
    let miss = [
      ...new Set([...(mode === 1 ? sel : $('sample').value)].filter((c) => !/\s/.test(c) && !glyphs[c])),
    ];
    txt(
      'warning',
      miss.length
        ? '缺字 ' + miss.length + ' 个 · ' + miss.slice(0, 12).join(' ')
        : params.mix
          ? '当前有 ' + Object.values(next).filter((g) => g?.mixed).length + ' 个兼容字形参与融合'
          : '',
    );
  } catch (e) {
    if (ver === revision) error(e);
  } finally {
    busyPreview = false;
    if (queued) {
      queued = false;
      render();
    }
  }
}
function strip() {
  let list = $('strip');
  list.replaceChildren();
  for (let c of letters) {
    let b = document.createElement('button'),
      g = glyphs[c];
    b.title = c + ' · ' + code(c) + (g ? ' · 双击编辑' : ' · 缺字');
    b.className = c === sel ? 'sel' : '';
    let u = font.upm;
    b.innerHTML = g
      ? '<svg viewBox="' +
        (g.advance - u * 1.24) / 2 +
        ' ' +
        -u * 0.94 +
        ' ' +
        u * 1.24 +
        ' ' +
        u * 1.24 +
        '"><path d="' +
        path(g) +
        '" transform="scale(1 -1)" fill="currentColor"/></svg>'
      : '□';
    b.onclick = () => {
      sel = c;
      chosen = null;
      draw();
      all('button', list).forEach((el) => el.classList.toggle('sel', el === b));
      if (mode === 1) controls();
    };
    b.ondblclick = () => setMode(1);
    list.append(b);
  }
}
function code(c) {
  return 'U+' + c.codePointAt(0).toString(16).padStart(4, '0').toUpperCase();
}
function step(dir) {
  let n = letters.length || 8;
  let len =
    page === 0
      ? new Set([...$('sample').value.replace(/\s/g, ''), ...sets[0]]).size
      : [...sets[page]].length;
  offset += dir * n;
  if (offset >= len) {
    page = (page + 1) % sets.length;
    offset = 0;
  } else if (offset < 0) {
    page = (page + sets.length - 1) % sets.length;
    offset = Math.floor(([...sets[page]].length - 1) / n) * n;
  }
  refresh();
}
click('next', () => step(1));
click('prev', () => step(-1));
function pairGap(a, b, s) {
  return ((s.pairs[a + b] || 0) * font.upm) / 1000;
}
function layout(map, source) {
  let rows = [],
    u = font.upm,
    scene = $('scene').selectedIndex;
  for (let line of (mode === 1 ? sel : $('sample').value).split('\n')) {
    let row = [],
      x = 0,
      last = '',
      left = 0,
      right = 0;
    for (let c of line) {
      let g = map[c],
        a = g?.advance ?? u * 0.72;
      if (x + a > u * ([2, 3, 4].includes(scene) ? 15 : 26)) {
        rows.push({ row, width: Math.max(x, right) - left, left });
        row = [];
        x = 0;
        left = 0;
        right = 0;
        last = '';
      }
      if (last && !source) x += pairGap(last, c, params);
      if (g) {
        left = Math.min(left, x + g.bounds[0]);
        right = Math.max(right, x + g.bounds[2]);
      }
      row.push({ g, x, c });
      x += a;
      last = c;
    }
    rows.push({ row, width: Math.max(x, right) - left, left });
  }
  return rows;
}
function draw() {
  if (!font) return;
  let w = $('stage').clientWidth,
    h = $('stage').clientHeight;
  if (!w || !h) return;
  let u = font.upm,
    g = glyphs[sel];
  let rows = layout(glyphs, false),
    before = layout(base, true),
    split = compare && !overlay && mode !== 1;
  let scale =
    zoom *
    Math.min(
      (w - (mode === 1 ? 120 : 100)) / Math.max(...rows.concat(before).map((x) => x.width), u * 0.8),
      h / (u * Math.max(rows.length, compare ? before.length : 1) * 1.32 * (split ? 2 : 1)),
    );
  scale = Math.max(scale, 0.001);
  let size = scale * u,
    content = '',
    guides = '',
    handles = '',
    outlines = '',
    bounds = [];
  txt('sizeLabel', Math.round(size) + ' px');
  txt('fit', zoom === 1 ? '适应' : Math.round(zoom * 100) + '%');
  txt('unicode', sel + '  ' + code(sel) + (g ? ' · GID ' + g.gid : ' · 缺字'));
  txt(
    'caption',
    mode === 1
      ? g
        ? '字宽 ' +
          g.advance +
          '  ·  ' +
          g.contours.length +
          ' 个轮廓' +
          (chosen != null ? '  ·  节点 ' + chosen : '')
        : '当前字体不含该字形'
      : font.name +
          '   /   ' +
          (compare
            ? overlay
              ? '原稿叠加'
              : '上方原稿 · 下方草稿'
            : '字宽 ' + params.width + '%   ·   倾斜 ' + params.slant + '°'),
  );
  function line(y, color, dash = '') {
    return (
      '<path d="M0 ' +
      y +
      'H' +
      w +
      '" stroke="' +
      color +
      '" stroke-width="1" stroke-dasharray="' +
      dash +
      '"/>'
    );
  }
  function paint(lines, raw) {
    let center = h * (split ? (raw ? 0.25 : 0.75) : 0.5) + pan[1];
    let y = center + size * (0.3 - (lines.length - 1) * 0.615);
    if (mode === 1 && g) y = center + (scale * (g.bounds[1] + g.bounds[3])) / 2;
    for (let [index, row] of lines.entries()) {
      let x0 = (w - row.width * scale) / 2 - row.left * scale + pan[0];
      if (mode === 1 && g) x0 = w / 2 - (scale * (g.bounds[0] + g.bounds[2])) / 2 + pan[0];
      if (mode === 1 && drag?.item) {
        x0 = drag.xx;
        y = drag.yy;
      }
      if (grid && (!raw || split) && rows.length <= 4) {
        for (let [k, label] of [
          [0.72, 'H'],
          [0.5, 'x'],
          [0, '0'],
          [-0.2, 'p'],
        ]) {
          let yy = y - size * k;
          guides += line(yy, k === 0 ? '#ed694a88' : 'var(--rule)', k === 0 ? '' : '5 5');
          if (size > 110)
            guides +=
              '<text x="9" y="' +
              (yy - 5) +
              '" fill="' +
              (k === 0 ? 'var(--accent)' : 'var(--hint)') +
              '" font-size="10" font-family="Consolas">' +
              label +
              '</text>';
        }
      }
      for (let { g: gl, x, c } of row.row) {
        let xx = x0 + x * scale;
        if (!gl) {
          if (!raw)
            content +=
              '<rect x="' +
              xx +
              '" y="' +
              (y - size * 0.65) +
              '" width="' +
              size * 0.6 +
              '" height="' +
              size * 0.65 +
              '" stroke="var(--accent)" stroke-dasharray="4 3" fill="none"/>';
          continue;
        }
        let d = path(gl),
          transform = 'translate(' + xx + ' ' + y + ') scale(' + scale + ' ' + -scale + ')';
        let element = '<path transform="' + transform + '" d="' + d + '"/>';
        if (!raw) {
          outlines += element;
          bounds.push([
            xx + gl.bounds[0] * scale,
            y - gl.bounds[3] * scale,
            xx + gl.bounds[2] * scale,
            y - gl.bounds[1] * scale,
          ]);
        }
        content +=
          '<g fill="' +
          (raw ? (split ? 'var(--hint)' : '#f4603990') : mode === 1 ? '#adaba944' : 'var(--fg)') +
          '" ' +
          (mode === 1 && !raw ? 'stroke="var(--fg)" stroke-width="' + 1.3 / scale + '"' : '') +
          '>' +
          element +
          '</g>';
        if (mode === 1 && !raw) {
          view = { xx, y, scale };
          let j = 0;
          for (let contour of gl.contours) {
            let xy = contour.map((p) => [xx + scale * p[0], y - scale * p[1]]);
            if (grid)
              handles +=
                '<polygon points="' +
                xy.join(' ') +
                '" fill="none" stroke="var(--hint)" stroke-width=".7" stroke-dasharray="3 3"/>';
            for (let [i, [px, py]] of xy.entries()) {
              let props =
                ' class="node" data-index="' +
                j +
                '" fill="' +
                (j === chosen ? '#f6522c' : 'var(--paper)') +
                '" stroke="' +
                (contour[i][2] ? 'var(--accent)' : 'var(--fg)') +
                '" stroke-width="1.4"';
              handles += contour[i][2]
                ? '<circle cx="' + px + '" cy="' + py + '" r="3.6"' + props + '/>'
                : '<rect x="' +
                  (px - 3.7) +
                  '" y="' +
                  (py - 3.7) +
                  '" width="7.4" height="7.4"' +
                  props +
                  '/>';
              j++;
            }
          }
        }
      }
      y += size * 1.23;
    }
  }
  if (compare && mode !== 1) paint(before, true);
  paint(rows, false);
  let paper = $('paper');
  paper.setAttribute('viewBox', '0 0 ' + w + ' ' + h);
  paper.innerHTML = guides + content + handles;
  if (bounds.length) {
    let [x, y, r, b] = [0, 1, 2, 3].map((i) => Math[i < 2 ? 'min' : 'max'](...bounds.map((a) => a[i])));
    snapshot =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="' +
      [x - 4, y - 4, r - x + 8, b - y + 8].join(' ') +
      '">' +
      outlines +
      '</svg>';
  } else snapshot = '';
}
click('svg', () => {
  if (!snapshot || busyPreview || !confirm('确认有权导出当前字形的轮廓？缺失字符会跳过。')) return;
  download(snapshot, project().name + '.svg');
});
function setMode(i, initialZoom = 1) {
  $('controls').scrollTop = 0;
  if (!font) return;
  if (i === 1 && !glyphs[sel]) sel = [...$('sample').value].find((c) => glyphs[c]) || sel;
  mode = i;
  chosen = null;
  zoom = initialZoom;
  pan = [0, 0];
  switchOn('modes', i);
  $('compare').disabled = mode === 1;
  $('compareMode').hidden = !compare || mode === 1;
  if (mode === 1 && params.round) {
    note('为保持节点编号，编辑时请先将圆角调为 0');
  }
  controls();
  refresh();
}
all('button', $('modes')).forEach((b, i) => (b.onclick = () => setMode(i)));
click('compare', () => {
  compare = !compare;
  $('compare').classList.toggle('active', compare);
  $('compareMode').hidden = !compare;
  draw();
});
click('compareMode', () => {
  overlay = !overlay;
  txt('compareMode', overlay ? '切换为上下' : '切换为叠加');
  draw();
});
click('grid', () => {
  grid = !grid;
  $('grid').classList.toggle('active', grid);
  $('canvas').classList.toggle('gridded', grid);
  draw();
});
click('theme', () => {
  $('theme').classList.toggle('active', $('canvas').classList.toggle('dark'));
  updateHistory();
});
function resize(k) {
  zoom = k ? Math.max(0.2, Math.min(9, zoom * k)) : 1;
  if (!k) pan = [0, 0];
  draw();
  updateHistory();
}
click('fit', () => resize(0));
click('smaller', () => resize(0.83));
click('larger', () => resize(1.2));
$('stage').onwheel = (e) => {
  e.preventDefault();
  resize(e.deltaY > 0 ? 0.91 : 1.1);
};
new ResizeObserver(() => {
  if (font) {
    draw();
    refresh();
  }
}).observe($('stage'));
function editNode(i, mx, my, orig) {
  let g = glyphs[sel];
  if (!g) return;
  let local = params.local[g.gid] || params.scripts[script(sel)] || [100, 100];
  let x = (mx - my * Math.tan((params.slant * Math.PI) / 180)) / ((params.width * local[0]) / 10000);
  let y = my / ((params.height * local[1]) / 10000);
  (params.edits[g.gid] ??= {})[i] = [orig[0] + x, orig[1] + y];
  refresh();
}
$('paper').onpointerdown = (e) => {
  if (e.button !== 0) return;
  let idx = e.target.dataset.index;
  if (idx != null && params.round) return note('圆角会生成临时节点，请先将圆角调为 0');
  let item = idx != null && mode === 1;
  chosen = item ? +idx : null;
  drag = {
    x: e.clientX,
    y: e.clientY,
    item,
    scale: view?.scale,
    xx: view?.xx,
    yy: view?.y,
    start: item ? params.edits[glyphs[sel].gid]?.[idx] || [0, 0] : [...pan],
  };
  $('paper').setPointerCapture(e.pointerId);
  draw();
};
$('paper').onpointermove = (e) => {
  if (!drag) return;
  let x = e.clientX - drag.x,
    y = e.clientY - drag.y;
  if (drag.item) editNode(chosen, x / drag.scale, -y / drag.scale, drag.start);
  else {
    pan = [drag.start[0] + x, drag.start[1] + y];
    draw();
  }
};
$('paper').onpointerup = $('paper').onpointercancel = () => {
  if (drag?.item) record();
  drag = null;
};
const common = [
  ['width', '字宽', 50, 160, '%'],
  ['weight', '笔画粗细', -35, 70, '‰'],
  ['slant', '倾斜', -24, 24, '°'],
  ['tracking', '字间距', -100, 240, '‰'],
  ['height', '字高', 60, 150, '%'],
  ['round', '圆角', 0, 95, '‰'],
];
const additional = [
  ['contrast', '横竖对比', -100, 100, ''],
  ['lift', '重心偏移', -250, 250, '‰'],
  ['waist', '中宫', -70, 70, ''],
  ['flare', '外扩', -70, 70, ''],
];
function tuner(box, desc, obj = params, base = def(), onSet = () => {}) {
  let [key, name, min, max, unit, step = 1] = desc;
  let row = document.createElement('div');
  row.className = 'tuner';
  row.innerHTML =
    '<div><label>' +
    esc(name) +
    '</label><div class="num"><input type="number"><span class="unit">' +
    unit +
    '</span></div></div><input type="range">';
  let [input, slider] = all('input', row);
  function sync(v) {
    input.value = slider.value = v;
    slider.style.setProperty('--fill', (100 * (v - min)) / (max - min) + '%');
  }
  for (let e of [input, slider]) {
    Object.assign(e, { min, max, step });
    e.setAttribute('aria-label', name + (e === input ? '数值' : '滑块'));
    e.oninput = () => {
      if (e.value === '' || e.valueAsNumber < min || e.valueAsNumber > max) return;
      obj[key] = e.valueAsNumber;
      if (e === slider) sync(obj[key]);
      else {
        slider.value = obj[key];
        slider.style.setProperty('--fill', (100 * (obj[key] - min)) / (max - min) + '%');
      }
      onSet();
      refresh();
    };
    e.onchange = () => {
      obj[key] = Math.max(
        min,
        Math.min(max, e.value === '' ? (obj[key] ?? base[key]) : Number(e.value)),
      );
      sync(obj[key]);
      onSet();
      change();
    };
  }
  row.ondblclick = (e) => {
    if (e.target === input) return;
    obj[key] = base[key];
    sync(obj[key]);
    onSet();
    change();
  };
  sync(obj[key] ?? base[key]);
  $(box).append(row);
}
function script(c) {
  return /[\u3040-\u30ff]/u.test(c)
    ? 'kana'
    : /[\uac00-\ud7af\u1100-\u11ff]/u.test(c)
      ? 'hangul'
      : /[\u3400-\u9fff\uf900-\ufaff\u{20000}-\u{323af}]/u.test(c)
        ? 'han'
        : /[\x20-\u024f]/u.test(c)
          ? 'latin'
          : 'other';
}
function localControls(box, obj, k) {
  let init = [100, 100, 0, 0],
    arr = obj[k] || [...init];
  [
    [0, '局部宽度', 50, 150, '%'],
    [1, '局部高度', 50, 150, '%'],
    [2, '水平偏移', -300, 300, '‰'],
    [3, '垂直偏移', -300, 300, '‰'],
  ].forEach((row) => tuner(box, row, arr, init, () => (obj[k] = arr)));
}
let presets = {
  轻盈窄体: { width: 83, weight: -8, tracking: 10 },
  海报粗体: { width: 93, weight: 44, slant: 9, tracking: 24 },
  几何圆角: { round: 58, weight: 12, tracking: 40 },
  舒展标题: { width: 118, tracking: 67, contrast: 28 },
  手写倾斜: { slant: 13, waist: 13, lift: 9, round: 19 },
};
function extract() {
  return Object.fromEntries([...common, ...additional].map(([k]) => [k, params[k]]));
}
function applyPreset(values) {
  for (let [k, , min, max] of [...common, ...additional])
    if (Number.isFinite(values[k])) params[k] = Math.min(max, Math.max(values[k], min));
  controls();
  change();
}
function controls() {
  if (!font) return;
  html('controlsList', '');
  html('more', '');
  for (let a of font.axes) {
    let name =
      { wght: '字重', wdth: '宽度', opsz: '视觉字号', slnt: '倾角', ital: '斜体' }[a.tag] || '轴';
    tuner(
      'controlsList',
      [a.tag, name + ' · ' + a.tag, a.min, a.max, '', a.max - a.min <= 5 ? 0.01 : 1],
      params.axes,
      { [a.tag]: a.base },
    );
  }
  common.forEach((x) => tuner('controlsList', x));
  additional.forEach((x) => tuner('more', x));
  html('modeBox', '');
  if (mode === 1) {
    html(
      'modeBox',
      '<h3>单字编辑</h3><div class="pair"><input id="character" class="input" aria-label="选择单字" value="' +
        esc(sel) +
        '"><button id="clearChar">复原单字</button></div><p>拖动方形节点与圆形控制点。方向键精调，Shift 加速。滚轮缩放，拖动画布平移。</p><div id="local"></div>',
    );
    $('character').onchange = async () => {
      let c = [...$('character').value][0];
      if (!c) return;
      sel = c;
      chosen = null;
      let data = await api('preview', { ...query(), text: c });
      Object.assign(glyphs, data);
      controls();
      refresh();
    };
    let g = glyphs[sel];
    if (g) localControls('local', params.local, g.gid);
    click('clearChar', () => {
      if (g) {
        delete params.local[g.gid];
        delete params.edits[g.gid];
        chosen = null;
        controls();
        change();
      }
    });
  }
  if (mode === 2) {
    html(
      'modeBox',
      '<h3>风格坐标</h3><p>横轴调整宽窄，纵轴调整笔画粗细。</p><div class="pad" id="pad"><b id="dot"></b></div><div class="row"><label>紧凑</label><label>舒展</label></div><div class="stack"><button class="outline" id="ref">' +
        esc(ref?.name || '选择参考字体') +
        '</button><button class="outline" id="match">匹配参考特征</button></div><div id="mixture"></div><p>仅节点结构一致的字形尝试插值，其余保留基础轮廓。混合前检查轮廓对应关系。</p>',
    );
    function dot() {
      Object.assign($('dot').style, {
        left: ((params.width - 50) / 110) * 100 + '%',
        top: ((70 - params.weight) / 105) * 100 + '%',
      });
    }
    dot();
    function pick(e) {
      let b = $('pad').getBoundingClientRect();
      params.width = Math.round(50 + 110 * Math.min(1, Math.max(0, (e.clientX - b.x) / b.width)));
      params.weight = Math.round(70 - 105 * Math.min(1, Math.max(0, (e.clientY - b.y) / b.height)));
      dot();
      refresh();
    }
    $('pad').onpointerdown = (e) => {
      $('pad').setPointerCapture(e.pointerId);
      pick(e);
    };
    $('pad').onpointermove = (e) => {
      if ($('pad').hasPointerCapture(e.pointerId)) pick(e);
    };
    $('pad').onpointerup = () => {
      controls();
      change();
    };
    click('ref', () => {
      let opts = fonts.concat(imported);
      modal(
        '参考字体',
        '<select id="refs">' +
          opts.map((f, i) => '<option value="' + i + '">' + esc(f.name) + '</option>').join('') +
          '</select><button class="outline" id="refBrowse">从本地导入</button><button class="primary" id="refAdd">使用参考</button>',
      );
      click('refAdd', () => {
        let e = opts[$('refs').value];
        $('modal').close();
        choose(e, 0, true);
      });
      click('refBrowse', () => {
        $('modal').close();
        picker(1);
      });
    });
    if (ref) tuner('mixture', ['mix', '轮廓融合', 0, 100, '%']);
    $('match').disabled = !ref;
    click('match', match);
  }
  html(
    'spacing',
    '<p>输入两个字符。单位为千分之一 em，值将替换该字距对。</p><div class="pair"><input aria-label="字符对" class="input" id="pairKey" value="AV"><input aria-label="间距" id="pairValue" value="-60" class="input" type="number" min="-500" max="500"><button id="setPair">设置</button></div><div id="pairList"></div><p>按文字系统调整，单字设置优先。</p><select id="script"><option value="latin">拉丁字母与数字</option><option value="han">汉字</option><option value="kana">日文假名</option><option value="hangul">韩文</option><option value="other">其他</option></select><div id="group"></div>',
  );
  let group = () => {
    html('group', '');
    localControls('group', params.scripts, $('script').value);
  };
  $('script').onchange = group;
  group();
  for (let [k, v] of Object.entries(params.pairs)) {
    let b = document.createElement('button');
    b.textContent = k + ' ' + v + ' ×';
    b.onclick = () => {
      delete params.pairs[k];
      controls();
      change();
    };
    $('pairList').append(b);
  }
  click('setPair', () => {
    let k = $('pairKey').value,
      val = $('pairValue').valueAsNumber;
    if ([...k].length !== 2 || !Number.isFinite(val) || Math.abs(val) > 500)
      return note('请设置两个字符和有效的间距');
    params.pairs[k] = val;
    controls();
    change();
  });
  html(
    'presets',
    '<div class="stack">' +
      Object.keys(presets)
        .map((x) => '<button class="outline">' + x + '</button>')
        .join('') +
      '</div><p>预设仅调整全局几何参数。保存后可用“打开”载入。</p><button class="outline" id="keep">保存当前参数</button>',
  );
  all('.stack button', $('presets')).forEach(
    (b) => (b.onclick = () => applyPreset({ ...def(), ...presets[b.textContent] })),
  );
  click('keep', () => download(JSON.stringify({ preset: extract() }), project().name + '.json'));
}
click('reset', () => {
  params = def();
  chosen = null;
  controls();
  change();
});
async function match() {
  let text = 'HOMWnaoeig023永字山水日天地中';
  let [a, b] = await Promise.all([font, ref].map((f) => api('preview', { ...query(def(), f), text })));
  let ratios = [];
  for (let c of text) {
    if (!a[c]?.advance || !b[c]?.advance) continue;
    let h = (g) => g.bounds[3] - g.bounds[1],
      w = (g) => g.bounds[2] - g.bounds[0];
    if (!h(a[c]) || !w(a[c])) continue;
    let k = font.upm / ref.upm;
    ratios.push([
      (k * w(b[c])) / w(a[c]),
      (k * h(b[c])) / h(a[c]),
      a[c].advance / font.upm,
      b[c].advance / ref.upm,
    ]);
  }
  if (ratios.length < 3) return note('共同样本不足，至少需要三个可比较字形');
  let med = (i) => ratios.map((r) => r[i]).sort((a, b) => a - b)[Math.floor(ratios.length / 2)];
  propose(
    {
      width: Math.round(med(0) * 100),
      height: Math.round(med(1) * 100),
      tracking: Math.round(1000 * (med(3) - med(0) * med(2))),
    },
    '共有 ' + ratios.length + ' 个样本，以字面宽高及前进宽度的中位数估算。',
  );
}
function propose(values, explain) {
  let rows = [...common, ...additional].filter(([k]) => k in values);
  for (let [k, , min, max] of rows) values[k] = Math.min(max, Math.max(min, values[k]));
  let before = clone(params);
  modal(
    '确认设计建议',
    '<p>' +
      esc(explain) +
      '</p>' +
      rows
        .map(
          ([k, label, , , unit]) =>
            '<p class="row"><b>' +
            label +
            '</b><span>' +
            before[k] +
            unit +
            ' → ' +
            values[k] +
            unit +
            '</span></p>',
        )
        .join('') +
      '<button class="outline" id="peek">试看效果</button><button class="primary" id="use">应用方案</button>',
  );
  let keep = false;
  let revert = () => {
    if (!keep) {
      params = before;
      refresh();
    }
  };
  $('modal').addEventListener('close', revert, { once: true });
  click('peek', () => {
    Object.assign(params, values);
    refresh();
    $('modal').style.marginRight = '12px';
    $('modal').addEventListener('close', () => ($('modal').style.marginRight = ''), { once: true });
  });
  click('use', () => {
    keep = true;
    $('modal').close();
    applyPreset(values);
  });
}
click('suggest', () => {
  modal(
    '设计助手',
    '<p>离线规则建议 · 输入偏好的风格，或从样本图估算明暗密度。不会上传图片。</p><textarea id="brief" class="input" placeholder="例如，略窄、圆润、加粗、稍向右倾斜"></textarea><input id="picture" type="file" class="input" accept="image/jpeg,image/png,image/webp"><button class="primary" id="generate">查看建议</button>',
  );
  click('generate', async () => {
    let prompt = $('brief').value,
      values = {},
      picture = $('picture').files[0];
    for (let [re, obj] of [
      [/窄|紧凑|condensed/, { width: 85, tracking: -8 }],
      [/宽|舒展/, { width: 116, tracking: 42 }],
      [/圆|柔和/, { round: 52 }],
      [/粗|醒目|bold/, { weight: 35 }],
      [/细|轻盈/, { weight: -14 }],
      [/斜|动感/, { slant: 10 }],
      [/左倾/, { slant: -9 }],
      [/高挑/, { height: 117 }],
      [/扁平/, { height: 86 }],
      [/正文|小字号/, { weight: 8, tracking: 22 }],
      [/科技|几何/, { waist: -12, tracking: 32, contrast: 16 }],
    ])
      if (re.test(prompt.toLowerCase())) Object.assign(values, obj);
    if (picture) {
      if (picture.size > 12e6) throw Error('图片不能超过 12 MB');
      let img = await createImageBitmap(picture, { resizeWidth: 160, resizeHeight: 160 });
      let canvas = new OffscreenCanvas(160, 160),
        ctx = canvas.getContext('2d');
      ctx.fillStyle = 'white';
      ctx.fillRect(0, 0, 160, 160);
      ctx.drawImage(img, 0, 0);
      img.close();
      let data = ctx.getImageData(0, 0, 160, 160).data,
        dark = 0;
      for (let i = 0; i < data.length; i += 4)
        if (data[i] * 0.299 + data[i + 1] * 0.587 + data[i + 2] * 0.114 < 128) dark++;
      values.weight = Math.round((Math.min(dark, 25600 - dark) / 25600 - 0.18) * 170);
    }
    if (!Object.keys(values).length) throw Error('可试试“圆润”“高挑”“粗体”“窄体”“左倾”等关键词');
    propose(
      values,
      picture ? '根据前景像素比例估算笔画粗细，适合纯背景样本。' : '依据关键词映射到可调节的参数。',
    );
  });
});

click('export', () => {
  if (!font) return;
  modal(
    '导出字体',
    '<label class="field">新字体家族名称<input class="input" id="outputName" maxlength="55" value="' +
      esc(project().name) +
      '"></label><label class="field">目标格式<select id="outputFormat"><option value="ttf">TrueType · 静态 TTF</option><option value="variable">可变 TTF · 新建 75–125% 字宽轴</option><option value="woff">网页字体 · WOFF</option><option value="woff2">网页字体 · WOFF2（扩展）</option><option value="otf">OpenType · CFF OTF</option><option value="family">静态家族 · 轻体 / 常规 / 粗体</option></select></label><p class="warn">生成新的横排展示字体。保留字符映射，复合字形会展开，三次曲线会近似转换。移除原提示指令、复杂排版、竖排与原有可变轴，原生 GPOS 字距不保留。请检查小字号和复杂文字。' +
      (params.mix ? ' 混合结果需逐字复核。' : '') +
      '</p><label><input id="consent" type="checkbox"> 已核对字体许可，允许修改、导出并使用新名称。</label><button class="primary" id="make" disabled>生成并保存</button><p id="progress"></p><button class="outline" id="abort" hidden>取消导出</button>',
  );
  let consent = $('consent'),
    make = $('make'),
    cancel = false;
  consent.onchange = () => (make.disabled = !consent.checked);
  let stop = () => {
    cancel = true;
    api('cancel');
  };
  click('abort', stop);
  make.onclick = async () => {
    let name = $('outputName').value.trim(),
      format = $('outputFormat').value;
    if (!name) throw Error('请填写新名称');
    $('err')?.remove();
    make.disabled = consent.disabled = true;
    $('abort').hidden = false;
    $('modal').addEventListener('close', stop, { once: true });
    let list =
        format === 'family'
          ? [
              [' Light', -16],
              [' Regular', 0],
              [' Bold', 34],
            ]
          : [['', 0]],
      result = [];
    try {
      for (let [suffix, add] of list) {
        if (cancel) break;
        let typ = format === 'family' ? 'ttf' : format;
        txt(
          'progress',
          '正在生成 ' + (result.length + 1) + ' / ' + list.length + ' · 全部 ' + font.count + ' 个字形…',
        );
        let blob = await api(
          'export',
          {
            ...query({ ...params, weight: Math.min(90, Math.max(-60, params.weight + add)) }),
            format: typ,
            name: name + suffix,
          },
          true,
        );
        if (cancel) break;
        let ff = new FontFace('GBCheck', await blob.arrayBuffer());
        await ff.load();
        result.push([blob, name + suffix + (typ === 'variable' ? '.vf.ttf' : '.' + typ)]);
      }
      if (cancel) {
        if ($('modal').open) txt('progress', '已取消，未写入文件');
        return;
      }
      if (result.length === 1) {
        download(...result[0]);
        $('modal').removeEventListener('close', stop);
        $('modal').close();
        note('字体已通过复读和浏览器加载检查 · 已请求下载');
      } else {
        html('progress', '');
        for (let a of result) {
          let b = document.createElement('button');
          b.textContent = '保存 ' + a[1];
          b.onclick = () => download(...a);
          $('progress').append(b);
        }
      }
    } catch (e) {
      if (!cancel) {
        txt('progress', '未写入字体。');
        error(e);
      }
    } finally {
      $('modal').removeEventListener('close', stop);
      make.disabled = consent.disabled = false;
      if ($('abort')) $('abort').hidden = true;
    }
  };
});
document.onkeydown = (e) => {
  if ($('modal').open) return;
  let k = e.key.toLowerCase(),
    input = /INPUT|TEXTAREA|SELECT/.test(e.target.tagName);
  if (e.ctrlKey || e.metaKey) {
    let cmd = {
      s: 'save',
      o: 'open',
      e: 'export',
      z: e.shiftKey ? 'redo' : 'undo',
      y: 'redo',
      0: 'fit',
    }[k];
    if (cmd && !(input && ['z', 'y'].includes(k) && e.target.type !== 'range')) {
      e.preventDefault();
      $(cmd).click();
    }
    return;
  }
  if (input) return;
  if (k === 'g') $('grid').click();
  if (k === 'c') $('compare').click();
  if (k === 'escape') resize(0);
  if (chosen != null && mode === 1 && !params.round && glyphs[sel]) {
    let vec = { arrowright: [1, 0], arrowleft: [-1, 0], arrowup: [0, 1], arrowdown: [0, -1] }[k];
    if (vec) {
      e.preventDefault();
      let n = e.shiftKey ? 10 : 1;
      editNode(chosen, vec[0] * n, vec[1] * n, params.edits[glyphs[sel].gid]?.[chosen] || [0, 0]);
      record();
    }
  }
};
async function init() {
  let data = await api('fonts');
  let names = [
    'Space Grotesk',
    'DM Serif Display',
    '站酷快乐体',
    'Playfair Display',
    'JetBrains Mono',
    'Inter',
    'Fraunces',
    'Shantell Sans',
    '龙藏体',
  ];
  let bundled = data.sample.map((filename, sample) => ({
    filename,
    sample,
    name: names[sample],
    type:
      [
        '几何 · 可变',
        '衬线',
        '简体中文',
        '衬线 · 可变',
        '等宽 · 可变',
        '无衬线 · 可变',
        '光学 · 多轴',
        '手写 · 多轴',
        '简体中文',
      ][sample] + '  /  OFL',
    family: 'GBSample' + sample,
    rank: [1, 0, 2, 4, 3, 5, 6, 8, 7][sample],
  }));
  fonts = bundled.concat(
    data.system.map((filename, file) => {
      let k = knownFile(filename);
      return {
        filename,
        file,
        rank: k ? 9 + featured.indexOf(k) : -1,
        name: k?.[1] || filename.replace(/\.[^.]+$/, ''),
        type: k?.[2] || '本机 · ' + filename.split('.').pop().toUpperCase(),
        family: k?.[3] || 'Segoe UI',
      };
    }),
  );
  let draft = sessionStorage.getItem('draft');
  library();
  await choose(bundled[1]);
  if (draft) {
    try {
      let doc = JSON.parse(draft);
      await restore(doc);
      original = '';
      updateHistory();
      note('已从本次会话恢复未保存的工程');
    } catch {
      note('无法恢复上次草稿，请打开本地工程');
    }
  }
  for (let e of bundled) {
    try {
      let fontFace = new FontFace(
        e.family,
        await (await api('raw', { sample: e.sample }, true)).arrayBuffer(),
      );
      await fontFace.load();
      document.fonts.add(fontFace);
    } catch {}
  }
}
init();

// 用户主动选择扫描范围。只在本机匹配，按实际共有的样本字符给出结果。
click('discover', () => {
  if (!font) return;
  modal(
    '找相似字体',
    '<p>依据当前草稿的字宽、字面、重心和轮廓分布排序。最多比较前 12 个不同的可用字符，集合默认使用第一面。仅在本机运行。</p><label><input id="scanSystem" type="checkbox" checked> 同时搜索已安装的本机字体</label><button id="scan" class="primary">查找相近字形</button><div id="hits" class="stack"></div>',
  );
  click('scan', async () => {
    let btn = $('scan'),
      out = $('hits');
    btn.disabled = true;
    btn.textContent = '正在本机比对…';
    out.replaceChildren();
    try {
      let result = await api('match', {
        ...query(),
        includeSystem: $('scanSystem').checked,
        text: $('sample').value,
      });
      let p = document.createElement('p');
      p.textContent =
        '已检查 ' +
        result.scanned +
        ' 款字体 · ' +
        result.count +
        ' 个样本字' +
        (result.count < 3 ? '（样本偏少，结果仅供参考）' : '');
      out.append(p);
      if (!result.hits.length) p.textContent += ' · 没有足够的共同字形';
      for (let hit of result.hits) {
        let e = fonts.find((f) =>
          hit.key.sample != null ? f.sample === hit.key.sample : f.file === hit.key.file,
        );
        if (!e) continue;
        let row = document.createElement('div');
        row.className = 'result';
        let f = hit;
        if (!f.glyphs) continue;
        if (!out.isConnected) break;
        let str = [...$('sample').value.replace(/\s/g, '')].slice(0, 7).join('');
        let glyphs = f.glyphs;
        let x = 0,
          d = '';
        for (let c of str) {
          let g = glyphs[c];
          if (!g) continue;
          d += '<path transform="translate(' + x + ' 0) scale(1 -1)" d="' + path(g) + '"/>';
          x += g.advance;
        }
        row.innerHTML =
          '<div class="row"><b>' +
          esc(hit.name) +
          '</b><small>' +
          (hit.missing ? '缺少 ' + esc(hit.missing) : '样本齐全') +
          '</small></div><div class="row"><svg width="190" height="50" viewBox="0 ' +
          -f.upm +
          ' ' +
          Math.max(f.upm, x) +
          ' ' +
          1.3 * f.upm +
          '" preserveAspectRatio="xMinYMid meet">' +
          d +
          '</svg><button>用作参考</button><button>切换</button></div>';
        let [use, open] = all('button', row);
        use.onclick = async () => {
          $('modal').close();
          await choose(e, 0, true);
          setMode(2);
        };
        open.onclick = () => {
          $('modal').close();
          choose(e);
        };
        out.append(row);
      }
    } finally {
      btn.disabled = false;
      btn.textContent = '重新匹配';
    }
  });
});

click('help', () =>
  modal(
    '快速上手',
    '<p>① 左侧精选含 9 款开放字体。“本机”读取 Windows 字体目录，也可以将字体或 .gbend 工程拖入窗口。</p><p>② 修改画布下方的文字。滚轮缩放、拖动平移、点“适应”复位。双击参数行恢复默认，右侧数字可直接输入。</p><p>③ 双击字形卡片，拖动节点或控制点。先关闭圆角再编辑节点。按住 Shift 配合方向键一次移动 10 个设计单位。</p><p>④ “找相似”按当前文字检索。选为参考后可匹配宽高和间距，轮廓融合仅处理兼容字形。</p><p>Ctrl + O 打开　 Ctrl + S 保存　 Ctrl + E 导出<br>Ctrl + Z / Y 撤销与重做　 G 辅助线　 C 对比</p><p>文件保存到浏览器下载位置。工程只存来源指纹和编辑数据，请保留原字体。扩展 WOFF2 转换需要 Python 3 与对应组件。</p>',
  ),
);
click('proof', async () => {
  if (!font) return;
  if (font.sample == null && !confirm('试排需要在内存中生成衍生字体。请确认有权修改该字体。')) return;
  modal('多字号试排', '<p id="proofWait">生成字体并交给浏览器排版…</p><div id="proofBox"></div>');
  let box = $('proofBox');
  let blob = await api(
    'export',
    { ...query(), format: 'ttf', name: 'GlyphBend Proof ' + Date.now() },
    true,
  );
  if (!box.isConnected) return;
  let face = new FontFace('GBProof' + Date.now(), await blob.arrayBuffer());
  await face.load();
  if (!box.isConnected) return;
  document.fonts.add(face);
  $('modal').addEventListener('close', () => document.fonts.delete(face), { once: true });
  txt('proofWait', '使用导出后的 TTF 实际排版 · 缺字用 □ 标明');
  let str = [...$('sample').value].map((c) => (glyphs[c] || /\s/.test(c) ? c : '□')).join('');
  for (let size of [12, 16, 24, 36, 54, 76]) {
    let row = document.createElement('div'),
      label = document.createElement('label'),
      line = document.createElement('div');
    label.textContent = size + ' px';
    line.style.fontFamily = face.family;
    line.style.fontSize = size + 'px';
    line.textContent = str;
    row.append(label, line);
    box.append(row);
  }
});
