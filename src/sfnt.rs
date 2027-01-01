use super::*;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};
use std::path::Path;
type Tables = BTreeMap<[u8; 4], Vec<u8>>;
pub(crate) fn u(b: &[u8], i: usize) -> Result<u16> {
    Ok(u16::from_be_bytes(
        b.get(i..i + 2).context("表截断")?.try_into()?,
    ))
}
pub(crate) fn d(b: &[u8], i: usize) -> Result<usize> {
    Ok(u32::from_be_bytes(b.get(i..i + 4).context("表截断")?.try_into()?) as usize)
}
pub(crate) fn p(v: &mut [u8], i: usize, a: i32) {
    v[i..i + 2].copy_from_slice(&(a as u16).to_be_bytes())
}
pub(crate) fn q(v: &mut [u8], i: usize, a: usize) {
    v[i..i + 4].copy_from_slice(&(a as u32).to_be_bytes())
}
pub(crate) fn w(v: &mut Vec<u8>, a: i32) {
    v.extend((a as u16).to_be_bytes())
}
fn l(v: &mut Vec<u8>, a: usize) {
    v.extend((a as u32).to_be_bytes())
}
fn pad(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(4) {
        v.push(0)
    }
}
fn sum(b: &[u8]) -> u32 {
    b.chunks(4).fold(0u32, |acc, c| {
        let mut t = [0; 4];
        t[..c.len()].copy_from_slice(c);
        acc.wrapping_add(u32::from_be_bytes(t))
    })
}
fn table<'a>(f: &Face<'a>, tag: &[u8; 4]) -> Result<&'a [u8]> {
    f.raw_face()
        .table(Tag::from_bytes(tag))
        .context("缺少必要的字体表")
}
pub fn nonempty(f: &Face, g: GlyphId) -> Result<bool> {
    let Ok(loc) = table(f, b"loca") else {
        return Ok(false);
    };
    let pos = |n: usize| -> Result<usize> {
        if u(table(f, b"head")?, 50)? == 0 {
            Ok(u(loc, n * 2)? as usize * 2)
        } else {
            d(loc, n * 4)
        }
    };
    let i = g.0 as usize;
    let (a, b) = (pos(i)?, pos(i + 1)?);
    ensure!(b >= a && b <= table(f, b"glyf")?.len(), "轮廓索引越界");
    Ok(b > a && u(table(f, b"glyf")?, a)? != 0)
}
fn pack(t: &Tables, version: usize, web: bool) -> Result<Vec<u8>> {
    let n = t.len();
    ensure!((1..=256).contains(&n), "表数量不支持");
    let mut out = vec![0; if web { 44 + 20 * n } else { 12 + 16 * n }];
    if !web {
        let size = t
            .values()
            .map(|v| v.len().next_multiple_of(4))
            .sum::<usize>();
        ensure!(size + out.len() <= LIMIT, "字体数据过大");
        out.reserve_exact(size);
    }
    let mut head = None;
    if web {
        out[..4].copy_from_slice(b"wOFF");
        q(&mut out, 4, version);
        p(&mut out, 12, n as i32);
        p(&mut out, 20, 1)
    } else {
        q(&mut out, 0, version);
        p(&mut out, 4, n as i32);
        let power = n.ilog2() as i32;
        p(&mut out, 6, 16 << power);
        p(&mut out, 8, power);
        p(&mut out, 10, n as i32 * 16 - (16 << power))
    }
    let mut total = 12 + 16 * n;
    for (index, (tag, data)) in t.iter().enumerate() {
        let pos = out.len();
        let i = if web {
            44 + 20 * index
        } else {
            12 + 16 * index
        };
        out[i..i + 4].copy_from_slice(tag);
        let mut check = sum(data);
        if tag == b"head" {
            ensure!(data.len() >= 54, "head 过短");
            head = Some(pos);
            check = check.wrapping_sub(d(data, 8)? as u32)
        }
        if web {
            let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
            enc.write_all(data)?;
            let z = enc.finish()?;
            let bytes = if z.len() < data.len() { &z } else { data };
            q(&mut out, i + 4, pos);
            q(&mut out, i + 8, bytes.len());
            q(&mut out, i + 12, data.len());
            q(&mut out, i + 16, check as usize);
            out.extend(bytes)
        } else {
            q(&mut out, i + 4, check as usize);
            q(&mut out, i + 8, pos);
            q(&mut out, i + 12, data.len());
            out.extend(data)
        }
        pad(&mut out);
        total += data.len().next_multiple_of(4);
        ensure!(out.len() <= LIMIT, "字体数据过大");
    }
    if web {
        let n = out.len();
        q(&mut out, 8, n);
        q(&mut out, 16, total)
    } else {
        let k = head.context("缺少 head")? + 8;
        q(&mut out, k, 0);
        let a = 0xb1b0afbau32.wrapping_sub(sum(&out));
        q(&mut out, k, a as usize)
    }
    Ok(out)
}
pub fn decode(b: Vec<u8>) -> Result<Vec<u8>> {
    ensure!(b.len() <= LIMIT && b.len() >= 12, "字体大小无效");
    if b.starts_with(b"wOF2") {
        return crate::codec::convert("decode", &b);
    }
    if !b.starts_with(b"wOFF") {
        return Ok(b);
    }
    let n = u(&b, 12)? as usize;
    ensure!((1..=256).contains(&n), "异常 WOFF 表数");
    let mut t = Tables::new();
    let mut total = 0;
    for i in 0..n {
        let j = 44 + i * 20;
        let off = d(&b, j + 4)?;
        let size = d(&b, j + 8)?;
        let len = d(&b, j + 12)?;
        total += len;
        ensure!(size <= len && total <= LIMIT, "WOFF 解压超限");
        let bytes = b.get(off..off + size).context("WOFF 表截断")?;
        let mut data = Vec::new();
        if len == size {
            data.extend(bytes)
        } else {
            ZlibDecoder::new(bytes)
                .take(len as u64 + 1)
                .read_to_end(&mut data)?;
        }
        ensure!(data.len() == len, "解压长度错误");
        t.insert(b[j..j + 4].try_into()?, data);
    }
    pack(&t, d(&b, 4)?, false)
}
fn ps_name(name: &str) -> String {
    let mut ps: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(42)
        .collect();
    if name.len() > 42 || !ps.chars().any(|c| c.is_ascii_alphabetic()) || !name.is_ascii() {
        ps = format!("GlyphBend-{}", &fingerprint(name.as_bytes())[..8])
    }
    ps
}
fn names(f: &Face, family: &str, style: &str, name: &str, variable: bool) -> Result<Vec<u8>> {
    let ps = ps_name(name);
    let legacy = if style == "Light" { name } else { family };
    let mut fields = vec![
        (1, legacy.into()),
        (
            2,
            if style == "Bold" { "Bold" } else { "Regular" }.to_string(),
        ),
        (16, family.into()),
        (17, style.into()),
        (3, format!("GlyphBend;1.0;{}", ps)),
        (4, name.into()),
        (5, "Version 1.000".into()),
        (6, ps),
    ];
    for id in [0, 7, 8, 9, 11, 12, 13, 14] {
        if let Some(s) = f
            .names()
            .into_iter()
            .filter(|e| e.name_id == id)
            .find_map(|e| e.to_string())
        {
            fields.push((id, s))
        }
    }
    if variable {
        fields.push((256, "Width".into()));
        fields.push((257, "Narrow".into()));
        fields.push((258, "Wide".into()));
    }
    fields.sort_by_key(|x| x.0);
    let off = 6 + 12 * fields.len();
    let mut out = vec![0; off];
    p(&mut out, 2, fields.len() as i32);
    p(&mut out, 4, off as i32);
    for (i, (id, s)) in fields.into_iter().enumerate() {
        let at = 6 + i * 12;
        let start = out.len();
        for v in s.encode_utf16() {
            w(&mut out, v as i32)
        }
        let len = out.len() - start;
        ensure!(out.len() < 65536, "名称表过长");
        for (j, a) in [3, 1, 1033, id as i32, len as i32, (start - off) as i32]
            .iter()
            .enumerate()
        {
            p(&mut out, at + j * 2, *a)
        }
    }
    Ok(out)
}
fn encode_glyph(out: &mut Vec<u8>, gl: &Glyph) -> Result<(usize, usize)> {
    if gl.contours.is_empty() {
        return Ok((0, 0));
    }
    let nc = gl.contours.len();
    ensure!(nc < 32768, "轮廓过多");
    w(out, nc as i32);
    for n in gl.bounds {
        w(out, n as i32)
    }
    let mut m = 0;
    for c in &gl.contours {
        m += c.len();
        ensure!(m <= 65531, "字形节点过多");
        w(out, m as i32 - 1)
    }
    w(out, 0);
    // TrueType 短差分与重复坐标标志，保持轮廓点及顺序完全不变。
    let start = out.len();
    out.resize(start + m, 0);
    for axis in 0..2 {
        let mut last = 0;
        let short = 2 << axis;
        let positive = 16 << axis;
        for (i, pt) in gl.contours.iter().flatten().enumerate() {
            let v = pt[axis] as i32;
            let delta = v - last;
            let flag = &mut out[start + i];
            if axis == 0 {
                *flag = u8::from(pt[2] == 0.);
            }
            match delta {
                0 => *flag |= positive,
                -255..=255 => {
                    *flag |= short | if delta > 0 { positive } else { 0 };
                    out.push(delta.unsigned_abs() as u8);
                }
                _ => {
                    ensure!(i16::try_from(delta).is_ok(), "轮廓差分越界");
                    w(out, delta);
                }
            }
            last = v;
        }
    }
    pad(out);
    Ok((m, nc))
}
fn chars(f: &Face) -> Result<Vec<Option<char>>> {
    let mut out = vec![None; f.number_of_glyphs() as usize];
    let cmap = f.tables().cmap.context("缺少字符映射")?;
    if let Some(sub) = cmap
        .subtables
        .into_iter()
        .filter(|s| {
            s.is_unicode()
                && !matches!(
                    s.format,
                    ttf_parser::cmap::Format::UnicodeVariationSequences(_)
                )
        })
        .max_by_key(|s| s.encoding_id)
    {
        sub.codepoints(|v| {
            if let Some(g) = sub.glyph_index(v) {
                if let Some(e) = out.get_mut(g.0 as usize) {
                    if e.is_none() {
                        *e = char::from_u32(v)
                    }
                }
            }
        })
    }
    Ok(out)
}
fn kern(f: &Face, s: &Params) -> Result<Vec<u8>> {
    let mut pairs = BTreeMap::new();
    if let Some(k) = f.tables().kern {
        for sub in k.subtables {
            if sub.horizontal && !sub.variable && !sub.has_cross_stream {
                if let ttf_parser::kern::Format::Format0(v) = sub.format {
                    for x in v.pairs {
                        pairs.insert(x.pair, (x.value as f32 * s.width / 100.).round() as i32);
                    }
                }
            }
        }
    }
    for (key, val) in &s.pairs {
        let mut iter = key.chars();
        let mut id = || {
            iter.next()
                .and_then(|c| f.glyph_index(c))
                .map(|g| g.0 as u32)
                .context("字距对字符缺失")
        };
        let code = (id()? << 16) | id()?;
        ensure!(iter.next().is_none() && val.abs() <= 500., "字距对无效");
        pairs.insert(code, (val * f.units_per_em() as f32 / 1000.).round() as i32);
    }
    let n = pairs.len() as i32;
    if n == 0 {
        return Ok(vec![]);
    }
    ensure!(n <= 10920, "传统字距对数量过多");
    let k = n.ilog2() as i32;
    let mut v = Vec::new();
    for num in [0, 1, 0, 14 + 6 * n, 1, n, 6 << k, k, 6 * n - (6 << k)] {
        w(&mut v, num)
    }
    for (pair, num) in pairs {
        l(&mut v, pair as usize);
        w(&mut v, num)
    }
    Ok(v)
}
pub fn export(
    f: &Face,
    s: &Params,
    r: Option<&Face>,
    name: &str,
    format: &str,
    cancel: impl Fn() -> bool,
) -> Result<Vec<u8>> {
    ensure!(
        matches!(format, "ttf" | "woff" | "woff2" | "otf" | "variable"),
        "不支持此导出格式"
    );
    export_job(f, s, r, name, format, "", |_| cancel())
}
pub fn export_job(
    f: &Face,
    s: &Params,
    r: Option<&Face>,
    family: &str,
    format: &str,
    style: &str,
    progress: impl Fn(usize) -> bool,
) -> Result<Vec<u8>> {
    ensure!(
        matches!(style, "" | "Regular" | "Bold" | "Light"),
        "未知字重"
    );
    let full = if style.is_empty() {
        family.to_string()
    } else {
        format!("{family} {style}")
    };
    let name = full.as_str();
    let variable = format == "variable";
    let otf = format == "otf";
    let mut programs = Vec::new();
    let mut cff_size = 0;
    let web = format == "woff";
    ensure!(
        !family.trim().is_empty()
            && name.chars().count() <= 60
            && !name.chars().any(char::is_control),
        "请设置新字体名称，最多 60 个字符"
    );
    ensure!(
        !f.names()
            .into_iter()
            .filter(|n| [1, 4, 6, 16].contains(&n.name_id))
            .filter_map(|n| n.to_string())
            .any(|s| s.to_lowercase() == name.trim().to_lowercase()
                || s.to_lowercase() == family.trim().to_lowercase()),
        "请为作品另起新名称"
    );
    for tag in [b"COLR", b"SVG ", b"sbix", b"CBDT"] {
        ensure!(table(f, tag).is_err(), "彩色与位图字体仅限检查或预览")
    }
    ensure!(s.mix == 0. || r.is_some(), "请先加载参考字体");
    let mut t = Tables::new();
    let mut head = table(f, b"head")?.to_vec();
    let mut hhea = table(f, b"hhea")?.to_vec();
    ensure!(head.len() >= 54 && hhea.len() >= 36, "度量表不完整");
    let n = f.number_of_glyphs();
    ensure!(n > 0, "空字体");
    let mut hmtx = Vec::with_capacity(n as usize * 4);
    let mut loca = Vec::with_capacity((n as usize + 1) * 4);
    let mut glyf = Vec::with_capacity(if otf {
        0
    } else {
        table(f, b"glyf").map_or(n as usize * 96, |t| t.len().min(16 * 1024 * 1024))
    });
    let mut max_points = 0;
    let mut max_contours = 0;
    let mut max_advance = 0;
    let mut ext = [32767, 32767, -32768, -32768];
    let mut metrics = [32767, 32767, -32768];
    let mut total = 0i64;
    let mapping = if s.mix > 0. || !s.scripts.is_empty() {
        chars(f)?
    } else {
        vec![None; n as usize]
    };
    let mut variation = crate::variation::Width::new();
    ordered_glyphs(
        n,
        |i| glyph(f, GlyphId(i), mapping[i as usize], s, r),
        |i, gl| {
            if i % 64 == 0 && progress(i as usize * 94 / n as usize) {
                bail!("已取消导出")
            }
            l(&mut loca, glyf.len());
            let (m, k) = if otf {
                let bytes = crate::cff::encode(&gl)?;
                cff_size += bytes.len();
                ensure!(cff_size < LIMIT, "CFF 数据过大");
                programs.push(bytes);
                (gl.contours.iter().map(Vec::len).sum(), gl.contours.len())
            } else {
                encode_glyph(&mut glyf, &gl)?
            };
            ensure!(glyf.len() <= LIMIT, "导出文件过大");
            if variable {
                variation.append(&gl)?;
            }
            max_points = max_points.max(m);
            max_contours = max_contours.max(k);
            let [xmin, ymin, xmax, ymax] = gl.bounds.map(i32::from);
            let a = gl.advance;
            w(&mut hmtx, a);
            w(&mut hmtx, xmin);
            total += a as i64;
            max_advance = max_advance.max(a);
            if k > 0 {
                ext = [
                    ext[0].min(xmin),
                    ext[1].min(ymin),
                    ext[2].max(xmax),
                    ext[3].max(ymax),
                ];
                metrics = [
                    metrics[0].min(xmin),
                    metrics[1].min(a - xmax),
                    metrics[2].max(xmax),
                ]
            }
            Ok(())
        },
    )?;
    ensure!(!progress(94), "已取消导出");
    ensure!(max_points > 0, "没有可写轮廓");
    l(&mut loca, glyf.len());
    p(&mut head, 16, 3);
    p(&mut head, 44, i32::from(style == "Bold"));
    p(&mut head, 50, 1);
    for (i, num) in ext.into_iter().enumerate() {
        p(&mut head, 36 + i * 2, num)
    }
    p(&mut hhea, 10, max_advance);
    for (i, num) in metrics.into_iter().enumerate() {
        ensure!(i16::try_from(num).is_ok(), "水平度量溢出");
        p(&mut hhea, 12 + 2 * i, num)
    }
    p(&mut hhea, 34, n as i32);
    let mut maxp = vec![0; 32];
    q(&mut maxp, 0, 65536);
    p(&mut maxp, 4, n as i32);
    p(&mut maxp, 6, max_points as i32);
    p(&mut maxp, 8, max_contours as i32);
    p(&mut maxp, 14, 1);
    let mut post = vec![0; 32];
    q(&mut post, 0, 0x30000);
    p(&mut post, 8, -(f.units_per_em() as i32 / 10));
    p(&mut post, 10, f.units_per_em() as i32 / 20);
    let mut os = table(f, b"OS/2")?.to_vec();
    ensure!(os.len() >= 78, "缺少有效 OS/2");
    p(&mut os, 2, (total / n as i64).min(32767) as i32);
    let weight = match style {
        "Light" => 300,
        "Regular" => 400,
        "Bold" => 700,
        _ => s
            .axes
            .get("wght")
            .map_or(u(&os, 4)? as i32, |x| x.round() as i32)
            .clamp(1, 1000),
    };
    p(&mut os, 4, weight);
    p(&mut os, 62, if style == "Bold" { 32 } else { 64 });
    let up = (u(&os, 74)? as i32).max(ext[3]);
    let down = (u(&os, 76)? as i32).max(-ext[1]);
    p(&mut os, 74, up);
    p(&mut os, 76, down);
    if os.len() >= 90 {
        for off in [86, 88] {
            let val = (u(&os, off)? as i16 as f32 * s.height / 100.).round() as i32;
            p(&mut os, off, val)
        }
    }
    let gpos = Spacing::read(f)?.encode(f, s)?;
    if !gpos.is_empty() {
        t.insert(*b"GPOS", gpos);
    }
    let kerning = kern(f, s)?;
    if !kerning.is_empty() {
        t.insert(*b"kern", kerning);
    }
    if variable {
        let (fvar, gvar) = variation.finish(n);
        t.insert(*b"fvar", fvar);
        t.insert(*b"gvar", gvar);
    }
    for (tag, data) in [
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"maxp", maxp),
        (b"post", post),
        (b"OS/2", os),
        (b"glyf", glyf),
        (b"loca", loca),
        (b"cmap", table(f, b"cmap")?.to_vec()),
        (
            b"name",
            names(
                f,
                family,
                if style.is_empty() { "Regular" } else { style },
                name,
                variable,
            )?,
        ),
    ] {
        t.insert(*tag, data);
    }
    if otf {
        t.remove(b"glyf");
        t.remove(b"loca");
        let maxp = t.get_mut(b"maxp").unwrap();
        maxp.truncate(6);
        q(maxp, 0, 0x5000);
        p(t.get_mut(b"head").unwrap(), 50, 0);
        t.insert(
            *b"CFF ",
            crate::cff::pack(programs, &ps_name(name), f.units_per_em(), ext)?,
        );
    }
    ensure!(!progress(97), "已取消导出");
    let raw = pack(&t, if otf { 0x4f54544f } else { 65536 }, false)?;
    let check = Face::parse(&raw, 0).context("导出复读失败")?;
    ensure!(
        check.number_of_glyphs() == n && sum(&raw) == 0xb1b0afba,
        "校验失败"
    );
    ensure!(!progress(99), "已取消导出");
    if format == "woff2" {
        drop(t);
        return crate::codec::convert_job(format, &raw, || progress(99));
    }
    if web {
        q(
            t.get_mut(b"head").unwrap(),
            8,
            d(table(&check, b"head")?, 8)?,
        );
        drop(raw);
        pack(&t, 65536, true)
    } else {
        Ok(raw)
    }
}
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .context("无法新建目标，拒绝覆盖已有文件")?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}

// 大字库分块计算，并按原 GID 写入。每路只允许一个待写块，取消时接收端释放，工作线程随即退出。
fn ordered_glyphs(
    n: u16,
    make: impl Fn(u16) -> Result<Glyph> + Sync,
    mut write: impl FnMut(u16, Glyph) -> Result<()>,
) -> Result<()> {
    const BLOCK: usize = 16;
    let lanes = if n < 5000 {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(3))
    };
    if lanes == 1 {
        for i in 0..n {
            write(i, make(i)?)?;
        }
        return Ok(());
    }
    std::thread::scope(|scope| -> Result<()> {
        let mut queues = Vec::new();
        let count = n as usize;
        let make = &make;
        for lane in 0..lanes {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            queues.push(rx);
            scope.spawn(move || {
                for first in (lane * BLOCK..count).step_by(lanes * BLOCK) {
                    let batch = (first..(first + BLOCK).min(count))
                        .map(|i| make(i as u16))
                        .collect::<Result<Vec<_>>>();
                    if tx.send(batch).is_err() {
                        break;
                    }
                }
            });
        }
        for (b, first) in (0..count).step_by(BLOCK).enumerate() {
            let block = queues[b % lanes].recv().context("字形生成中断")??;
            for (i, g) in block.into_iter().enumerate() {
                write((first + i) as u16, g)?
            }
        }
        Ok(())
    })
}
