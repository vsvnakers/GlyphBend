//! 只提取横排 kern 特性中的 PairPos。保留稀疏字距对和紧凑的类别矩阵，
//! 解析源轴的变体值后输出静态调整，避免将失效的 GDEF 索引带入成品。
use super::*;
use crate::sfnt::{d, p, q, u, w};
use ttf_parser::gpos::{Device, PairAdjustment as Pair, PositioningSubtable, ValueRecord};

struct Sub<'a> {
    pair: Pair<'a>,
    raw: &'a [u8],
}
pub struct Spacing<'a> {
    lookups: Vec<Vec<Sub<'a>>>,
}
fn at(data: &[u8], offset: usize) -> Result<&[u8]> {
    data.get(u(data, offset)? as usize..)
        .context("字距表偏移无效")
}
fn adjustment(f: &Face, v: ValueRecord, scale: f32) -> i32 {
    let delta = if let Some(Device::Variation(dev)) = v.x_advance_device {
        f.tables()
            .gdef
            .and_then(|g| {
                g.glyph_variation_delta(dev.outer_index, dev.inner_index, f.variation_coordinates())
            })
            .unwrap_or(0.)
    } else {
        0.
    };
    ((v.x_advance as f32 + delta) * scale)
        .round()
        .clamp(-32768., 32767.) as i32
}
impl<'a> Spacing<'a> {
    pub fn read(f: &Face<'a>) -> Result<Self> {
        let mut lookups = vec![];
        if let Some(t) = f.tables().gpos {
            let list = at(
                f.raw_face()
                    .table(Tag::from_bytes(b"GPOS"))
                    .context("GPOS")?,
                8,
            )?;
            let indices: std::collections::BTreeSet<_> = t
                .features
                .into_iter()
                .filter(|x| x.tag == Tag::from_bytes(b"kern"))
                .flat_map(|x| x.lookup_indices.into_iter())
                .collect();
            for i in indices {
                let Some(lookup) = t.lookups.get(i) else {
                    continue;
                };
                let table = at(list, 2 + i as usize * 2)?;
                let mut subs = vec![];
                for j in 0..lookup.subtables.len() {
                    let Some(PositioningSubtable::Pair(pair)) = lookup.subtables.get(j) else {
                        continue;
                    };
                    let mut raw = at(table, 6 + j as usize * 2)?;
                    if u(table, 0)? == 9 {
                        raw = raw.get(d(raw, 4)?..).context("扩展字距表偏移无效")?;
                    }
                    if !matches!(u(raw, 4)?, 4 | 68) || u(raw, 6)? != 0 {
                        continue;
                    }
                    subs.push(Sub { pair, raw });
                }
                if !subs.is_empty() {
                    lookups.push(subs)
                }
            }
        }
        Ok(Self { lookups })
    }
    fn gap(&self, f: &Face, a: GlyphId, b: GlyphId, scale: f32) -> i32 {
        if self.lookups.is_empty() {
            if let Some(k) = f.tables().kern {
                for sub in k.subtables {
                    if sub.horizontal
                        && !sub.variable
                        && !sub.has_cross_stream
                        && matches!(sub.format, ttf_parser::kern::Format::Format0(_))
                    {
                        if let Some(x) = sub.glyphs_kerning(a, b) {
                            return (x as f32 * scale).round() as i32;
                        }
                    }
                }
            }
        }
        self.lookups
            .iter()
            .filter_map(|set| {
                set.iter().find_map(|s| {
                    let i = s.pair.coverage().get(a)?;
                    let (val, _) = match s.pair {
                        Pair::Format1 { .. } => return s.first(f, i, b, scale),
                        Pair::Format2 {
                            classes, matrix, ..
                        } => matrix.get((classes.0.get(a), classes.1.get(b)))?,
                    };
                    Some(adjustment(f, val, scale))
                })
            })
            .sum()
    }
    pub fn sample(&self, f: &Face, s: &Params, text: &str) -> BTreeMap<String, i32> {
        let mut out = BTreeMap::new();
        for (a, b) in text.chars().zip(text.chars().skip(1)) {
            if let (Some(x), Some(y)) = (f.glyph_index(a), f.glyph_index(b)) {
                let gap = self.gap(f, x, y, s.width / 100.);
                if gap != 0 {
                    out.insert(format!("{a}{b}"), gap);
                }
            }
        }
        out
    }
    pub fn encode(&self, f: &Face, s: &Params) -> Result<Vec<u8>> {
        if self.lookups.is_empty() {
            return Ok(vec![]);
        }
        let scale = s.width / 100.;
        let mut groups = vec![];
        let mut size = 0;
        for lookup in &self.lookups {
            let mut group = vec![];
            for sub in lookup {
                for bytes in sub.encode(f, scale)? {
                    size += bytes.len();
                    ensure!(size <= LIMIT, "字距数据过大");
                    group.push(bytes);
                }
            }
            groups.push(group)
        }
        // 手工输入表示最终值，在独立查找中仅追加差量。
        let mut corrections = BTreeMap::new();
        for (key, val) in &s.pairs {
            let mut ids = key.chars().map(|c| f.glyph_index(c));
            let a = ids.next().flatten().context("字距对字符缺失")?;
            let b = ids.next().flatten().context("字距对字符缺失")?;
            ensure!(ids.next().is_none() && val.abs() <= 500., "字距对无效");
            let delta =
                (val * f.units_per_em() as f32 / 1000.).round() as i32 - self.gap(f, a, b, scale);
            ensure!(i16::try_from(delta).is_ok(), "手动字距超出范围");
            if delta != 0 {
                corrections.insert((a.0, b.0), delta);
            }
        }
        if !corrections.is_empty() {
            let items: Vec<_> = corrections.into_iter().collect();
            for chunk in items.chunks(4000) {
                let mut rows: BTreeMap<u16, Vec<_>> = BTreeMap::new();
                for &((a, b), v) in chunk {
                    rows.entry(a).or_default().push((b, v));
                }
                let mut sub = words(&[1, 0, 4, 0, rows.len() as i32]);
                sub.resize(10 + 2 * rows.len(), 0);
                for (i, row) in rows.values().enumerate() {
                    offset(&mut sub, 10 + 2 * i)?;
                    w(&mut sub, row.len() as i32);
                    for &(b, val) in row {
                        w(&mut sub, b as i32);
                        w(&mut sub, val);
                    }
                }
                offset(&mut sub, 2)?;
                w(&mut sub, 1);
                w(&mut sub, rows.len() as i32);
                for key in rows.keys() {
                    w(&mut sub, *key as i32);
                }
                groups.push(vec![sub]);
            }
        }
        // DFLT 默认语言，单个 kern 特性。扩展查找允许表体超过 64 KiB。
        let mut out = words(&[
            1,
            0,
            10,
            30,
            0,
            1,
            0x4446,
            0x4c54,
            8,
            4,
            0,
            0,
            65535,
            1,
            0,
            1,
            0x6b65,
            0x726e,
            8,
            0,
            groups.len() as i32,
        ]);
        for i in 0..groups.len() {
            w(&mut out, i as i32);
        }
        offset(&mut out, 8)?;
        let base = out.len();
        w(&mut out, groups.len() as i32);
        out.resize(out.len() + groups.len() * 2, 0);
        let mut bodies = vec![];
        for (i, group) in groups.into_iter().enumerate() {
            let n = out.len() - base;
            ensure!(n + 6 + group.len() * 10 <= 65535, "字距查找数量过多");
            p(&mut out, base + 2 + 2 * i, n as i32);
            out.extend(words(&[9, 0, group.len() as i32]));
            for j in 0..group.len() {
                w(&mut out, (6 + 2 * group.len() + 8 * j) as i32);
            }
            for bytes in group {
                bodies.push((out.len(), bytes));
                out.extend(words(&[1, 2, 0, 0]));
            }
        }
        for (at, bytes) in bodies {
            let len = out.len();
            q(&mut out, at + 4, len - at);
            out.extend(bytes);
        }
        Ok(out)
    }
}
fn words(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|&x| (x as u16).to_be_bytes()).collect()
}
fn offset(b: &mut [u8], pos: usize) -> Result<()> {
    let len = b.len();
    ensure!(len < 65536, "字距子表偏移过大");
    p(b, pos, len as i32);
    Ok(())
}
// 格式一中的变体偏移相对于整个 PairSet，不能以记录数组首字节为基址。
fn direct(f: &Face, data: &[u8], step: usize, j: usize, scale: f32) -> Result<i32> {
    let pos = 2 + j * step;
    let mut value = u(data, pos + 2)? as i16 as f32;
    if step == 6 {
        let at = u(data, pos + 4)? as usize;
        if at != 0 && u(data, at + 4)? == 0x8000 {
            let (a, b) = (u(data, at)?, u(data, at + 2)?);
            value += f
                .tables()
                .gdef
                .and_then(|g| g.glyph_variation_delta(a, b, f.variation_coordinates()))
                .unwrap_or_default();
        }
    }
    Ok((value * scale).round().clamp(-32768., 32767.) as i32)
}
impl Sub<'_> {
    fn first(&self, f: &Face, i: u16, b: GlyphId, scale: f32) -> Option<i32> {
        let data = at(self.raw, 10 + i as usize * 2).ok()?;
        let step = if u(self.raw, 4).ok()? == 68 { 6 } else { 4 };
        let (mut lo, mut hi) = (0, u(data, 0).ok()? as usize);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match u(data, 2 + mid * step).ok()?.cmp(&b.0) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                _ => return direct(f, data, step, mid, scale).ok(),
            }
        }
        None
    }

    fn encode(&self, f: &Face, scale: f32) -> Result<Vec<Vec<u8>>> {
        let t = self.raw;
        let mut out;
        match self.pair {
            Pair::Format1 { .. } => {
                let n = u(t, 8)? as usize;
                let mut ids = vec![0u16; n];
                for gid in 0..f.number_of_glyphs() {
                    if let Some(idx) = self.pair.coverage().get(GlyphId(gid)) {
                        *ids.get_mut(idx as usize).context("字距覆盖不匹配")? = gid;
                    }
                }
                // 一行不可拆分，按首字形分段，覆盖表置于数据前方，限制 16 位相对偏移。
                let mut groups = vec![];
                let step = if u(t, 4)? == 68 { 6 } else { 4 };
                let mut first = 0;
                let mut total = 0;
                while first < n {
                    let mut end = first;
                    let mut len = 14;
                    while end < n {
                        let count = u(at(t, 10 + 2 * end)?, 0)? as usize;
                        let add = 6 + 4 * count;
                        if end > first && len + add > 65000 {
                            break;
                        }
                        len += add;
                        end += 1;
                    }
                    total += len;
                    ensure!(total < LIMIT, "字距数据过大");
                    let rows = end - first;
                    out = words(&[1, (10 + 2 * rows) as i32, 4, 0, rows as i32]);
                    out.resize(10 + 2 * rows, 0);
                    w(&mut out, 1);
                    w(&mut out, rows as i32);
                    for gid in &ids[first..end] {
                        w(&mut out, *gid as i32)
                    }
                    for i in first..end {
                        offset(&mut out, 10 + 2 * (i - first))?;
                        let data = at(t, 10 + i * 2)?;
                        let count = u(data, 0)? as usize;
                        w(&mut out, count as i32);
                        for j in 0..count {
                            w(&mut out, u(data, 2 + j * step)? as i32);
                            w(&mut out, direct(f, data, step, j, scale)?);
                        }
                    }
                    groups.push(out);
                    first = end;
                }
                return Ok(groups);
            }
            Pair::Format2 { matrix, .. } => {
                let (rows, cols) = (u(t, 12)?, u(t, 14)?);
                ensure!(rows as usize * (cols as usize) < 32768, "字距矩阵过大");
                out = words(&[2, 0, 4, 0, 0, 0, rows as i32, cols as i32]);
                for i in 0..rows {
                    for j in 0..cols {
                        let (v, _) = matrix.get((i, j)).context("字距矩阵损坏")?;
                        w(&mut out, adjustment(f, v, scale));
                    }
                }
                for pos in [8, 10] {
                    copy_index(&mut out, t, pos, true)?;
                }
            }
        }
        copy_index(&mut out, t, 2, false)?;
        Ok(vec![out])
    }
}
fn copy_index(out: &mut Vec<u8>, src: &[u8], pos: usize, class: bool) -> Result<()> {
    let t = at(src, pos)?;
    let len = match u(t, 0)? {
        1 if class => 6 + 2 * u(t, 4)? as usize,
        1 => 4 + 2 * u(t, 2)? as usize,
        2 => 4 + 6 * u(t, 2)? as usize,
        _ => bail!("未知字距索引格式"),
    };
    offset(out, pos)?;
    out.extend_from_slice(t.get(..len).context("字距索引损坏")?);
    Ok(())
}
