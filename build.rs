fn main() {
    println!("cargo:rerun-if-changed=target/codec.pyz");
    println!("cargo:rerun-if-changed=tools/bridge.py");
    let dest = std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("codec.pyz");
    let source = std::path::Path::new("target/codec.pyz");
    if source.exists() {
        std::fs::copy(source, dest).unwrap();
    } else {
        std::fs::write(dest, []).unwrap();
    }
}
