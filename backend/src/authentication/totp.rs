use aes_gcm::Aes256Gcm;
use aes_gcm::aead::{Aead, Generate, Nonce};
use base64::prelude::*;
use log::info;
use totp_rs::{Algorithm, Builder, Secret, Totp};

use crate::config;
use crate::database::manager::{self, DbPool};
use crate::models::users::User;

/// Bytes of the random nonce in front of each encrypted secret
const NONCE_BYTES: usize = 12;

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

/// Secret in base32 encrypted with `TOTP_KEY` for the database, as base64 of nonce and ciphertext
pub fn encrypt(secret: &str) -> String {
    encrypt_with(&config::get().totp_cipher, secret)
}

fn encrypt_with(cipher: &Aes256Gcm, secret: &str) -> String {
    let nonce = Nonce::<Aes256Gcm>::generate();
    let ciphertext = cipher
        .encrypt(&nonce, secret.as_bytes())
        .expect("Failed to encrypt TOTP secret");

    BASE64_STANDARD.encode([nonce.as_slice(), &ciphertext].concat())
}

/// Secret in base32 from its encrypted form, `None` if it is not encrypted with `TOTP_KEY`
fn decrypt(stored: &str) -> Option<String> {
    decrypt_with(&config::get().totp_cipher, stored)
}

fn decrypt_with(cipher: &Aes256Gcm, stored: &str) -> Option<String> {
    let bytes = BASE64_STANDARD.decode(stored).ok()?;
    if bytes.len() < NONCE_BYTES {
        return None;
    }
    let (nonce, ciphertext) = bytes.split_at(NONCE_BYTES);
    let nonce = Nonce::<Aes256Gcm>::try_from(nonce).ok()?;
    let secret = cipher.decrypt(&nonce, ciphertext).ok()?;

    String::from_utf8(secret).ok()
}

/// Whether `code` is valid for the stored secret of the user
pub fn verify(user: &User, code: &str) -> bool {
    let Some(secret) = &user.totp_secret else {
        return false;
    };
    let secret = decrypt(secret).expect("Failed to decrypt stored TOTP secret");
    let secret = Secret::try_from_base32(secret).expect("Failed to parse stored TOTP secret");

    construct(&user.email, secret).check_current(code).is_some()
}

/// Encrypts the secrets stored in plain base32 before they were encrypted, and panics on a
/// secret that is neither, e.g. one encrypted with another `TOTP_KEY`
pub fn encrypt_plaintext_secrets(pool: &DbPool) {
    let conn = &mut pool
        .get()
        .expect("Failed to get database connection from pool");
    let secrets = manager::users::totp_secrets(conn).expect("Failed to load TOTP secrets");

    let mut encrypted = 0;
    for (id, secret) in secrets {
        if decrypt(&secret).is_some() {
            continue;
        }
        Secret::try_from_base32(&secret)
            .unwrap_or_else(|_| panic!("Failed to decrypt the TOTP secret of user {id}"));
        manager::users::set_totp_secret(conn, id, encrypt(&secret))
            .expect("Failed to store encrypted TOTP secret");
        encrypted += 1;
    }

    if encrypted > 0 {
        info!("Encrypted {encrypted} TOTP secrets");
    }
}

#[cfg(test)]
mod tests {
    use aes_gcm::aead::{Key, KeyInit};

    use super::*;

    fn cipher() -> Aes256Gcm {
        Aes256Gcm::new(&Key::<Aes256Gcm>::generate())
    }

    #[test]
    fn secrets_decrypt_to_themselves() {
        let cipher = cipher();
        let secret = Secret::generate().to_base32();
        let stored = encrypt_with(&cipher, &secret);

        assert_ne!(stored, secret);
        assert_ne!(stored, encrypt_with(&cipher, &secret));
        assert_eq!(decrypt_with(&cipher, &stored).unwrap(), secret);
    }

    #[test]
    fn secrets_only_decrypt_with_their_key() {
        let secret = Secret::generate().to_base32();
        let stored = encrypt_with(&cipher(), &secret);

        assert!(decrypt_with(&cipher(), &stored).is_none());
        assert!(decrypt_with(&cipher(), &secret).is_none());
    }
}
