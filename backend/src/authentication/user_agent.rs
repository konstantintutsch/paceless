use std::sync::OnceLock;

use ua_parser::{Extractor, Regexes};

static EXTRACTOR: OnceLock<Extractor> = OnceLock::new();

fn extractor() -> &'static Extractor<'static> {
    EXTRACTOR.get_or_init(|| {
        let regexes: Regexes<'static> =
            serde_saphyr::from_str(include_str!("user_agent/regexes.yaml"))
                .expect("Failed to parse user_agent/regexes.yaml");

        Extractor::try_from(regexes).expect("Failed to create user agent extractor")
    })
}

/// Parses the regexes now, so the first login does not wait for it
pub fn init() {
    extractor();
}

/// returns: device, operating system
pub fn extract(user_agent: &str) -> (Option<String>, Option<String>) {
    let (_, os, device) = extractor().extract(user_agent);

    (
        device.map(|device| device.device.into_owned()),
        os.map(|os| os.os.into_owned()),
    )
}
