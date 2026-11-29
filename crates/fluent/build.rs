//! 把 app.manifest 写成 .res（RT_MANIFEST, ID 1）交给链接器 —— 纯 Rust 生成，不依赖 rc.exe / llvm-rc。
use std::{env, fs, path::PathBuf};
fn entry(buf: &mut Vec<u8>, ty: u16, id: u16, lang: u16, flags: u16, data: &[u8]) {
    buf.extend((data.len() as u32).to_le_bytes());
    buf.extend(32u32.to_le_bytes());
    buf.extend([0xFF, 0xFF]); buf.extend(ty.to_le_bytes());
    buf.extend([0xFF, 0xFF]); buf.extend(id.to_le_bytes());
    buf.extend(0u32.to_le_bytes());
    buf.extend(flags.to_le_bytes()); buf.extend(lang.to_le_bytes());
    buf.extend(0u32.to_le_bytes()); buf.extend(0u32.to_le_bytes());
    buf.extend(data);
    while buf.len() % 4 != 0 { buf.push(0); }
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let manifest = fs::read("app.manifest").expect("app.manifest");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("fluent-demo.res");
    let mut res = Vec::new();
    entry(&mut res, 0, 0, 0, 0, &[]);
    entry(&mut res, 24, 1, 0x0409, 0x1030, &manifest);
    fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bin=fluent-demo={}", out.display());
}
