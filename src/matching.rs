//! 用同一组字符的几何和墨色分布寻找候选字体，不读取外部网络。
use super::*;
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
        let mut sum = 0.;
        let mut found = 0;
        let mut missing = String::new();
        let s = Params::default();
        for (c, base) in &self.0 {
            if let Some(z) = features(f, *c, &s) {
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
