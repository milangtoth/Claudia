use std::path::Path;

fn main() {
    // The crab renderer and sprite sheet are shared with the website and
    // the macOS app: copy them into the UI folder (git-ignored copies).
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui");
    for (from, to) in [("site/crab.js", "crab.js"), ("assets/crab/crab.json", "crab.json")] {
        let src = root.join(from);
        println!("cargo:rerun-if-changed={}", src.display());
        let bytes = std::fs::read(&src).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
        let dst = ui.join(to);
        if std::fs::read(&dst).ok().as_deref() != Some(&bytes[..]) {
            std::fs::write(&dst, bytes).unwrap();
        }
    }
    tauri_build::build()
}
