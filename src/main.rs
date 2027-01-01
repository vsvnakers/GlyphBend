#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod samples;
mod workspace;
use anyhow::{bail, ensure, Context, Result};
use glyphbend::*;
use samples::FONTS;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use ttf_parser::Face;
#[derive(Default)]
struct Fonts {
    entries: Vec<(String, Arc<Vec<u8>>)>,
    pinned: Vec<String>,
}
impl Fonts {
    fn insert(&mut self, id: &str, b: Vec<u8>) -> Result<()> {
        if let Some(i) = self.entries.iter().position(|x| x.0 == id) {
            let old = self.entries.remove(i);
            self.entries.push(old);
            return Ok(());
        }
        while self.entries.len() >= 12
            || self.entries.iter().map(|x| x.1.len()).sum::<usize>() + b.len() > 256 * 1024 * 1024
        {
            let i = self
                .entries
                .iter()
                .position(|x| !self.pinned.contains(&x.0))
                .context("当前工程字体占用较大，请先解除参考字体")?;
            self.entries.remove(i);
        }
        self.entries.push((id.to_owned(), Arc::new(b)));
        Ok(())
    }
}
struct App {
    prefix: String,
    host: String,
    files: Vec<PathBuf>,
    fonts: Mutex<Fonts>,
    workspace: Mutex<workspace::Workspace>,
    index: Mutex<Option<matching::Index>>,
    preview: Mutex<PreviewCache>,
    started: std::sync::atomic::AtomicBool,
    jobs: Mutex<std::collections::HashMap<String, Arc<AtomicUsize>>>,
    busy: AtomicUsize,
}
fn system() -> Vec<PathBuf> {
    let path =
        PathBuf::from(env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    let mut fonts: Vec<_> = fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| matches!(ext(p).as_str(), "ttf" | "otf" | "ttc"))
        .collect();
    if let Some(home) = env::var_os("USERPROFILE") {
        let folder = PathBuf::from(home).join("AppData/Local/Microsoft/Windows/Fonts");
        fonts.extend(
            fs::read_dir(folder)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| matches!(ext(p).as_str(), "ttf" | "otf" | "ttc")),
        );
    }
    fonts.sort_by_key(|p| p.file_name().unwrap().to_string_lossy().to_lowercase());
    fonts
}
fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
fn load(p: &Path) -> Result<Vec<u8>> {
    ensure!(fs::metadata(p)?.len() <= LIMIT as u64, "字体文件过大");
    decode(fs::read(p)?)
}
impl App {
    fn lookup(&self, id: &str) -> Result<Arc<Vec<u8>>> {
        let mut cache = self.fonts.lock().unwrap();
        let fonts = &mut cache.entries;
        let pos = fonts
            .iter()
            .position(|x| x.0 == id)
            .context("字体已从内存清理，请重新导入")?;
        let x = fonts.remove(pos);
        let b = x.1.clone();
        fonts.push(x);
        Ok(b)
    }
    fn store(&self, b: Vec<u8>, index: u32) -> Result<Value> {
        let info = describe(&b, index)?;
        let id = info["id"].as_str().unwrap();
        self.fonts.lock().unwrap().insert(id, b)?;
        Ok(info)
    }
    fn action(&self, path: &str, body: Vec<u8>) -> Result<(&'static str, Vec<u8>)> {
        let j = |v: Value| Ok(("application/json", v.to_string().into_bytes()));
        match path {
            "" => {
                return Ok((
                    "text/html; charset=utf-8",
                    include_bytes!(concat!(env!("OUT_DIR"), "/index.html")).to_vec(),
                ))
            }
            "studio.js" => {
                return Ok((
                    "text/javascript; charset=utf-8",
                    include_bytes!("../ui/studio.js").to_vec(),
                ))
            }
            "app.js" => {
                return Ok((
                    "text/javascript; charset=utf-8",
                    include_bytes!("../ui/app.js").to_vec(),
                ))
            }
            "style.css" => {
                return Ok((
                    "text/css; charset=utf-8",
                    include_bytes!("../ui/style.css").to_vec(),
                ))
            }
            "glyphbend.svg" => {
                return Ok((
                    "image/svg+xml",
                    include_bytes!("../assets/glyphbend.svg").to_vec(),
                ))
            }
            "glyphbend.ico" => {
                return Ok((
                    "image/x-icon",
                    include_bytes!("../assets/glyphbend.ico").to_vec(),
                ))
            }
            "ping" => return j(json!(true)),
            "fonts" => {
                self.started.store(true, Ordering::Release);
                return j(
                    json!({"sample":FONTS.iter().map(|a|a.0).collect::<Vec<_>>(),"system":self.files.iter().map(|p|p.file_name().unwrap().to_string_lossy()).collect::<Vec<_>>()}),
                );
            }
            "import" => return j(self.store(decode(body)?, 0)?),
            _ => (),
        }
        let v: Value = serde_json::from_slice(&body)?;
        let job = v["job"].as_str().unwrap_or("");
        ensure!(job.len() <= 80, "任务编号过长");
        if matches!(path, "progress" | "cancel") {
            ensure!(!job.is_empty(), "缺少任务编号");
            let jobs = self.jobs.lock().unwrap();
            if let Some(flag) = jobs.get(job) {
                if path == "cancel" {
                    flag.store(101, Ordering::Relaxed);
                }
                return j(json!(flag.load(Ordering::Relaxed)));
            }
            return j(json!(null));
        }
        if path == "workspace" {
            if v["op"] == "clearIndex" {
                *self.index.lock().unwrap() = None;
            }
            return j(self.workspace.lock().unwrap().handle(&v)?);
        }
        if path == "pin" {
            let mut cache = self.fonts.lock().unwrap();
            let ids: Vec<_> = ["id", "refId"]
                .iter()
                .filter_map(|key| v[*key].as_str().map(str::to_owned))
                .collect();
            ensure!(
                !ids.is_empty()
                    && ids
                        .iter()
                        .all(|id| cache.entries.iter().any(|e| &e.0 == id)),
                "来源字体已过期，请重新定位"
            );
            cache.pinned = ids;
            return j(json!(true));
        }
        if matches!(path, "sample" | "license" | "raw") {
            let a = FONTS
                .get(v["sample"].as_u64().context("Invalid font")? as usize)
                .context("Unknown sample")?;
            return match path {
                "license" => j(json!(a.2)),
                "raw" => Ok(("font/ttf", a.1.to_vec())),
                _ => j(self.store(a.1.to_vec(), 0)?),
            };
        }

        let idx = v["index"].as_u64().unwrap_or(0) as u32;
        if path == "system" {
            let p = self
                .files
                .get(v["file"].as_u64().context("文件编号无效")? as usize)
                .context("字体不存在")?;
            return j(self.store(load(p)?, idx)?);
        }
        let id = v["id"].as_str().context("请先导入字体")?;
        let b = self.lookup(id)?;
        if path == "face" {
            return j(describe(&b, idx)?);
        }
        let mut f = Face::parse(&b, idx)?;
        let settings: Params = serde_json::from_value(v["params"].clone())?;
        settings.apply(&mut f)?;
        let rb = v["refId"].as_str().map(|id| self.lookup(id)).transpose()?;
        let reference = rb
            .as_ref()
            .map(|a| Face::parse(a, v["refIndex"].as_u64().unwrap_or(0) as u32))
            .transpose()?;
        match path {
            "fit" => j(matching::fit(
                &f,
                reference.as_ref().context("需要参考字体")?,
                &settings,
                v["text"].as_str().unwrap_or_default(),
            )?),
            "match" => {
                let text = v["text"].as_str().unwrap_or_default();
                let target =
                    matching::Target::from_design(&f, &settings, text, reference.as_ref())?;
                let specimen: String = text
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .take(7)
                    .collect();
                let mut hits = Vec::new();
                let mut scanned = 0;
                let mut evaluate = |bytes: &[u8], key: Value| {
                    if bytes == b.as_slice() {
                        return;
                    }
                    if let Ok(face) = Face::parse(bytes, 0) {
                        scanned += 1;
                        if let Some((score, missing)) = target.score(&face) {
                            hits.push((
                                score,
                                json!({"key":key,"name":face_name(&face),"missing":missing}),
                            ))
                        }
                    }
                };
                for (i, (_, bytes, _)) in FONTS.iter().enumerate() {
                    evaluate(bytes, json!({"sample":i}))
                }
                if v["includeSystem"] == true {
                    let cache = self.workspace.lock().unwrap().index_path();
                    let mut state = self.index.lock().unwrap();
                    let index = state.get_or_insert_with(|| matching::Index::load(&cache));
                    let mut budget = 1024 * 1024 * 1024u64;
                    for (i, p) in self.files.iter().enumerate().take(600) {
                        if let Ok(meta) = p.metadata() {
                            if meta.len() > budget || meta.len() > LIMIT as u64 {
                                continue;
                            }
                            budget -= meta.len();
                            if let Some(entry) =
                                index.candidate(i, p, &meta, &target, (id, b.len()))
                            {
                                scanned += 1;
                                if let Some((score, missing)) = entry.score {
                                    hits.push((score,json!({"key":{"file":i},"name":entry.name,"missing":missing})))
                                }
                            }
                        }
                    }
                    let _ = index.flush(&cache);
                }
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (score, record) in hits.iter_mut().take(12) {
                    record["distance"] = json!(score);
                    let key = &record["key"];
                    let tmp;
                    let bytes = if let Some(i) = key["sample"].as_u64() {
                        FONTS[i as usize].1
                    } else {
                        let Some(i) = key["file"].as_u64() else {
                            continue;
                        };
                        let Ok(data) = load(&self.files[i as usize]) else {
                            continue;
                        };
                        tmp = data;
                        &tmp
                    };
                    if let Ok(candidate) = Face::parse(bytes, 0) {
                        let summary = preview(&candidate, &Params::default(), None, &specimen)?;
                        record["upm"] = json!(candidate.units_per_em());
                        record["glyphs"] = summary;
                    }
                }
                j(
                    json!({"count":target.count(),"scanned":scanned,"hits":hits.into_iter().take(12).map(|(_,v)|v).collect::<Vec<_>>()}),
                )
            }
            "spacing" => {
                let text = v["text"].as_str().context("缺少样本文字")?;
                ensure!(text.len() <= 4096, "文本过长");
                j(json!(Spacing::read(&f)?.sample(&f, &settings, text)))
            }
            "preview" => {
                let text = v["text"].as_str().context("文本不能为空")?;
                ensure!(text.len() < 16384, "文本过长");
                Ok((
                    "application/json",
                    self.preview.lock().unwrap().encode(
                        (id, idx),
                        &f,
                        &settings,
                        reference.as_ref(),
                        text,
                    )?,
                ))
            }
            "export" => {
                let name = v["name"].as_str().context("请填写名称")?;
                let flag = Arc::new(AtomicUsize::new(0));
                if !job.is_empty() {
                    let mut jobs = self.jobs.lock().unwrap();
                    ensure!(!jobs.contains_key(job), "任务已启动");
                    jobs.insert(job.into(), flag.clone());
                }
                let result = export_job(
                    &f,
                    &settings,
                    reference.as_ref(),
                    name,
                    v["format"].as_str().unwrap_or("ttf"),
                    v["style"].as_str().unwrap_or(""),
                    |n| flag.fetch_max(n, Ordering::Relaxed) > 100,
                );
                if !job.is_empty() {
                    self.jobs.lock().unwrap().remove(job);
                }
                ensure!(flag.load(Ordering::Relaxed) <= 100, "已取消导出");
                let bytes = result?;
                Ok(("application/octet-stream", bytes))
            }
            _ => bail!("未知操作"),
        }
    }
    fn respond(&self, stream: TcpStream) -> Result<()> {
        stream.set_nodelay(true)?;
        stream.set_nonblocking(false)?;
        let timeout = Some(Duration::from_secs(12));
        stream.set_read_timeout(timeout)?;
        stream.set_write_timeout(timeout)?;
        let mut input = BufReader::new(&stream);
        let mut output = std::io::BufWriter::with_capacity(65536, &stream);
        for request in 0..256 {
            let mut line = String::new();
            if input.by_ref().take(4096).read_line(&mut line)? == 0 {
                break;
            }
            let mut close = request == 255;
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("");
            let path = parts
                .next()
                .unwrap_or("")
                .strip_prefix(&self.prefix)
                .context("会话无效")?;
            ensure!(
                method == "POST"
                    || method == "GET"
                        && matches!(
                            path,
                            "" | "app.js"
                                | "studio.js"
                                | "style.css"
                                | "glyphbend.svg"
                                | "glyphbend.ico"
                        ),
                "请求无效"
            );
            let mut len = 0;
            let mut host = false;
            let mut origin = method == "GET";
            for _ in 0..60 {
                let mut h = String::new();
                input.by_ref().take(8192).read_line(&mut h)?;
                if h.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    match k.to_ascii_lowercase().as_str() {
                        "connection" => close |= v.trim().eq_ignore_ascii_case("close"),
                        "content-length" => len = v.trim().parse::<usize>()?,
                        "host" => host = v.trim() == self.host,
                        "origin" => origin = v.trim() == format!("http://{}", self.host),
                        _ => (),
                    }
                }
            }
            ensure!(
                host && origin
                    && len
                        <= if path == "import" {
                            LIMIT
                        } else {
                            4 * 1024 * 1024
                        },
                "非法来源或请求过大"
            );
            let mut body = vec![0; len];
            input.read_exact(&mut body)?;
            let (status, kind, out) = match self.action(path, body) {
                Ok((kind, b)) => ("200 OK", kind, b),
                Err(e) => (
                    "400 Bad Request",
                    "text/plain; charset=utf-8",
                    format!("{e:#}").into_bytes(),
                ),
            };
            let connection = if close { "close" } else { "keep-alive" };
            write!(output,"HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data: blob:; font-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'\r\nConnection: {connection}\r\n\r\n",out.len())?;
            output.write_all(&out)?;
            output.flush()?;
            if close {
                break;
            }
        }
        Ok(())
    }
}
fn launch(url: &str, fallback: bool) -> Result<()> {
    let profile = env::temp_dir().join(if fallback {
        "GlyphBend-Recovery"
    } else {
        "GlyphBend-Web"
    });
    let mut browsers = [
        "Microsoft/Edge/Application/msedge.exe",
        "Google/Chrome/Application/chrome.exe",
    ];
    if fallback {
        browsers.reverse()
    }
    for browser in browsers {
        for key in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
            if let Some(root) = env::var_os(key) {
                let path = PathBuf::from(&root).join(browser);
                if path.is_file() {
                    Command::new(path)
                        .args([
                            "--no-first-run",
                            "--no-default-browser-check",
                            "--disable-background-networking",
                            "--disable-sync",
                            "--window-size=1460,940",
                        ])
                        .arg(format!("--user-data-dir={}", profile.display()))
                        .arg(format!("--app={url}"))
                        .spawn()?;
                    return Ok(());
                }
            }
        }
    }
    bail!("未找到 Edge 或 Chrome，可用 --serve 启动后手动打开本地地址")
}
// 将自编译的 WinForms 宿主置于单独的随机目录，仅加载机器已安装的控件。
fn native_window(url: &str, check: bool) -> Result<()> {
    const HOST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Window.exe"));
    ensure!(!HOST.is_empty(), "当前构建不含原生窗口");
    let mut seed = [0; 16];
    getrandom::fill(&mut seed).map_err(|_| anyhow::anyhow!("无法创建窗口目录"))?;
    let folder = env::temp_dir().join(format!("gb-host-{}", fingerprint(&seed)));
    fs::create_dir(&folder)?;
    let path = folder.join("GlyphBend.Window.exe");
    let result = (|| {
        write_new(&path, HOST)?;
        let mut cmd = Command::new(&path);
        cmd.current_dir(&folder).arg(url);
        if check {
            cmd.arg("--check");
        }
        ensure!(cmd.status()?.success(), "WebView2 控件不可用或初始化超时");
        Ok(())
    })();
    let _ = fs::remove_file(path);
    let _ = fs::remove_dir(folder);
    result
}
fn serve(open: bool, native: bool, probe: bool) -> Result<()> {
    let server = TcpListener::bind("127.0.0.1:0")?;
    let mut random = [0u8; 24];
    getrandom::fill(&mut random).map_err(|_| anyhow::anyhow!("会话启动失败"))?;
    let app = Arc::new(App {
        prefix: format!("/{}/", &fingerprint(&random)[..40]),
        host: server.local_addr()?.to_string(),
        files: system(),
        fonts: Mutex::default(),
        index: Mutex::default(),
        preview: Mutex::default(),
        workspace: Mutex::new(workspace::Workspace::open()),
        started: false.into(),
        jobs: Mutex::default(),
        busy: AtomicUsize::new(0),
    });
    let url = format!("http://{}{}", app.host, app.prefix);
    println!("{}", url);
    std::io::stdout().flush()?;
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ok = Arc::new(std::sync::atomic::AtomicBool::new(false));
    if open {
        let wake = server.local_addr()?;
        let finished = done.clone();
        let success = ok.clone();
        let state = app.clone();
        thread::spawn(move || {
            if native || state.workspace.lock().unwrap().native() {
                let outcome = native_window(&url, probe);
                if probe || outcome.is_ok() {
                    success.store(outcome.is_ok(), Ordering::Release);
                    finished.store(true, Ordering::Release);
                    let _ = TcpStream::connect(wake);
                    return;
                }
                state.started.store(false, Ordering::Release);
            }
            if launch(&url, false).is_ok() {
                thread::sleep(Duration::from_secs(12));
            }
            // 初始页面连字体清单都没有请求时才进行一次兜底启动。
            if !state.started.load(Ordering::Acquire) {
                let _ = launch(&url, true);
            }
        });
    }
    // 用阻塞接收替代轮询，退出时由计时线程唤醒监听。
    let last = Arc::new(Mutex::new(Instant::now()));
    let idle = last.clone();
    let addr = server.local_addr()?;
    let state = app.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(15));
        if idle.lock().unwrap().elapsed().as_secs() > 240 && state.busy.load(Ordering::Relaxed) == 0
        {
            let _ = TcpStream::connect(addr);
            break;
        }
    });
    loop {
        match server.accept() {
            Ok((stream, _)) => {
                if done.load(Ordering::Acquire) {
                    break;
                }
                if last.lock().unwrap().elapsed().as_secs() > 240
                    && app.busy.load(Ordering::Relaxed) == 0
                {
                    break;
                }
                *last.lock().unwrap() = Instant::now();
                if app.busy.load(Ordering::Relaxed) >= 12 {
                    continue;
                }
                let a = app.clone();
                a.busy.fetch_add(1, Ordering::Relaxed);
                thread::spawn(move || {
                    if let Ok(Err(e)) = std::panic::catch_unwind(|| a.respond(stream)) {
                        eprintln!("{e}");
                    }
                    a.busy.fetch_sub(1, Ordering::Relaxed);
                });
            }
            Err(e) => return Err(e.into()),
        }
    }
    ensure!(!probe || ok.load(Ordering::Acquire), "原生窗口检查失败");
    Ok(())
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() {
        return serve(true, false, false);
    }
    let arg = |i: usize| args.get(i).map(|a| a.as_str()).context("缺少命令参数");
    match arg(0)? {
        "--version" | "-V" => {
            println!("GlyphBend {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "--serve" => serve(false, false, false),
        "--native" => serve(true, true, false),
        "--check-native" => serve(true, true, true),
        "inspect" => {
            let b = load(Path::new(arg(1)?))?;
            println!(
                "{}",
                describe(&b, args.get(2).map(|n| n.parse()).transpose()?.unwrap_or(0))?
            );
            Ok(())
        }
        "export" | "preview" => {
            let b = load(Path::new(arg(1)?))?;
            let doc: Value = serde_json::from_slice(&fs::read(arg(2)?)?)?;
            if let Some(id) = doc["source"]["id"].as_str() {
                ensure!(id == fingerprint(&b), "工程来源指纹不匹配")
            }
            let mut f = Face::parse(&b, doc["source"]["index"].as_u64().unwrap_or(0) as u32)?;
            let params: Params = serde_json::from_value(doc.get("params").unwrap_or(&doc).clone())?;
            params.apply(&mut f)?;
            let rb = args.get(4).map(|p| load(Path::new(p))).transpose()?;
            if params.mix > 0. {
                let data = rb.as_ref().context("请提供参考字体路径")?;
                if let Some(id) = doc["reference"]["id"].as_str() {
                    ensure!(id == fingerprint(data), "参考字体不匹配")
                }
            }
            let r = rb
                .as_ref()
                .map(|a| Face::parse(a, doc["reference"]["index"].as_u64().unwrap_or(0) as u32))
                .transpose()?;
            if arg(0)? == "preview" {
                println!("{}", preview(&f, &params, r.as_ref(), arg(3)?)?);
                return Ok(());
            }
            let path = Path::new(arg(3)?);
            let typ = if path.to_string_lossy().to_lowercase().ends_with(".vf.ttf") {
                "variable".into()
            } else {
                ext(path)
            };
            let data = export(
                &f,
                &params,
                r.as_ref(),
                doc["name"].as_str().unwrap_or("GlyphBend Custom"),
                &typ,
                || false,
            )?;
            write_new(path, &data)?;
            println!("{} bytes", data.len());
            Ok(())
        }
        _ => {
            println!("GlyphBend | --serve | inspect FONT [INDEX] | preview FONT PROJECT TEXT [REFERENCE] | export FONT PROJECT OUTPUT.ttf|.woff|.vf.ttf|.woff2|.otf [REFERENCE]");
            Ok(())
        }
    }
}
fn main() {
    #[cfg(windows)]
    if env::args().len() > 1 {
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        unsafe {
            AttachConsole(u32::MAX);
        }
    }
    if let Err(e) = run() {
        eprintln!("{e:#}");
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protect_source_and_reference_under_cache_pressure() {
        let mut cache = Fonts::default();
        cache.insert("source", vec![1]).unwrap();
        cache.insert("ref", vec![2]).unwrap();
        cache.pinned = vec!["source".into(), "ref".into()];
        for i in 0..40 {
            cache.insert(&i.to_string(), vec![0]).unwrap();
        }
        assert_eq!(cache.entries.len(), 12);
        for id in &cache.pinned {
            assert!(cache.entries.iter().any(|x| &x.0 == id));
        }
    }
}
