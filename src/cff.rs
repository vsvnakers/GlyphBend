//! 静态 CFF1 写出。将二次曲线提升为三次曲线，避免大字库逐点跨进程转换。
use super::*;
fn index(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut b = (entries.len() as u16).to_be_bytes().to_vec();
    if entries.is_empty() {
        return b;
    }
    b.push(4);
    let mut pos = 1u32;
    b.extend(pos.to_be_bytes());
    for e in entries {
        pos += e.len() as u32;
        b.extend(pos.to_be_bytes())
    }
    for e in entries {
        b.extend(e)
    }
    b
}
fn number(out: &mut Vec<u8>, a: i32) -> Result<()> {
    match a {
        -107..=107 => out.push((a + 139) as u8),
        108..=1131 => {
            out.push((247 + (a - 108) / 256) as u8);
            out.push((a - 108) as u8)
        }
        -1131..=-108 => {
            out.push((251 + (-a - 108) / 256) as u8);
            out.push((-a - 108) as u8)
        }
        _ => {
            out.push(28);
            out.extend(i16::try_from(a).context("CFF 坐标差分超限")?.to_be_bytes())
        }
    }
    Ok(())
}
fn delta(out: &mut Vec<u8>, last: &mut [i32; 2], point: Point) -> Result<()> {
    for i in 0..2 {
        let a = point[i].round() as i32;
        number(out, a - last[i])?;
        last[i] = a
    }
    Ok(())
}
pub fn encode(g: &Glyph) -> Result<Vec<u8>> {
    let mut b = Vec::new();
    number(&mut b, g.advance)?;
    let mut last = [0, 0];
    for c in &g.contours {
        delta(&mut b, &mut last, c[0])?;
        b.push(21);
        let mut i = 1;
        while i < c.len() {
            let p = c[i];
            if p[2] == 0. {
                delta(&mut b, &mut last, p)?;
                b.push(5);
                i += 1
            } else {
                let end = c[(i + 1) % c.len()];
                let ctrl = |a: Point| [(a[0] + p[0] * 2.) / 3., (a[1] + p[1] * 2.) / 3., 0.];
                delta(&mut b, &mut last, ctrl(c[i - 1]))?;
                delta(&mut b, &mut last, ctrl(end))?;
                delta(&mut b, &mut last, end)?;
                b.push(8);
                i += 2
            }
        }
    }
    b.push(14);
    Ok(b)
}
fn dict_number(b: &mut Vec<u8>, a: usize) {
    b.push(29);
    b.extend((a as u32).to_be_bytes())
}
fn scale(b: &mut Vec<u8>, upm: u16) {
    b.push(30);
    let mut digits = vec![0, 10];
    digits.extend(
        format!("{:.13}", 1. / upm as f64)[2..]
            .bytes()
            .map(|v| v - b'0'),
    );
    digits.push(15);
    for pair in digits.chunks_exact(2) {
        b.push((pair[0] << 4) + pair[1])
    }
}
pub fn pack(programs: Vec<Vec<u8>>, name: &str, upm: u16, bounds: [i32; 4]) -> Result<Vec<u8>> {
    ensure!(programs.len() <= 65145, "CFF 名称数量超限");
    let mut out = vec![1, 0, 4, 4];
    out.extend(index(&[name.as_bytes().to_vec()]));
    let labels: Vec<Vec<u8>> = (1..programs.len())
        .map(|i| format!("g{i}").into_bytes())
        .collect();
    let pool = index(&labels);
    let progs = index(&programs);
    let mut charset = vec![0];
    for i in 0..labels.len() {
        charset.extend(((391 + i) as u16).to_be_bytes())
    }
    let top = |offset: usize| -> Result<Vec<u8>> {
        let mut b = Vec::new();
        for v in bounds {
            number(&mut b, v)?
        }
        b.push(5);
        if upm != 1000 {
            scale(&mut b, upm);
            b.extend([139, 139]);
            scale(&mut b, upm);
            b.extend([139, 139, 12, 7])
        }
        dict_number(&mut b, offset);
        b.push(15);
        dict_number(&mut b, offset + charset.len());
        b.push(17);
        b.push(139);
        dict_number(&mut b, offset + charset.len() + progs.len());
        b.push(18);
        Ok(index(&[b]))
    };
    let start = out.len() + top(0)?.len() + pool.len() + 2;
    out.extend(top(start)?);
    out.extend(pool);
    out.extend([0, 0]);
    out.extend(charset);
    out.extend(progs);
    Ok(out)
}
