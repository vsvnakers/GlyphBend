//! 为当前设计生成 75% 至 125% 的字宽轴。每个元组包括四个幻影点。
use super::*;
fn word(b: &mut Vec<u8>, v: i32) {
    b.extend((v as u16).to_be_bytes())
}
fn long(b: &mut Vec<u8>, v: usize) {
    b.extend((v as u32).to_be_bytes())
}
pub struct Width {
    offsets: Vec<u8>,
    data: Vec<u8>,
}
impl Width {
    pub fn new() -> Self {
        Self {
            offsets: vec![],
            data: vec![],
        }
    }
    pub fn append(&mut self, g: &Glyph) -> Result<()> {
        long(&mut self.offsets, self.data.len());
        let mut x: Vec<i32> = g
            .contours
            .iter()
            .flatten()
            .map(|p| (p[0] * 0.25).round() as i32)
            .collect();
        x.extend([0, (g.advance as f32 * 0.25).round() as i32, 0, 0]);
        let len = x.len() * 2 + 2 * x.len().div_ceil(64);
        ensure!(
            len <= 65535 && x.iter().all(|v| v.abs() < 6554),
            "字宽轴超出范围"
        );
        word(&mut self.data, 0x8002);
        word(&mut self.data, 16);
        for sign in [-1, 1] {
            word(&mut self.data, len as i32);
            word(&mut self.data, 0x8000);
            word(&mut self.data, sign * 16384)
        }
        self.data.push(0);
        for sign in [-1, 1] {
            for run in x.chunks(64) {
                self.data.push(0x40 | (run.len() - 1) as u8);
                for v in run {
                    word(&mut self.data, v * sign)
                }
            }
            for run in x.chunks(64) {
                self.data.push(0x80 | (run.len() - 1) as u8)
            }
        }
        ensure!(self.data.len() < LIMIT, "可变字体过大");
        Ok(())
    }
    pub fn finish(mut self, n: u16) -> (Vec<u8>, Vec<u8>) {
        let mut f = vec![];
        for x in [1, 0, 16, 2, 1, 20, 3, 8] {
            word(&mut f, x)
        }
        f.extend(b"wdth");
        for x in [75, 100, 125] {
            long(&mut f, x << 16)
        }
        word(&mut f, 0);
        word(&mut f, 256);
        for (id, x) in [(257, 75), (2, 100), (258, 125)] {
            word(&mut f, id);
            word(&mut f, 0);
            long(&mut f, x << 16)
        }
        let mut g = vec![];
        long(&mut g, 65536);
        word(&mut g, 1);
        word(&mut g, 0);
        long(&mut self.offsets, self.data.len());
        let start = 20 + self.offsets.len();
        long(&mut g, start);
        word(&mut g, n as i32);
        word(&mut g, 1);
        long(&mut g, start);
        g.extend(self.offsets);
        g.extend(self.data);
        (f, g)
    }
}
