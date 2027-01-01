//! 用同一组字符的几何和墨色分布寻找候选字体，不读取外部网络。
use super::*;
#[derive(Clone, Copy)]
struct Features([f32; 10]);
fn features(f: &Face, c: char, s: &Params) -> Option<Features> {
    let g = glyph(f, f.glyph_index(c)?, Some(c), s, None).ok()?;
    let u = f.units_per_em() as f32;
    let [xmin, ymin, xmax, ymax] = g.bounds.map(f32::from);
    let w = xmax - xmin;
    let h = ymax - ymin;
    if w * h < 1. {
        return None;
    }
    let mut bins = [0.; 10];
    bins[0] = g.advance as f32 / u;
    bins[1] = w / u;
    bins[2] = h / u;
    bins[3] = (ymax + ymin) / (2. * u);
    let mut signed = 0.;
    let mut total = 0.;
    for path in &g.contours {
        for (p, q) in path.iter().zip(path.iter().cycle().skip(1)) {
            signed += p[0] * q[1] - p[1] * q[0];
            let dx = q[0] - p[0];
            let dy = q[1] - p[1];
            let len = dx.hypot(dy);
            total += len;
            bins[4] += dx.abs();
            bins[5] += dy.abs();
            if p[2] > 0. {
                bins[6] += len
            }
            if (p[1] + q[1]) * 0.5 < ymin + h * 0.33 {
                bins[7] += len
            }
            if (p[0] + q[0]) * 0.5 < xmin + w * 0.33 {
                bins[8] += len
            }
        }
    }
    for v in &mut bins[4..=8] {
        *v /= total.max(1.)
    }
    bins[9] = (signed.abs() / (w * h * 2.)).min(1.);
    Some(Features(bins))
}
pub struct Target(Vec<(char, Features)>);
impl Target {
    pub fn new(f: &Face, s: &Params, text: &str) -> Result<Self> {
        let mut v = vec![];
        for c in text.chars().filter(|c| !c.is_whitespace()) {
            if v.iter().any(|(ch, _)| *ch == c) {
                continue;
            }
            if let Some(feat) = features(f, c, s) {
                v.push((c, feat))
            }
            if v.len() == 12 {
                break;
            }
        }
        ensure!(!v.is_empty(), "预览文本中没有可比较的字形");
        Ok(Self(v))
    }
    pub fn count(&self) -> usize {
        self.0.len()
    }
    pub fn score(&self, f: &Face) -> Option<(f32, String)> {
        self.score_with(|c| features(f, c, &Params::default()))
    }
    fn score_with(
        &self,
        mut lookup: impl FnMut(char) -> Option<Features>,
    ) -> Option<(f32, String)> {
        let mut sum = 0.;
        let mut found = 0;
        let mut missing = String::new();
        for (c, base) in &self.0 {
            if let Some(z) = lookup(*c) {
                let weights = [1., 1., 1., 0.7, 0.35, 0.35, 0.4, 0.5, 0.5, 1.2];
                for (i, &w) in weights.iter().enumerate() {
                    sum += w * (z.0[i] - base.0[i]).powi(2)
                }
                found += 1;
            } else {
                missing.push(*c)
            }
        }
        if found * 2 < self.count() {
            return None;
        }
        Some((
            (sum / found as f32).sqrt() + 0.8 * (1. - found as f32 / self.count() as f32),
            missing,
        ))
    }
}
use std::{path::Path, time::SystemTime};
struct Entry {
    stamp: (u64, SystemTime),
    name: String,
    id: Option<String>,
    values: HashMap<char, Option<Features>>,
}
// 每个文件只保留少量特征。字库文件变化时更新，缺字也缓存。
#[derive(Default)]
pub struct Index(HashMap<usize, Entry>);
pub struct Candidate {
    pub name: String,
    pub score: Option<(f32, String)>,
}
impl Index {
    pub fn candidate(
        &mut self,
        i: usize,
        path: &Path,
        meta: &std::fs::Metadata,
        target: &Target,
        source: (&str, usize),
    ) -> Option<Candidate> {
        let stamp = (meta.len(), meta.modified().ok()?);
        let same_size = stamp.0 == source.1 as u64;
        let refresh = self.0.get(&i).is_none_or(|e| {
            e.stamp != stamp
                || (same_size && e.id.is_none())
                || target.0.iter().any(|(c, _)| !e.values.contains_key(c))
        });
        if refresh {
            let bytes = std::fs::read(path).ok()?;
            let f = Face::parse(&bytes, 0).ok()?;
            let e = self.0.entry(i).or_insert_with(|| Entry {
                stamp,
                name: face_name(&f),
                id: None,
                values: HashMap::new(),
            });
            if e.stamp != stamp {
                e.stamp = stamp;
                e.name = face_name(&f);
                e.values.clear();
                e.id = None;
            }
            if same_size && e.id.is_none() {
                e.id = Some(fingerprint(&bytes));
            }
            if e.values.len() + target.count() > 96 {
                e.values.clear()
            }
            let s = Params::default();
            for &(c, _) in &target.0 {
                e.values.entry(c).or_insert_with(|| features(&f, c, &s));
            }
        }
        let e = self.0.get(&i)?;
        if e.id.as_deref() == Some(source.0) {
            return None;
        }
        Some(Candidate {
            name: e.name.clone(),
            score: target.score_with(|c| e.values[&c]),
        })
    }
}
