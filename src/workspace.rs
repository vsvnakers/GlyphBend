//! 每个工作标签页有独立草稿。只接受固定种类和随机编号，不接收文件路径。
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{env, fs, io::Write, path::PathBuf};

pub struct Workspace(PathBuf);
impl Workspace {
    pub fn open() -> Self {
        Self(
            env::var_os("GLYPHBEND_DATA_DIR")
                .map(PathBuf::from)
                .or_else(|| env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("GlyphBend")))
                .unwrap_or_else(|| env::temp_dir().join("GlyphBend-Local")),
        )
    }
    fn entries(&self, kind: &str) -> Result<Vec<PathBuf>> {
        let mut files = vec![];
        for e in fs::read_dir(&self.0)?.flatten() {
            let name = e.file_name();
            let Some(key) = name
                .to_str()
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.strip_prefix(kind))
            else {
                continue;
            };
            if key.len() == 32
                && key.bytes().all(|c| c.is_ascii_hexdigit())
                && e.file_type()?.is_file()
            {
                files.push(e.path())
            }
        }
        files.sort_by_cached_key(|p| {
            std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok())
        });
        Ok(files)
    }
    fn read(&self, path: &std::path::Path) -> Result<Value> {
        ensure!(
            fs::symlink_metadata(path)?.is_file() && path.metadata()?.len() <= 4 * 1024 * 1024,
            "记录过大或无效"
        );
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }
    fn write(&self, path: &std::path::Path, data: &Value) -> Result<()> {
        let bytes = serde_json::to_vec(data)?;
        ensure!(bytes.len() <= 4 * 1024 * 1024, "工程过大，请手动另存");
        let mut rand = [0; 12];
        getrandom::fill(&mut rand).map_err(|_| anyhow::anyhow!("无法生成临时文件名"))?;
        let tmp = path.with_extension(glyphbend::fingerprint(&rand));
        let mut f = fs::File::create_new(&tmp)?;
        let result = (|| -> Result<()> {
            f.write_all(&bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    pub fn handle(&self, v: &Value) -> Result<Value> {
        fs::create_dir_all(&self.0)?;
        let prefs = self.0.join("preferences.json");
        let op = v["op"].as_str().unwrap_or("");
        match op {
            "list" => {
                let mut items = vec![];
                for kind in ["draft", "recent"] {
                    for p in self.entries(kind)? {
                        if let Ok(doc) = self.read(&p) {
                            let time = p
                                .metadata()?
                                .modified()?
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_millis();
                            items.push(json!({"key":p.file_stem().unwrap().to_string_lossy(),"name":doc["name"],"family":doc["source"]["name"],"time":time}))
                        }
                    }
                }
                return Ok(json!({"items":items,"prefs":self.read(&prefs).unwrap_or(json!({}))}));
            }
            "prefs" => {
                ensure!(
                    v["data"].is_object() && v["data"].to_string().len() < 8192,
                    "设置无效"
                );
                self.write(&prefs, &v["data"])?;
                return Ok(json!(true));
            }
            _ => (),
        }
        let key = v["key"].as_str().context("缺少记录编号")?;
        let kind = if key.starts_with("draft") {
            "draft"
        } else {
            "recent"
        };
        let id = key.strip_prefix(kind).context("记录类型无效")?;
        ensure!(
            id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "记录编号无效"
        );
        let path = self.0.join(format!("{key}.json"));
        match op {
            "read" => return self.read(&path),
            "delete" => match fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => (),
            },
            "save" => {
                let doc = &v["data"];
                ensure!(
                    doc["version"] == 1
                        && doc["params"].is_object()
                        && doc["source"]["id"].is_string()
                        && doc["text"].is_string(),
                    "工程结构不完整"
                );
                self.write(&path, doc)?;
                // 只轮换已保存的快照。未保存草稿由用户自行删除。
                if kind == "recent" {
                    for p in self.entries(kind)?.into_iter().skip(10) {
                        let _ = fs::remove_file(p);
                    }
                }
            }
            _ => anyhow::bail!("未知工程操作"),
        }
        Ok(json!(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recover_after_restart_and_reject_paths() {
        let dir = env::temp_dir().join(format!(
            "gb-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let w = Workspace(dir.clone());
        let doc = json!({"version":1,"source":{"id":"test"},"name":"草稿","params":{},"text":"字"});
        let key = "draft00000000000000000000000000000001";
        w.handle(&json!({"op":"save","key":key,"data":doc}))
            .unwrap();
        assert!(w.handle(&json!({"op":"save","key":key,"data":{}})).is_err());
        for i in 1..=12 {
            w.handle(&json!({"op":"save","key":format!("recent{i:032x}"),"data":doc}))
                .unwrap();
        }
        let w = Workspace(dir.clone());
        assert_eq!(
            w.handle(&json!({"op":"list"})).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            11
        );
        assert_eq!(w.handle(&json!({"op":"read","key":key})).unwrap(), doc);
        assert!(w
            .handle(&json!({"op":"delete","key":"draft../oops"}))
            .is_err());
        w.handle(&json!({"op":"delete","key":key})).unwrap();
        assert!(w.handle(&json!({"op":"read","key":key})).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
