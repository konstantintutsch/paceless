use std::path::PathBuf;
use std::process::Command;

/// Sync server of builds without `PACELESS_SERVER`
const DEFAULT_SERVER: &str = "sync.paceless.one";
/// Website the apps of builds without `PACELESS_WEBSITE` update from
const DEFAULT_WEBSITE: &str = "https://paceless.one";

fn main() {
    // the sync server of devices that have not chosen one in the settings
    println!("cargo:rerun-if-env-changed=PACELESS_SERVER");
    let server = std::env::var("PACELESS_SERVER").unwrap_or_else(|_| DEFAULT_SERVER.to_string());
    let server = server.trim().trim_end_matches('/');
    println!("cargo:rustc-env=PACELESS_DEFAULT_SERVER={server}");

    println!("cargo:rerun-if-env-changed=PACELESS_WEBSITE");
    let website = std::env::var("PACELESS_WEBSITE").unwrap_or_else(|_| DEFAULT_WEBSITE.to_string());
    println!(
        "cargo:rustc-env=PACELESS_WEBSITE={}",
        website.trim().trim_end_matches('/')
    );

    let config = slint_build::CompilerConfiguration::new()
        .with_style("cupertino".into())
        .with_edition((1, 19))
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/main.slint", config).unwrap();

    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        widget();
    }
}

/// Compiles src/widget.swift, with which the app reloads the widget, into a static library
fn widget() {
    println!("cargo:rerun-if-changed=src/widget.swift");
    let out = std::env::var("OUT_DIR").unwrap();
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        arch => arch,
    }
    .to_string();
    let status = Command::new("swiftc")
        .args(["-parse-as-library", "-emit-library", "-static", "-O"])
        .args(["-module-name", "PacelessWidget", "-target"])
        .arg(format!("{arch}-apple-macos11.0"))
        .arg("src/widget.swift")
        .arg("-o")
        .arg(format!("{out}/libpacelesswidget.a"))
        .status()
        .expect("Failed to run swiftc");
    assert!(status.success(), "Failed to compile src/widget.swift");

    // the Swift runtime of the system, and the compatibility libraries of the toolchain for older ones
    let swiftc = Command::new("xcrun")
        .args(["--find", "swiftc"])
        .output()
        .expect("Failed to run xcrun");
    let swiftc = PathBuf::from(String::from_utf8(swiftc.stdout).unwrap().trim());
    let toolchain = swiftc.parent().unwrap().parent().unwrap();
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    println!(
        "cargo:rustc-link-search=native={}",
        toolchain.join("lib/swift/macosx").display()
    );
    println!("cargo:rustc-link-lib=static=pacelesswidget");
    println!("cargo:rustc-link-lib=framework=WidgetKit");
}
