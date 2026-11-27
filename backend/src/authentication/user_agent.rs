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

#[cfg(test)]
mod tests {
    use super::*;

    /// The user agents of the apps, see `user_agent` in app/src/sync.rs
    #[test]
    fn names_the_systems_of_the_apps() {
        assert_eq!(
            extract("Paceless/1.0.0 (Macintosh; Intel Mac OS X)"),
            (Some("Mac".to_string()), Some("Mac OS X".to_string()))
        );
        assert_eq!(
            extract("Paceless/1.0.0 (Windows NT 10.0; Win64; x64)"),
            (None, Some("Windows".to_string()))
        );
        assert_eq!(
            extract("Paceless/1.0.0 (X11; Linux x86_64)"),
            (None, Some("Linux".to_string()))
        );
    }
}
