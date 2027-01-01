use super::*;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
const ARCHIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/codec.pyz"));
pub fn convert(mode: &str, data: &[u8]) -> Result<Vec<u8>> {
    convert_job(mode, data, || false)
}
pub fn convert_job(mode: &str, data: &[u8], cancel: impl Fn() -> bool) -> Result<Vec<u8>> {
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
        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        // 转换时同时排空两个管道，并只终止当前任务启动的子进程。
        let (status, bytes, errors, input) = std::thread::scope(|scope| -> Result<_> {
            let input = scope.spawn(move || stdin.write_all(data));
            let output = scope.spawn(move || {
                let mut v = Vec::new();
                stdout.take(LIMIT as u64 + 1).read_to_end(&mut v).map(|_| v)
            });
            let errors = scope.spawn(move || {
                let mut v = Vec::new();
                stderr.take(65536).read_to_end(&mut v).map(|_| v)
            });
            let status = loop {
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                if cancel() {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!("已取消导出")
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            };
            Ok((
                status,
                output.join().unwrap()?,
                errors.join().unwrap()?,
                input.join().unwrap(),
            ))
        })?;
        if !status.success() {
            let detail = String::from_utf8_lossy(&errors);
            bail!(
                "格式转换失败。请检查 Python、FontTools 和 Brotli 支持。{}",
                detail.lines().last().unwrap_or("")
            )
        }
        input?;
        ensure!(bytes.len() <= LIMIT && bytes.len() >= 12, "转换结果无效");
        Ok(bytes)
    })();
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(folder);
    result
}
