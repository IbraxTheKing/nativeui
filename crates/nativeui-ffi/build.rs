//! Nom sous lequel les programmes retrouvent la bibliothèque : il porte la
//! version majeure de l'ABI, pas celle de NativeUI.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // À changer avec `NUI_ABI_VERSION_MAJOR` (vérifié par `tests/entete.rs`).
    const ABI: u32 = 0;
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libnativeui_c.so.{ABI}"),
        Ok("macos") => println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libnativeui_c.{ABI}.dylib"),
        _ => {}
    }
}
