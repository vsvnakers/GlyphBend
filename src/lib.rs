//! 字形计算、字体读写与桌面界面解耦。所有坐标使用字体设计单位。
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};
mod cff;
mod codec;
pub mod matching;
mod sfnt;
mod spacing;
pub use sfnt::{decode, export, export_job, write_new};
use sha2::{Digest, Sha256};
pub use spacing::Spacing;
pub const LIMIT: usize = 96 * 1024 * 1024;
pub fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn face_name(f: &Face) -> String {
    for id in [4, 1] {
        if let Some(s) = f
            .names()
            .into_iter()
            .filter(|n| n.name_id == id)
            .find_map(|n| n.to_string())
        {
            return s;
        }
    }
    "Untitled".into()
}
pub fn describe(b: &[u8], idx: u32) -> Result<Value> {
    let f = Face::parse(b, idx).context("无法解析字体或集合索引")?;
    let axes:Vec<_>=f.variation_axes().into_iter().map(|a|json!({"tag":a.tag.to_string(),"min":a.min_value,"max":a.max_value,"base":a.def_value})).collect();
    let n = ttf_parser::fonts_in_collection(b).unwrap_or(1);
    ensure!(n <= 128, "集合过大");
    let faces: Vec<_> = (0..n)
        .map(|i| {
            Face::parse(b, i)
                .map(|v| face_name(&v))
                .unwrap_or_else(|_| format!("#{}", i))
        })
        .collect();
    let tables: Vec<_> = [
        "glyf", "CFF ", "CFF2", "GSUB", "GPOS", "kern", "fpgm", "prep", "COLR", "CBDT", "sbix",
        "SVG ", "fvar", "vhea",
    ]
    .into_iter()
    .filter(|s| {
        f.raw_face()
            .table(Tag::from_bytes_lossy(s.as_bytes()))
            .is_some()
    })
    .collect();
    ensure!(
        tables
            .iter()
            .any(|s| matches!(*s, "glyf" | "CFF " | "CFF2")),
        "需要矢量轮廓，无法编辑纯位图字体"
    );
    Ok(
        json!({"name":face_name(&f),"upm":f.units_per_em(),"asc":f.ascender(),"desc":f.descender(),"count":f.number_of_glyphs(),"axes":axes,"faces":faces,"tables":tables,"index":idx,"id":fingerprint(b)}),
    )
}
#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Params {
    pub width: f32,
    pub height: f32,
    pub slant: f32,
    pub weight: f32,
    pub contrast: f32,
    pub tracking: f32,
    pub lift: f32,
    pub round: f32,
    pub waist: f32,
    pub flare: f32,
    pub mix: f32,
    pub axes: BTreeMap<String, f32>,
    pub edits: HashMap<u16, HashMap<usize, [f32; 2]>>,
    pub pairs: BTreeMap<String, f32>,
    pub local: HashMap<u16, [f32; 4]>,
    pub scripts: HashMap<String, [f32; 4]>,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            width: 100.,
            height: 100.,
            slant: 0.,
            weight: 0.,
            contrast: 0.,
            tracking: 0.,
            lift: 0.,
            round: 0.,
            waist: 0.,
            flare: 0.,
            mix: 0.,
            axes: BTreeMap::new(),
            edits: HashMap::new(),
            pairs: BTreeMap::new(),
            local: HashMap::new(),
            scripts: HashMap::new(),
        }
    }
}
impl Params {
    pub fn apply(&self, face: &mut Face) -> Result<()> {
        for (v, min, max) in [
            (self.width, 30., 200.),
            (self.height, 40., 170.),
            (self.slant, -36., 36.),
            (self.weight, -60., 90.),
            (self.contrast, -100., 100.),
            (self.tracking, -200., 400.),
            (self.lift, -300., 300.),
            (self.round, 0., 100.),
            (self.waist, -80., 80.),
            (self.flare, -80., 80.),
            (self.mix, 0., 100.),
        ] {
            ensure!((min..=max).contains(&v), "工程参数超出允许范围")
        }
        for (tag, v) in &self.axes {
            let a = face
                .variation_axes()
                .into_iter()
                .find(|a| a.tag.to_string() == *tag)
                .context("字体缺少工程所需的可变轴")?;
            ensure!(*v >= a.min_value && *v <= a.max_value, "轴值超出范围");
            face.set_variation(a.tag, *v).context("设置轴值失败")?;
        }
        ensure!(self.pairs.len() <= 8000, "字距对数量超限");
        for a in self.local.values().chain(self.scripts.values()) {
            ensure!(
                (20.0..=200.).contains(&a[0])
                    && (20.0..=200.).contains(&a[1])
                    && a[2].abs() <= 600.
                    && a[3].abs() <= 600.,
                "局部参数越界"
            )
        }
        Ok(())
    }
}
// 每点依次记录横坐标、纵坐标、是否为曲线控制点。
pub type Point = [f32; 3];
type Paths = Vec<Vec<Point>>;
#[derive(Default)]
struct Pen {
    contours: Paths,
    points: usize,
}
impl Pen {
    fn push(&mut self, x: f32, y: f32, off: f32) {
        self.points += 1;
        if self.points <= 65535 {
            if let Some(last) = self.contours.last_mut() {
                last.push([x, y, off])
            }
        }
    }
    fn cubic(&mut self, a: Point, b: Point, c: Point, d: Point, depth: u8) {
        let err = |i: usize| (a[i] - 3. * b[i] + 3. * c[i] - d[i]).abs();
        if depth >= 7 || err(0).max(err(1)) < 4. {
            let q = |i: usize| (3. * (b[i] + c[i]) - a[i] - d[i]) * 0.25;
            self.push(q(0), q(1), 1.);
            self.push(d[0], d[1], 0.);
        } else {
            let mid = |p: Point, q: Point| [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5, 0.];
            let ab = mid(a, b);
            let bc = mid(b, c);
            let cd = mid(c, d);
            let u = mid(ab, bc);
            let v = mid(bc, cd);
            let m = mid(u, v);
            self.cubic(a, ab, u, m, depth + 1);
            self.cubic(m, v, cd, d, depth + 1)
        }
    }
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        if self.points <= 65535 {
            self.contours.push(vec![])
        }
        self.push(x, y, 0.)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.push(x, y, 0.)
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.push(x1, y1, 1.);
        self.push(x, y, 0.)
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        if let Some(&p) = self.contours.last().and_then(|c| c.last()) {
            self.cubic(p, [x1, y1, 0.], [x2, y2, 0.], [x, y, 0.], 0)
        }
    }
    fn close(&mut self) {
        if let Some(c) = self.contours.last_mut() {
            if c.len() > 1 && c.first() == c.last() {
                c.pop();
            }
        }
    }
}
fn outlines(f: &Face, g: GlyphId) -> Result<Paths> {
    let mut p = Pen::default();
    let bounds = f.outline_glyph(g, &mut p);
    ensure!(
        p.points < 65535 && p.contours.len() < 32767,
        "字形 {} 过于复杂",
        g.0
    );
    if bounds.is_none() && (!p.contours.is_empty() || sfnt::nonempty(f, g)?) {
        bail!("字形 {} 轮廓无法安全展开", g.0)
    }
    p.contours.retain(|c| !c.is_empty());
    Ok(p.contours)
}
fn area(path: &[Point]) -> f32 {
    path.iter()
        .zip(path.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum()
}
fn compatible(a: &Paths, b: &Paths) -> bool {
    !a.is_empty()
        && a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.len() == y.len()
                && area(x) * area(y) > 0.
                && x.iter().zip(y).all(|(p, q)| p[2] == q[2])
        })
}
fn round_corners(c: &[Point], r: f32) -> Vec<Point> {
    let mut out = Vec::new();
    for (i, &p) in c.iter().enumerate() {
        let a = c[(i + c.len() - 1) % c.len()];
        let b = c[(i + 1) % c.len()];
        if a[2] + b[2] + p[2] == 0. && c.len() > 2 {
            let cut = |q: Point| {
                let x = q[0] - p[0];
                let y = q[1] - p[1];
                let k = (r / x.hypot(y).max(0.01)).min(0.45);
                [p[0] + k * x, p[1] + k * y, 0.]
            };
            out.extend([cut(a), [p[0], p[1], 1.], cut(b)])
        } else {
            out.push(p)
        }
    }
    out
}
pub fn script(c: char) -> &'static str {
    match c as u32 {
        0x3040..=0x30ff => "kana",
        0xac00..=0xd7af | 0x1100..=0x11ff => "hangul",
        0x3400..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af => "han",
        0x20..=0x024f => "latin",
        _ => "other",
    }
}
#[derive(Serialize, Clone, Debug)]
pub struct Glyph {
    pub gid: u16,
    pub advance: i32,
    pub contours: Paths,
    pub mixed: bool,
    pub bounds: [i16; 4],
}
pub fn glyph(
    f: &Face,
    g: GlyphId,
    ch: Option<char>,
    s: &Params,
    reference: Option<&Face>,
) -> Result<Glyph> {
    transform(f, g, ch, s, reference, outlines(f, g)?)
}
fn transform(
    f: &Face,
    g: GlyphId,
    ch: Option<char>,
    s: &Params,
    reference: Option<&Face>,
    mut cs: Paths,
) -> Result<Glyph> {
    let em = f.units_per_em() as f32;
    let u = em / 1000.;
    let mut adv = f.glyph_hor_advance(g).unwrap_or(0) as f32;
    let mut mixed = false;
    if let (Some(r), Some(c)) = (reference, ch) {
        if s.mix > 0. {
            if let Some(id) = r.glyph_index(c) {
                let rc = outlines(r, id)?;
                if compatible(&cs, &rc) {
                    let ratio = em / r.units_per_em() as f32;
                    let k = s.mix / 100.;
                    for (a, b) in cs.iter_mut().flatten().zip(rc.iter().flatten()) {
                        for i in 0..2 {
                            a[i] += (b[i] * ratio - a[i]) * k;
                        }
                    }
                    adv += (r.glyph_hor_advance(id).unwrap_or(0) as f32 * ratio - adv) * k;
                    mixed = true
                }
            }
        }
    }
    let [w, h, dx, dy] = s
        .local
        .get(&g.0)
        .or_else(|| ch.and_then(|c| s.scripts.get(script(c))))
        .copied()
        .unwrap_or([100., 100., 0., 0.]);
    let sx = s.width * w / 10000.;
    let sy = s.height * h / 10000.;
    let sl = s.slant.to_radians().tan();
    let stroke = s.weight != 0. || s.contrast != 0.;
    let sign = if stroke {
        cs.iter()
            .map(|p| area(p))
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.)
            .signum()
    } else {
        0.
    };
    let edits = s.edits.get(&g.0);
    let mut index = 0;
    let mut bounds = [i16::MAX, i16::MAX, i16::MIN, i16::MIN];
    for path in &mut cs {
        let orig = if stroke { path.clone() } else { Vec::new() };
        let n = orig.len();
        for (i, pt) in path.iter_mut().enumerate() {
            let mut x = pt[0];
            let mut y = pt[1];
            if let Some([a, b]) = edits.and_then(|m| m.get(&index)) {
                x += a;
                y += b
            }
            index += 1;
            if stroke {
                let normal = |a: Point, b: Point| {
                    let x = b[0] - a[0];
                    let y = b[1] - a[1];
                    let k = sign / x.hypot(y).max(0.01);
                    [y * k, -x * k]
                };
                let a = normal(orig[(i + n - 1) % n], orig[i]);
                let b = normal(orig[i], orig[(i + 1) % n]);
                let k = u / (1. + a[0] * b[0] + a[1] * b[1]).max(0.65) * 0.5;
                x += (a[0] + b[0]) * (s.weight + s.contrast * 0.25) * k;
                y += (a[1] + b[1]) * (s.weight - s.contrast * 0.25) * k;
            }
            let t = (y / em - 0.35) * 2.;
            x += (x - adv * 0.5)
                * (s.flare * t.abs() + s.waist * (1. - t * t).clamp(0., 1.))
                * 0.004;
            pt[0] = x * sx + y * sy * sl + dx * u;
            pt[1] = y * sy + (dy + s.lift) * u;
        }
        if s.round > 0. {
            *path = round_corners(path, s.round * u)
        }
        for pt in path.iter_mut() {
            for j in 0..2 {
                let v = pt[j].round();
                ensure!(v.is_finite() && v.abs() <= 32767., "字形 {} 坐标越界", g.0);
                pt[j] = v;
                bounds[j] = bounds[j].min(v as i16);
                bounds[j + 2] = bounds[j + 2].max(v as i16);
            }
        }
    }
    if cs.is_empty() {
        bounds = [0; 4]
    }
    if let Some(map) = s.edits.get(&g.0) {
        ensure!(map.keys().all(|i| *i < index), "节点与当前轮廓不兼容")
    }
    let advance = if adv == 0. {
        0
    } else {
        (adv * sx + s.tracking * u).round().max(1.) as i32
    };
    ensure!(advance <= 65535, "前进宽度越界");
    Ok(Glyph {
        gid: g.0,
        advance,
        contours: cs,
        mixed,
        bounds,
    })
}
pub fn svg_path(g: &Glyph) -> String {
    use std::fmt::Write;
    let mut d = String::new();
    for c in &g.contours {
        write!(d, "M{} {}", c[0][0], c[0][1]).unwrap();
        let mut i = 1;
        while i < c.len() {
            let p = c[i];
            if p[2] == 0. {
                write!(d, "L{} {}", p[0], p[1]).unwrap();
                i += 1
            } else {
                let q = c[(i + 1) % c.len()];
                write!(d, "Q{} {} {} {}", p[0], p[1], q[0], q[1]).unwrap();
                i += 2
            }
        }
        d.push('Z')
    }
    d
}
pub fn preview(f: &Face, s: &Params, reference: Option<&Face>, text: &str) -> Result<Value> {
    let mut out = serde_json::Map::new();
    let mut count = 0;
    for c in text.chars() {
        if out.contains_key(&c.to_string()) {
            continue;
        }
        ensure!(out.len() < 640, "单次最多预览 640 个不同字符");
        let val = if let Some(g) = f.glyph_index(c) {
            let gl = glyph(f, g, Some(c), s, reference)?;
            count += gl.contours.iter().map(Vec::len).sum::<usize>();
            ensure!(count < 500000, "预览过于复杂");
            json!(gl)
        } else {
            Value::Null
        };
        out.insert(c.to_string(), val);
    }
    Ok(Value::Object(out))
}
// 仅缓存基础轮廓。切换字体、集合面或可变轴时失效。
#[derive(Default)]
pub struct PreviewCache {
    key: Option<(String, u32, BTreeMap<String, f32>)>,
    data: HashMap<u16, Paths>,
    points: usize,
}
impl PreviewCache {
    pub fn encode(
        &mut self,
        source: (&str, u32),
        f: &Face,
        s: &Params,
        reference: Option<&Face>,
        text: &str,
    ) -> Result<Vec<u8>> {
        let key = (source.0.to_owned(), source.1, s.axes.clone());
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            self.data.clear();
            self.points = 0;
        }
        let mut out = BTreeMap::new();
        let mut total = 0;
        for c in text.chars() {
            if out.contains_key(&c) {
                continue;
            }
            ensure!(out.len() < 640, "单次最多预览 640 个不同字符");
            let glyph = if let Some(g) = f.glyph_index(c) {
                let cs = if let Some(paths) = self.data.get(&g.0) {
                    paths.clone()
                } else {
                    let paths = outlines(f, g)?;
                    let n = paths.iter().map(Vec::len).sum::<usize>();
                    if n < 32768 {
                        if self.points + n > 65536 || self.data.len() >= 1024 {
                            self.data.clear();
                            self.points = 0;
                        }
                        self.points += n;
                        self.data.insert(g.0, paths.clone());
                    }
                    paths
                };
                let gl = transform(f, g, Some(c), s, reference, cs)?;
                total += gl.contours.iter().map(Vec::len).sum::<usize>();
                ensure!(total < 500000, "预览过于复杂");
                Some(gl)
            } else {
                None
            };
            out.insert(c, glyph);
        }
        Ok(serde_json::to_vec(&out)?)
    }
}
mod variation;
