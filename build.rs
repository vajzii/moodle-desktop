//! Build script embedding the Windows `.ico` and executable metadata on MSVC targets.

fn main() {
    println!("cargo:rerun-if-changed=assets/moodle-icon.ico");

    #[cfg(windows)]
    {
        // Embed native Windows icon & version resources when building with MSVC (which includes rc.exe).
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if target_env == "msvc" {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/moodle-icon.ico")
                .set("ProductName", "Moodle Desktop")
                .set(
                    "FileDescription",
                    "Unofficial pure-Rust desktop client for Moodle",
                )
                .set("LegalCopyright", "MIT License — Unofficial Community Project");
            if let Err(e) = res.compile() {
                println!("cargo:warning=Could not embed Windows icon resource: {e}");
            }
        }
    }
}
