/// Sync server of builds without `PACELESS_SERVER`
const DEFAULT_SERVER: &str = "sync.paceless.one";

fn main() {
    // `sync.example.com` becomes `https://sync.example.com`
    println!("cargo:rerun-if-env-changed=PACELESS_SERVER");
    let server = std::env::var("PACELESS_SERVER").unwrap_or_else(|_| DEFAULT_SERVER.to_string());
    let server = server.trim().trim_end_matches('/');
    let server = match server.contains("://") {
        true => server.to_string(),
        false => format!("https://{server}"),
    };
    println!("cargo:rustc-env=PACELESS_SERVER_URL={server}");

    let config = slint_build::CompilerConfiguration::new()
        .with_style("cupertino".into())
        .with_edition((1, 19))
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/main.slint", config).unwrap();
}
