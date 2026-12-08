// The shared look and page helpers are copied in from apps/webkit/web before Tauri embeds web/.
fn main() {
    for f in ["kit.css", "kit.js"] {
        let src = format!("../webkit/web/{f}");
        println!("cargo:rerun-if-changed={src}");
        std::fs::copy(&src, format!("web/{f}")).expect("copy the Torii kit");
    }
    tauri_build::build()
}
