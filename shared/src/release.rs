use serde::{Deserialize, Serialize};

#[cfg(feature = "openapi")]
use utoipa::ToSchema;

/// Version of the sync server, the apps update to it when it is newer
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    /// `MAJOR.MINOR.PATCH`
    pub version: String,
}

/// Whether `version` comes after `current`, both `MAJOR.MINOR.PATCH`
pub fn newer(version: &str, current: &str) -> bool {
    parse(version) > parse(current)
}

fn parse(version: &str) -> [u64; 3] {
    let parts: Vec<u64> = version
        .split('.')
        .map(|part| {
            part.parse()
                .unwrap_or_else(|_| panic!("Failed to parse version {version}"))
        })
        .collect();

    parts
        .try_into()
        .unwrap_or_else(|_| panic!("Failed to parse version {version} as MAJOR.MINOR.PATCH"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numerically() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(newer("0.3.1", "0.3.0"));
    }

    #[test]
    fn same_or_older_is_not_newer() {
        assert!(!newer("0.3.0", "0.3.0"));
        assert!(!newer("0.2.9", "0.3.0"));
    }
}
