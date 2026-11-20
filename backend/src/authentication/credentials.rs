use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use log::error;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use uuid::Uuid;

use crate::config;
use crate::error::{ApiResult, AppError};

static DUMMY_HASH: OnceLock<String> = OnceLock::new();

/// Hash to verify against when no user exists for a login, so the response time does not reveal
/// whether an account exists
pub fn dummy_hash() -> &'static str {
    DUMMY_HASH.get_or_init(|| hash_password("no user exists for this login"))
}

pub fn hash_password(plain: &str) -> String {
    Argon2::default()
        .hash_password(plain.as_bytes())
        .expect("Failed to generate password hash")
        .to_string()
}

pub fn verify_password(hash: &str, plain: &str) -> bool {
    let hash = match PasswordHash::new(hash) {
        Ok(hash) => hash,
        Err(err) => {
            error!("Failed to parse password hash: {err}");
            return false;
        }
    };

    Argon2::default()
        .verify_password(plain.as_bytes(), &hash)
        .is_ok()
}

/// Rejects passwords that are too short
pub fn check_password(plain: &str) -> ApiResult<()> {
    match plain.chars().count() >= config::PASSWORD_MIN_LENGTH {
        true => Ok(()),
        false => Err(AppError::BadRequest),
    }
}

/// Form in which email addresses are stored and looked up, `BadRequest` if it is none. Drops
/// whitespace and invisible characters that pasted addresses carry.
pub fn normalize_email(email: &str) -> ApiResult<String> {
    let email: String = email
        .chars()
        .filter(|c| !c.is_whitespace() && !is_invisible(*c))
        .collect::<String>()
        .to_lowercase();

    match email.parse::<lettre::Address>() {
        Ok(_) => Ok(email),
        Err(_) => Err(AppError::BadRequest),
    }
}

/// Soft hyphen, zero-width characters, word joiner and byte order mark
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}'
    )
}

/// Random token of 244 bits
pub fn random_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Random numeric code with leading zeros
pub fn random_code() -> String {
    let digits = config::MAIL_CODE_DIGITS;
    let code = Uuid::new_v4().as_u128() % 10u128.pow(digits);

    format!("{code:0width$}", width = digits as usize)
}

/// Tokens are random enough to be stored as a fast hash, unlike passwords
pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_verify_against_their_hash() {
        let hash = hash_password("correct horse");

        assert!(verify_password(&hash, "correct horse"));
        assert!(!verify_password(&hash, "wrong horse"));
    }

    #[test]
    fn codes_have_fixed_length() {
        for _ in 0..100 {
            let code = random_code();
            assert_eq!(code.len(), config::MAIL_CODE_DIGITS as usize);
            assert!(code.chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[test]
    fn emails_are_normalized() {
        assert_eq!(
            normalize_email(" Alex@Example.com ").unwrap(),
            "alex@example.com"
        );
        assert_eq!(
            normalize_email("\u{feff}alex@\u{200b}example.com\n").unwrap(),
            "alex@example.com"
        );
        assert_eq!(normalize_email("no-address"), Err(AppError::BadRequest));
    }

    #[test]
    fn short_passwords_are_rejected() {
        assert_eq!(check_password("short"), Err(AppError::BadRequest));
        assert_eq!(check_password("long enough"), Ok(()));
    }
}
