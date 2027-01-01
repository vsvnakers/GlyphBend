'use strict';

// 工程快照和界面设置保存在本机。串行提交，避免慢写回覆盖较新的草稿。
const workspace = (op, key, data) => api('workspace', { op, key, data });
const newKey = (kind) => kind + crypto.randomUUID().replaceAll('-', '');
let draftKey = '',
  recentKey = '',
  draftTimer,
  draftQueue = Promise.resolve();
let restoring = false,
  booting = true,
  saving = false,
  heldDraft = false;
const shortcuts = {
  save: 'Ctrl+S',
  open: 'Ctrl+O',
  export: 'Ctrl+E',
  undo: 'Ctrl+Z',
  redo: 'Ctrl+Y',
  fit: 'Ctrl+0',
  grid: 'G',
  compare: 'C',
  recent: 'Ctrl+Shift+O',
  sideBySide: 'Ctrl+Shift+C',
};
let prefs = { dark: false, keys: { ...shortcuts } };
const savedDrafts = new Set();
function markDraft(key, exists) {
  if (!key.startsWith('draft')) return;
  if (exists) savedDrafts.add(key);
  else savedDrafts.delete(key);
  $('recent').classList.toggle('hasDraft', savedDrafts.size > 0);
}
function enqueue(op, key, data) {
  draftQueue = draftQueue
    .then(() => workspace(op, key, data))
    .then(() => markDraft(key, op === 'save'))
    .catch(() => {
      note('本机记录写入失败，请手动保存工程');
    });
  return draftQueue;
}
function rememberDraft(serialized, dirty) {
  if (booting || restoring || !draftKey) return;
  // 缺字体时保留旧快照。开始新编辑后使用独立编号，不能永久暂停自动保存。
  if (heldDraft && !dirty) return;
  heldDraft = false;
  clearTimeout(draftTimer);
  const key = draftKey;
  try {
    if (dirty) sessionStorage.setItem('draft', JSON.stringify({ key, doc: JSON.parse(serialized) }));
    else sessionStorage.removeItem('draft');
  } catch {}
  if (dirty) {
    draftTimer = setTimeout(() => enqueue('save', key, JSON.parse(serialized)), 400);
  } else if (hasDraft) {
    enqueue('delete', key);
  }
  hasDraft = dirty;
}
let hasDraft = false;
function beginDocument(incomingKey) {
  clearTimeout(draftTimer);
  if (draftKey && draftKey !== incomingKey && hasDraft && !heldDraft) enqueue('delete', draftKey);
  draftKey = newKey('draft');
  recentKey = newKey('recent');
  hasDraft = false;
  heldDraft = false;
}
function saveRecent(doc) {
  enqueue('save', recentKey, doc);
}
async function saveProject() {
  if (!font || saving) return;
  record();
  const serialized = JSON.stringify(project()),
    doc = JSON.parse(serialized),
    key = draftKey;
  const name = doc.name.replace(/[<>:"/\\|?*]/g, '-') + '.gbend';
  const done = () => {
    if (key !== draftKey) return;
    original = serialized;
    updateHistory();
    saveRecent(doc);
    note('工程已保存 · 请保留原始字体');
  };
  if (!window.showSaveFilePicker) {
    download(serialized, name);
    modal(
      '确认保存工程',
      '<p>已请求下载。请检查文件是否保存成功。取消或关闭此窗口会保留草稿。</p><button id="confirmDownload" class="primary">确认文件已保存</button>',
    );
    click('confirmDownload', () => {
      $('modal').close();
      done();
    });
    return;
  }
  saving = true;
  $('save').disabled = true;
  try {
    const handle = await window.showSaveFilePicker({
      suggestedName: name,
      excludeAcceptAllOption: true,
      types: [{ description: 'GlyphBend 工程', accept: { 'application/octet-stream': ['.gbend'] } }],
    });
    if (!handle.name.toLowerCase().endsWith('.gbend')) throw Error('请选择 .gbend 文件');
    const stream = await handle.createWritable();
    try {
      await stream.write(serialized);
      await stream.close();
    } catch (e) {
      try {
        await stream.abort();
      } catch {}
      throw e;
    }
    done();
  } catch (e) {
    if (e.name === 'AbortError') note('已取消保存，保留当前编辑');
    else error(Error('保存未完成，保留当前编辑。' + e.message));
  } finally {
    saving = false;
    $('save').disabled = false;
  }
}
function pinFonts() {
  if (!font) return;
  const ids = { id: font.id, refId: ref?.id };
  pinQueue = pinQueue.then(() => api('pin', ids)).catch(error);
}
let pinQueue = Promise.resolve();

async function recentProjects() {
  if (hasDraft && !heldDraft) {
    clearTimeout(draftTimer);
    await enqueue('save', draftKey, clone(project()));
  }
  await draftQueue;
  const { items } = await workspace('list');
  modal(
    '最近工程与草稿',
    '<p>本机自动保留未保存的草稿和最近 10 份已打开或保存的工程快照。仅含参数和文字，不含字体文件。</p><div id="recentList" class="stack"></div>',
  );
  const list = $('recentList');
  if (!items.length) list.textContent = '暂无记录。编辑后将自动保存草稿。';
  for (const item of items) {
    const draft = item.key.startsWith('draft');
    const row = document.createElement('div');
    row.className = 'row projectRow';
    row.innerHTML =
      '<button class="recentItem"><strong>' +
      (draft ? '草稿 · ' : '') +
      esc(item.name) +
      '</strong><small>' +
      esc(item.family) +
      ' · ' +
      new Date(item.time).toLocaleString() +
      '</small></button><button class="outline">移除</button>';
    row.firstChild.onclick = async () => {
      if (item.key === draftKey) {
        $('modal').close();
        return;
      }
      if (!$('dirty').hidden && !confirm('替换当前未保存的更改？')) return;
      const doc = await workspace('read', item.key);
      await restore(doc, { draft, key: item.key });
    };
    row.lastChild.onclick = async () => {
      const tip =
        item.key === draftKey
          ? '移除本机草稿？当前画布会保留，继续编辑时将重新生成草稿。'
          : '从本机移除此记录？不会删除手动保存的文件。';
      if (!confirm(tip)) return;
      await workspace('delete', item.key);
      row.remove();
      markDraft(item.key, false);
      if (item.key === draftKey) hasDraft = false;
      try {
        if (JSON.parse(sessionStorage.getItem('draft'))?.key === item.key) sessionStorage.removeItem('draft');
      } catch {}
      if (!list.children.length) list.textContent = '暂无记录。编辑后将自动保存草稿。';
    };
    list.append(row);
  }
}
click('recent', recentProjects);
function applyPrefs() {
  document.documentElement.classList.toggle('night', prefs.dark);
  for (const [id, key] of Object.entries(prefs.keys)) {
    const el = $(id);
    if (!el) continue;
    el.dataset.label ||= el.title.split(' Ctrl')[0] || el.textContent.trim();
    el.title = el.dataset.label + ' · ' + key;
  }
}
function chord(e) {
  return (
    (e.ctrlKey || e.metaKey ? 'Ctrl+' : '') +
    (e.altKey ? 'Alt+' : '') +
    (e.shiftKey ? 'Shift+' : '') +
    e.key.toUpperCase()
  );
}
click('preferences', () => {
  const keys = { ...prefs.keys };
  modal(
    '外观与快捷键',
    '<label class="row">深色界面<input id="night" type="checkbox"></label><p>画布明暗可独立调整。点选快捷键后按下新组合。</p><div id="bindings"></div><div class="row"><button id="defaults" class="link">恢复默认快捷键</button><button id="prefsDone" class="outline">保存设置</button></div>',
  );
  $('night').checked = prefs.dark;
  const labels = {
    save: '保存工程',
    open: '打开文件',
    export: '导出字体',
    undo: '撤销',
    redo: '重做',
    fit: '适应画布',
    grid: '辅助线',
    compare: '对照原稿',
    recent: '最近工程',
    sideBySide: '多字体对比',
  };
  function renderKeys() {
    $('bindings').replaceChildren();
    for (const [id, label] of Object.entries(labels)) {
      const row = document.createElement('label');
      row.className = 'row binding';
      row.innerHTML = label + '<input class="input" readonly value="' + esc(keys[id]) + '">';
      row.lastChild.onkeydown = (e) => {
        if (['Tab', 'Escape'].includes(e.key)) return;
        e.preventDefault();
        if (!/^[a-z0-9]$/i.test(e.key)) return;
        const key = chord(e);
        if (
          Object.entries(keys).some(([k, v]) => k !== id && v === key) ||
          (key === 'Ctrl+Shift+Z' && id !== 'redo')
        )
          return error(Error('此快捷键已占用'));
        keys[id] = key;
        e.target.value = key;
        $('err')?.remove();
      };
      $('bindings').append(row);
    }
  }
  renderKeys();
  click('defaults', () => {
    Object.assign(keys, shortcuts);
    renderKeys();
  });
  click('prefsDone', async () => {
    const data = { dark: $('night').checked, keys };
    await workspace('prefs', null, data);
    prefs = data;
    applyPrefs();
    $('modal').close();
  });
});

const loadedSamples = new Set();
const visibleSamples = new IntersectionObserver(
  (entries) => {
    for (const { target, isIntersecting } of entries) {
      if (!isIntersecting) continue;
      visibleSamples.unobserve(target);
      const i = Number(target.dataset.sample);
      if (loadedSamples.has(i)) continue;
      loadedSamples.add(i);
      api('raw', { sample: i }, true)
        .then((b) => b.arrayBuffer())
        .then((data) => new FontFace('GBSample' + i, data).load())
        .then((f) => document.fonts.add(f))
        .catch(() => loadedSamples.delete(i));
    }
  },
  { root: $('list') },
);

async function startup() {
  try {
    const stored = await workspace('list');
    prefs.dark = !!stored.prefs.dark;
    for (const id in shortcuts) {
      const k = stored.prefs.keys?.[id];
      if (typeof k === 'string' && /^(Ctrl\+)?(Alt\+)?(Shift\+)?[A-Z0-9]$/.test(k)) prefs.keys[id] = k;
    }
    for (const item of stored.items) markDraft(item.key, true);
  } catch {
    note('本机草稿目录不可用，请手动保存工程');
  }
  applyPrefs();
  let draft;
  try {
    draft = JSON.parse(sessionStorage.getItem('draft'));
  } catch {}
  library();
  await choose(fonts[1]);
  if (!font) throw Error('默认字体未加载');
  booting = false;
  if (draft) {
    heldDraft = true;
    const key = draft.key || newKey('draft'),
      doc = draft.doc || draft;
    try {
      if (!(await restore(doc, { draft: true, key }))) await enqueue('save', key, doc);
    } catch {
      await enqueue('save', key, doc);
      note('草稿尚未恢复，请从最近工程重新打开');
    }
  } else if ($('recent').classList.contains('hasDraft')) {
    note('检测到本地草稿，点击“最近工程”继续编辑');
  }
}
async function connect() {
  for (const delay of [0, 400, 1200, 3000]) {
    if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
    try {
      await init();
      $('retry').hidden = true;
      return;
    } catch {
      txt('state', '正在重新连接…');
    }
  }
  $('retry').hidden = false;
  txt('state', '连接失败，请重试或重新启动 GlyphBend');
}
click('retry', () => {
  if (!font) connect();
  else
    api('ping')
      .then(() => {
        refresh();
        $('retry').hidden = true;
      })
      .catch(error);
});
// 对比通过预览接口获取轮廓，不安装字体，也不改变当前的编辑参数。
async function sideBySide(entries) {
  if (!font) return;
  const list = [...imported, ...fonts];
  const choices = entries || [null, list.find((f) => f.filename !== font.filename)];
  modal(
    '多字体对比',
    '<p>对照同一段文字的形态与缺字情况。也可以直接拖入 2 至 4 个字体。</p><input class="input" id="compareText" maxlength="128" aria-label="对比文字"><div id="comparisons"></div><button class="outline" id="addColumn">添加字体</button>',
  );
  const area = $('comparisons'),
    input = $('compareText');
  input.value = [...$('sample').value].slice(0, 128).join('');
  function add(entry) {
    const card = document.createElement('section');
    card.className = 'compareCard';
    const select = document.createElement('select');
    select.setAttribute('aria-label', '对比字体');
    select.add(new Option('当前设计 · ' + font.name, '-1'));
    list.forEach((f, i) => select.add(new Option(f.name, i)));
    select.value = String(list.indexOf(entry));
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    const tip = document.createElement('small');
    card.append(select, svg, tip);
    area.append(card);
    let seq = 0,
      current,
      pending;
    card.paint = async () => {
      const n = ++seq,
        e = list[+select.value],
        str = input.value || 'Forma';
      tip.textContent = '载入中…';
      try {
        if (current !== e) {
          current = e;
          pending = e ? getFont(e) : null;
        }
        const face = pending ? await pending : font;
        if (n !== seq || !area.isConnected) return;
        const data = await api('preview', {
          ...(e ? { id: face.id, index: face.index, params: def() } : query()),
          text: str,
        });
        if (n !== seq || !area.isConnected) return;
        const u = face.upm,
          missing = new Set();
        let x = 0,
          out = '',
          last = '';
        for (const c of str) {
          const g = data[c];
          if (!e && last) x += pairGap(last, c, params);
          if (g) out += '<path transform="translate(' + x + ' 0) scale(1 -1)" d="' + path(g) + '"/>';
          else if (!/\s/.test(c)) {
            missing.add(c);
            out +=
              '<rect x="' +
              x +
              '" y="' +
              -u * 0.65 +
              '" width="' +
              u * 0.55 +
              '" height="' +
              u * 0.65 +
              '" fill="none" stroke="currentColor" stroke-width="' +
              u * 0.03 +
              '"/>';
          }
          x += g?.advance ?? u * 0.72;
          last = c;
        }
        svg.innerHTML = out;
        card.units = u;
        card.width = x / u;
        const width = Math.max(3, ...Array.from(area.children, (c) => c.width || 0)) + 0.4;
        for (const sibling of area.children) {
          const em = sibling.units;
          if (em)
            sibling
              .querySelector('svg')
              .setAttribute('viewBox', [-0.2 * em, -1.1 * em, width * em, 1.5 * em].join(' '));
        }
        tip.textContent =
          (missing.size ? '缺字 ' + [...missing].join('') : '样本齐全') + ' · ' + (x / u).toFixed(2) + ' em';
      } catch (e) {
        if (n === seq) {
          current = null;
          pending = null;
          svg.replaceChildren();
          tip.textContent = e.message;
        }
      }
    };
    select.onchange = card.paint;
    card.paint();
    $('addColumn').disabled = area.children.length >= 4;
  }
  choices.forEach(add);
  $('addColumn').onclick = () => add(list[area.children.length]);
  let timer;
  input.oninput = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      for (const c of area.children) c.paint();
    }, 150);
  };
}
click('sideBySide', () => sideBySide());

// 对二次曲线作折线采样，筛查同一轮廓的非相邻线段交叉。限制检查量以免复杂字形卡住界面。
function inspectSample(str, map) {
  const missing = new Set(),
    overlaps = new Set(),
    broken = new Set(),
    checked = new Set();
  let budget = 180000,
    partial = false,
    last = '';
  function cross(a, b, c) {
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  }
  function invalid(contour) {
    if (contour.length < 2) return true;
    const pts = [contour[0]];
    for (let i = 1; i < contour.length; i++) {
      const p = contour[i];
      if (!p[2]) {
        pts.push(p);
        continue;
      }
      const a = pts.at(-1),
        b = contour[++i % contour.length];
      for (const t of [0.25, 0.5, 0.75, 1])
        pts.push([0, 1].map((k) => a[k] * (1 - t) ** 2 + 2 * p[k] * t * (1 - t) + b[k] * t * t));
    }
    let area = 0;
    for (let i = 0; i < pts.length; i++) {
      const a = pts[i],
        b = pts[(i + 1) % pts.length];
      area += a[0] * b[1] - a[1] * b[0];
      for (let j = i + 2; j < pts.length; j++) {
        if (--budget < 0) {
          partial = true;
          return false;
        }
        const c = pts[j],
          d = pts[(j + 1) % pts.length];
        if (cross(a, b, c) * cross(a, b, d) < 0 && cross(c, d, a) * cross(c, d, b) < 0) return true;
      }
    }
    return Math.abs(area) < 1;
  }
  for (const c of str) {
    const g = map[c],
      prev = map[last];
    if (/\s/.test(c)) {
      last = '';
      continue;
    }
    if (!g) missing.add(c);
    if (
      g &&
      prev &&
      prev.bounds[2] > prev.advance + pairGap(last, c, params) + g.bounds[0] &&
      Math.min(prev.bounds[3], g.bounds[3]) > Math.max(prev.bounds[1], g.bounds[1])
    )
      overlaps.add(last + c);
    if (g && !checked.has(c) && !partial) {
      checked.add(c);
      if (!g.contours.length || g.contours.some(invalid)) broken.add(c);
    }
    last = c;
  }
  const messages = [];
  for (const [set, title] of [
    [missing, '缺字'],
    [overlaps, '边界可能相碰'],
    [broken, '疑似空轮廓、退化或自交'],
  ]) {
    if (set.size) messages.push(title + ' ' + [...set].slice(0, 6).join('、') + (set.size > 6 ? ' 等' : ''));
  }
  if (partial) messages.push('复杂轮廓仅抽查');
  if (!messages.length) messages.push(str.trim() ? '样本文字未发现明显异常' : '未输入样本文字');
  return messages.join(' · ');
}

async function prepareExport() {
  const box = $('inspection'),
    consent = $('consent');
  const blockers = font.tables.filter((t) => ['COLR', 'SVG ', 'sbix', 'CBDT'].includes(t));
  if (blockers.length || (params.mix && !ref)) {
    box.textContent = blockers.length
      ? '当前字体包含 ' + blockers.join(' / ') + '，仅支持预览'
      : '需要重新选择参考字体';
    return;
  }
  const str = $('sample').value;
  try {
    const map = await api('preview', { ...query(), text: str });
    if (!box.isConnected) return;
    box.textContent = '样本预检 · ' + inspectSample(str, map);
    consent.disabled = false;
  } catch (e) {
    box.textContent = '预检失败 · ' + e.message;
  }
}

function bindExport() {
  const consent = $('consent'),
    make = $('make'),
    abort = $('abort'),
    progress = $('progress');
  const format = $('outputFormat'),
    name = $('outputName'),
    dialog = $('modal');
  consent.disabled = true;
  prepareExport();
  consent.onchange = () => (make.disabled = !consent.checked);
  make.onclick = async () => {
    if (make.disabled || !consent.checked || consent.disabled) return;
    const family = name.value.trim(),
      type = format.value;
    if (!family) return error(Error('请填写新名称'));
    if (type === 'family' && [...family].length > 52)
      return error(Error('家族名称最多 52 个字符，请为字重后缀留出空间'));
    const variants =
      type === 'family'
        ? [
            [' Light', -16],
            [' Regular', 0],
            [' Bold', 34],
          ]
        : [['', 0]];
    const typ = type === 'family' ? 'ttf' : type;
    const result = [],
      design = clone(query());
    let canceled = false,
      cancelRequest,
      completed = 0,
      failed;
    function stop() {
      if (canceled) return;
      canceled = true;
      progress.textContent = '正在取消…';
      cancelRequest = api('cancel').catch(() => {});
    }
    $('err')?.remove();
    make.disabled = consent.disabled = format.disabled = name.disabled = true;
    abort.hidden = false;
    abort.onclick = stop;
    dialog.addEventListener('close', stop, { once: true });
    async function run(i) {
      const [suffix, add] = variants[i];
      const weight = Math.min(90, Math.max(-60, design.params.weight + add));
      try {
        const blob = await api(
          'export',
          { ...design, params: { ...design.params, weight }, format: typ, name: family + suffix },
          true,
        );
        if (canceled || !progress.isConnected) return;
        await new FontFace('GBCheck', await blob.arrayBuffer()).load();
        if (canceled || !progress.isConnected) return;
        result[i] = [blob, family + suffix + (typ === 'variable' ? '.vf.ttf' : '.' + typ)];
        progress.textContent = '已验证 ' + ++completed + ' / ' + variants.length;
      } catch (e) {
        failed = e;
      }
    }
    try {
      progress.textContent = '正在生成 · ' + font.count + ' 个字形…';
      // 大字库串行，其他家族最多两路并行。所有字重验证通过后才显示保存入口。
      const limit = font.count > 12000 ? 1 : 2;
      for (let i = 0; i < variants.length && !canceled && !failed; i += limit)
        await Promise.all(variants.slice(i, i + limit).map((_, j) => run(i + j)));
      if (!progress.isConnected || !dialog.open) return;
      if (canceled) {
        progress.textContent = '已取消，可重新生成';
        return;
      }
      if (failed) throw failed;
      if (result.length === 1) {
        dialog.removeEventListener('close', stop);
        download(...result[0]);
        dialog.close();
        note('字体已通过复读和浏览器加载检查 · 已请求下载');
      } else {
        progress.replaceChildren();
        for (const item of result) {
          const b = document.createElement('button');
          b.textContent = '保存 ' + item[1];
          b.onclick = () => download(...item);
          progress.append(b);
        }
      }
    } catch (e) {
      progress.textContent = '未写入字体。';
      error(e);
    } finally {
      dialog.removeEventListener('close', stop);
      if (cancelRequest) await cancelRequest;
      make.disabled = consent.disabled = format.disabled = name.disabled = false;
      abort.hidden = true;
    }
  };
}

connect();
