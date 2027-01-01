use std::path::PathBuf;
use std::process::Command;

// 普通 PowerShell 可能没有加载 VS 开发环境，优先使用指定的资源编译器。
fn resource_compiler() -> PathBuf {
    if let Some(rc) = std::env::var_os("RC") {
        return rc.into();
    }
    if let Some(paths) = std::env::var_os("PATH") {
        if let Some(rc) = std::env::split_paths(&paths)
            .map(|dir| dir.join("rc.exe"))
            .find(|path| path.is_file())
        {
            return rc;
        }
    }
    let root = std::env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("ProgramFiles(x86)").expect("Windows SDK not found"))
                .join("Windows Kits/10")
        });
    std::fs::read_dir(root.join("bin"))
        .expect("Windows SDK not found. Set RC to the path of rc.exe")
        .flatten()
        .map(|v| v.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .expect("Set RC to the path of rc.exe")
}

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=ui/index.html");
    let html = std::fs::read_to_string("ui/index.html").unwrap();
    std::fs::write(
        out.join("index.html"),
        html.replace("{{VERSION}}", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc") {
        println!("cargo:rerun-if-env-changed=RC");
        println!("cargo:rerun-if-env-changed=WindowsSdkDir");
        println!("cargo:rerun-if-changed=assets/glyphbend.ico");
        println!("cargo:rerun-if-changed=assets/glyphbend.rc");
        let res = out.join("glyphbend.res");
        let status = Command::new(resource_compiler())
            .args([
                "/nologo",
                "/d",
                concat!("GB_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
                "/d",
                concat!("GB_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
                "/d",
                concat!("GB_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
                "/fo",
            ])
            .arg(&res)
            .arg("assets/glyphbend.rc")
            .status()
            .expect("Cannot launch rc.exe");
        assert!(status.success(), "Cannot compile the GlyphBend icon");
        println!("cargo:rustc-link-arg-bin=GlyphBend={}", res.display());
    }

    // 原生窗口是可选项，缺少 .NET 编译器时仍能使用独立浏览器。
    println!("cargo:rerun-if-changed=tools/Window.cs");
    let window = out.join("Window.exe");
    let compiler = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default())
        .join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe");
    if compiler.is_file() && std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc") {
        let status = Command::new(compiler)
            .args([
                "/nologo",
                "/target:winexe",
                "/platform:x64",
                "/codepage:65001",
                r"/win32icon:assets\glyphbend.ico",
            ])
            .arg(format!("/out:{}", window.display()))
            .arg(r"tools\Window.cs")
            .status()
            .unwrap();
        assert!(status.success(), "Cannot compile native WebView2 host");
    } else {
        std::fs::write(window, []).unwrap();
    }
    println!("cargo:rerun-if-changed=target/codec.pyz");
    println!("cargo:rerun-if-changed=tools/bridge.py");
    let dest = out.join("codec.pyz");
    let source = std::path::Path::new("target/codec.pyz");
    if source.exists() {
        std::fs::copy(source, dest).unwrap();
    } else {
        std::fs::write(dest, []).unwrap();
    }
}
