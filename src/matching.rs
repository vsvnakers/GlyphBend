//! 用同一组字符的几何和墨色分布寻找候选字体，不读取外部网络。
use super::*;
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Features([f32; 11]);
fn features(f: &Face, c: char, s: &Params) -> Option<Features> {
    let g = glyph(f, f.glyph_index(c)?, Some(c), s, None).ok()?;
    measure(f, &g)
}
fn measure(f: &Face, g: &Glyph) -> Option<Features> {
    let u = f.units_per_em() as f32;
    let [xmin, ymin, xmax, ymax] = g.bounds.map(f32::from);
    let w = xmax - xmin;
    let h = ymax - ymin;
    if w * h < 1. {
        return None;
    }
    let mut bins = [0.; 11];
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
            // 竖向边缘的有符号斜度。相反的轮廓走向不改变该指标。
            bins[10] += dx * dy / len.max(1.);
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
    bins[10] /= total.max(1.);
    bins[9] = (signed.abs() / (w * h * 2.)).min(1.);
    Some(Features(bins))
}
pub struct Target(Vec<(char, Features)>);
impl Target {
    pub fn new(f: &Face, s: &Params, text: &str) -> Result<Self> {
        Self::from_design(f, s, text, None)
    }
    pub fn from_design(f: &Face, s: &Params, text: &str, reference: Option<&Face>) -> Result<Self> {
        ensure!(text.len() <= 4096, "匹配样本文字过长");
        let mut v = vec![];
        for c in text.chars().filter(|c| !c.is_whitespace()) {
            if v.iter().any(|(ch, _)| *ch == c) {
                continue;
            }
            let feature = f
                .glyph_index(c)
                .and_then(|id| glyph(f, id, Some(c), s, reference).ok())
                .and_then(|g| measure(f, &g));
            if let Some(feat) = feature {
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
                let weights = [1., 1., 1., 0.7, 0.35, 0.35, 0.4, 0.5, 0.5, 1.2, 1.8];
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
#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    stamp: (u64, SystemTime),
    name: String,
    id: Option<String>,
    values: HashMap<char, Option<Features>>,
}
// 每个文件只保留少量特征。字库文件变化时更新，缺字也缓存。
#[derive(Default)]
pub struct Index(HashMap<usize, Entry>, bool);
pub struct Candidate {
    pub name: String,
    pub score: Option<(f32, String)>,
}
impl Index {
    pub fn load(path: &Path) -> Self {
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            if meta.is_file() && meta.len() <= 24 * 1024 * 1024 {
                if let Some(entries) = std::fs::read(path)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                {
                    return Self(entries, false);
                }
            }
        }
        Self::default()
    }
    pub fn flush(&mut self, path: &Path) -> Result<()> {
        if !self.1 {
            return Ok(());
        }
        std::fs::create_dir_all(path.parent().context("缓存路径无效")?)?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let bytes = serde_json::to_vec(&self.0)?;
        ensure!(bytes.len() <= 24 * 1024 * 1024, "特征索引超过容量");
        write_new(&temp, &bytes)?;
        if let Err(e) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(temp);
            return Err(e.into());
        }
        self.1 = false;
        Ok(())
    }
    pub fn candidate(
        &mut self,
        i: usize,
        path: &Path,
        meta: &std::fs::Metadata,
        target: &Target,
        source: (&str, usize),
    ) -> Option<Candidate> {
        let key = fingerprint(path.as_os_str().as_encoded_bytes());
        let stamp = (meta.len(), meta.modified().ok()?);
        let same_size = stamp.0 == source.1 as u64;
        let refresh = self.0.get(&i).is_none_or(|e| {
            e.path != key
                || e.stamp != stamp
                || (same_size && e.id.is_none())
                || target.0.iter().any(|(c, _)| !e.values.contains_key(c))
        });
        if refresh {
            let bytes = std::fs::read(path).ok()?;
            let f = Face::parse(&bytes, 0).ok()?;
            self.1 = true;
            let e = self.0.entry(i).or_insert_with(|| Entry {
                path: key.clone(),
                stamp,
                name: face_name(&f),
                id: None,
                values: HashMap::new(),
            });
            if e.path != key || e.stamp != stamp {
                e.path = key;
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

// 用横纵截线估计较细的笔画。自动减重为细线保留余量，避免几何误差下降却断笔。
fn thin_limit(paths: &Paths, em: f32) -> f32 {
    let mut spans = vec![];
    let mut xs = vec![];
    for axis in 0..2 {
        let other = 1 - axis;
        for line in 1..=16 {
            xs.clear();
            let height = em * (line as f32 - 0.47) / 16.;
            for path in paths {
                for (a, b) in path.iter().zip(path.iter().cycle().skip(1)) {
                    if (a[axis] > height) != (b[axis] > height) {
                        xs.push(
                            a[other]
                                + (b[other] - a[other]) * (height - a[axis]) / (b[axis] - a[axis]),
                        );
                    }
                }
            }
            xs.sort_unstable_by(f32::total_cmp);
            for x in xs.chunks_exact(2) {
                let width = (x[1] - x[0]) * 1000. / em;
                if width >= 4. {
                    spans.push(width);
                }
            }
        }
    }
    spans.sort_unstable_by(f32::total_cmp);
    spans
        .get(spans.len() / 10)
        .map_or(12., |x| (x * 0.5).floor().clamp(2., 35.))
}

// 使用当前工程的真实几何变换拟合参考字体。只搜索用户可调整的范围，不改节点和可变轴。
pub fn fit(f: &Face, r: &Face, current: &Params, text: &str) -> Result<Value> {
    ensure!(text.len() <= 4096, "拟合样本文字过长");
    let mut chars = String::new();
    let mut samples = vec![];
    let mut missing = String::new();
    let base = Params::default();
    let mut used = std::collections::HashSet::new();
    let mut count = 0;
    let han = text.chars().any(|c| ('一'..='鿿').contains(&c));
    let extra = if han {
        "永字山水日天地中人大小HOMWnaoeig023"
    } else {
        "HOMWnaoeig023永字山水日天地中"
    };
    let input_len = text.chars().count();
    for (i, c) in text.chars().chain(extra.chars()).enumerate() {
        if i == input_len && samples.len() >= 6 {
            break;
        }
        if c.is_whitespace() || !used.insert(c) {
            continue;
        }
        let Some(gid) = f.glyph_index(c) else {
            if text.contains(c) {
                missing.push(c)
            }
            continue;
        };
        let Some(target) = features(r, c, &base) else {
            if text.contains(c) {
                missing.push(c)
            }
            continue;
        };
        let paths = outlines(f, gid)?;
        if paths.is_empty() {
            continue;
        }
        count += paths.iter().map(Vec::len).sum::<usize>();
        if count > 24000 {
            break;
        }
        chars.push(c);
        samples.push((c, gid, paths, target));
        if samples.len() >= 18 {
            break;
        }
    }
    ensure!(
        samples.len() >= 3,
        "共同可比较的字形不足三个，请换一组文字或参考字体"
    );
    let thin = samples
        .iter()
        .map(|(_, _, paths, _)| thin_limit(paths, f.units_per_em() as f32))
        .fold(35., f32::min);
    let mut s = current.clone();
    let evaluate = |p: &Params| -> f32 {
        let mut score = 0.;
        for (c, id, paths, goal) in &samples {
            let Some(actual) = transform(f, *id, Some(*c), p, Some(r), paths.clone())
                .ok()
                .and_then(|g| measure(f, &g))
            else {
                return f32::INFINITY;
            };
            for (i, k) in [2., 1.6, 1.6, 0.3, 0.15, 0.15, 0.1, 0.1, 0.1, 1.6, 3.2]
                .iter()
                .enumerate()
            {
                let d = (actual.0[i] - goal.0[i]).abs();
                score += k * if d > 0.2 { 0.4 * d - 0.04 } else { d * d };
            }
        }
        (score / samples.len() as f32).sqrt()
    };
    let before = evaluate(&s);
    ensure!(before.is_finite(), "当前设计无法测量");
    let mut best = before;
    // 从粗到细交替搜索字宽和前进宽度，保留误差最小的参数。
    let mut grid = [s.width, s.height, s.weight, s.slant, s.tracking];
    let set = |p: &mut Params, v: [f32; 5]| {
        [p.width, p.height, p.weight, p.slant, p.tracking] = v;
    };
    let ranges = [
        (50., 160.),
        (60., 150.),
        ((-thin).min(s.weight), 70.),
        (-24., 24.),
        (-100., 240.),
    ];
    for step in [12., 6., 3., 1., 1.] {
        for i in [3, 2, 0, 1, 4] {
            let start = grid;
            for dir in [-2., -1., 1., 2.] {
                let mut v = start;
                v[i] = (v[i] + dir * step * [1., 1., 1., 0.5, 3.][i])
                    .clamp(ranges[i].0, ranges[i].1)
                    .round();
                if v[i] == start[i] {
                    continue;
                }
                // 变化字宽时同步搜索字距补偿，避免前进宽度主导拟合。
                if i == 0 {
                    let mut paired = v;
                    let mean = samples
                        .iter()
                        .map(|(_, id, ..)| {
                            f.glyph_hor_advance(*id).unwrap_or(0) as f32 / f.units_per_em() as f32
                        })
                        .sum::<f32>()
                        / samples.len() as f32;
                    paired[4] = (start[4] + (start[0] - v[0]) * 10. * mean)
                        .round()
                        .clamp(-100., 240.);
                    set(&mut s, paired);
                    let score = evaluate(&s);
                    if score + 1e-6 < best {
                        best = score;
                        grid = paired;
                    }
                }
                set(&mut s, v);
                let score = evaluate(&s);
                if score + 1e-6 < best {
                    best = score;
                    grid = v;
                }
            }
        }
    }
    let [width, height, weight, slant, tracking] = grid;
    Ok(
        json!({"values":{"width":width,"height":height,"weight":weight,"slant":slant,"tracking":tracking},
 "thinLimit":thin,"before":before,"after":best,"chars":chars,"missing":missing,"count":samples.len(),
 "shared":samples.iter().filter(|(c,..)|text.contains(*c)).count()}),
    )
}
