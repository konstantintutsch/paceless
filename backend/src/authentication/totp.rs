use totp_rs::{Algorithm, Builder, Secret, Totp};

use crate::config;
use crate::models::users::User;

fn construct(email: &str, secret: Secret) -> Totp {
    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(config::TOTP_DIGITS as u8)
        .with_skew(config::TOTP_SKEW as u16)
        .with_step_duration(config::TOTP_SECONDS)
        .with_secret(secret)
        .with_account_name(email)
        .with_issuer(Some(config::get().totp_issuer.as_str()))
        .build()
        .expect("Failed to create TOTP")
}

/// New secret in base32 and its `otpauth://` URL
pub fn generate(email: &str) -> (String, String) {
    let secret = Secret::generate();
    let base32 = secret.to_base32();
    let url = construct(email, secret)
        .to_url()
        .expect("Failed to create TOTP URL");

    (base32, url)
}

/// Whether `code` is valid for the stored secret of the user
pub fn verify(user: &User, code: &str) -> bool {
    let Some(secret) = &user.totp_secret else {
        return false;
    };
    let secret = Secret::try_from_base32(secret).expect("Failed to parse stored TOTP secret");

    construct(&user.email, secret).check_current(code).is_some()
}
