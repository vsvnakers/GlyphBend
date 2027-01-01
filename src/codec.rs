use super::*;
use std::io::Write;
use std::process::{Command, Stdio};
const ARCHIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/codec.pyz"));
pub fn convert(mode: &str, data: &[u8]) -> Result<Vec<u8>> {
    let mut key = [0; 16];
    getrandom::fill(&mut key).map_err(|_| anyhow::anyhow!("无法创建临时目录"))?;
    let folder = std::env::temp_dir().join(format!("gb-{}", fingerprint(&key)));
    std::fs::create_dir(&folder)?;
    let path = folder.join(if ARCHIVE.is_empty() {
        "codec.py"
    } else {
        "codec.pyz"
    });
    let result = (|| {
        write_new(
            &path,
            if ARCHIVE.is_empty() {
                include_bytes!("../tools/bridge.py")
            } else {
                ARCHIVE
            },
        )?;
        let mut command = Command::new(if cfg!(windows) {
            "python.exe"
        } else {
            "python3"
        });
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        command
            .current_dir(&folder)
            .args(["-I", "-B"])
            .arg(&path)
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().context("扩展格式需本地 Python 3")?;
        let input = child.stdin.take().unwrap().write_all(data);
        let out = child.wait_with_output()?;
        if !out.status.success() {
            let detail = String::from_utf8_lossy(&out.stderr);
            bail!(
                "格式转换失败。请检查 Python、FontTools 和 Brotli 支持。{}",
                detail.lines().last().unwrap_or("")
            )
        }
        input?;
        ensure!(
            out.stdout.len() <= LIMIT && out.stdout.len() >= 12,
            "转换结果无效"
        );
        Ok(out.stdout)
    })();
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(folder);
    result
}
