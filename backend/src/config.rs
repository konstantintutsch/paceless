use aes_gcm::Aes256Gcm;
use aes_gcm::aead::KeyInit;
use axum::http::HeaderValue;
use base64::prelude::*;
use std::env;
use std::sync::OnceLock;

/// Settings from the environment that the backend cannot run without, read once by `init`
pub struct Config {
    pub host: String,
    pub port: String,
    pub database_url: String,
    pub jwt_secret: String,
    /// Without one, emails are logged instead of sent, e.g. by `just test-backend`
    pub smtp_url: Option<String>,
    pub mail_from: String,
    pub totp_issuer: String,
    /// Encrypts the TOTP secrets in the database
    pub totp_cipher: Aes256Gcm,
    /// Serves the OpenAPI document and Swagger UI, disabled in production
    pub openapi: bool,
    /// Origins of the web apps that may call the server from the browser
    pub web_origins: Vec<HeaderValue>,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// Reads the settings from the environment and panics if one is missing or invalid, so a
/// misconfigured backend does not start
pub fn init() -> &'static Config {
    CONFIG.get_or_init(|| Config {
        host: required(HOST_KEY),
        port: required(PORT_KEY),
        database_url: required(DATABASE_URL_KEY),
        jwt_secret: required(JWT_SECRET_KEY),
        smtp_url: env::var(SMTP_URL_KEY).ok().filter(|url| !url.is_empty()),
        mail_from: required(MAIL_FROM_KEY),
        totp_issuer: required(TOTP_ISSUER_KEY),
        totp_cipher: BASE64_STANDARD
            .decode(required(TOTP_KEY_KEY))
            .ok()
            .and_then(|key| Aes256Gcm::new_from_slice(&key).ok())
            .unwrap_or_else(|| panic!("Failed to parse {TOTP_KEY_KEY} as 32 bytes in base64")),
        openapi: required(OPENAPI_KEY)
            .parse()
            .unwrap_or_else(|_| panic!("Failed to parse {OPENAPI_KEY} as true or false")),
        web_origins: required(WEB_ORIGINS_KEY)
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(|origin| {
                origin
                    .parse()
                    .unwrap_or_else(|_| panic!("Failed to parse {origin} in {WEB_ORIGINS_KEY}"))
            })
            .collect(),
    })
}

/// The settings read by `init` at startup
pub fn get() -> &'static Config {
    CONFIG
        .get()
        .expect("configuration has not been initialized")
}

fn required(key: &str) -> String {
    env::var(key).unwrap_or_else(|_| panic!("Failed to get {key} from environment"))
}

pub const HOST_KEY: &str = "API_HOST";
pub const PORT_KEY: &str = "API_PORT";
pub const DATABASE_URL_KEY: &str = "DATABASE_URL";
pub const JWT_SECRET_KEY: &str = "JWT_SECRET";
pub const SMTP_URL_KEY: &str = "SMTP_URL";
pub const MAIL_FROM_KEY: &str = "MAIL_FROM";
pub const TOTP_ISSUER_KEY: &str = "TOTP_ISSUER";
pub const TOTP_KEY_KEY: &str = "TOTP_KEY";
pub const OPENAPI_KEY: &str = "OPENAPI";
pub const WEB_ORIGINS_KEY: &str = "WEB_ORIGINS";

pub const PASSWORD_MIN_LENGTH: usize = 8;

pub const ACCESS_TOKEN_EXPIRE_MINUTES: i64 = 15;
/// Refreshing renews the session, so it only ends after this many days without use
pub const SESSION_EXPIRE_DAYS: i64 = 90;

/// Codes sent by email to confirm an email address or reset a password
pub const MAIL_CODE_DIGITS: u32 = 6;
pub const MAIL_CODE_KEY: &str = "{code}";
pub const MAIL_MINUTES_KEY: &str = "{minutes}";

pub const REGISTRATION_EXPIRE_MINUTES: i64 = 15;
pub const REGISTRATION_SUBJECT: &str = "Your Paceless account confirmation code";
pub const REGISTRATION_BODY: &str = "Hello,\n\nyour code to confirm your email address and create your Paceless account is {code}. It is valid for {minutes} minutes.\n\nIf you did not ask for it, ignore this email.";

pub const PASSWORD_RESET_EXPIRE_MINUTES: i64 = 15;
pub const PASSWORD_RESET_SUBJECT: &str = "Your Paceless password reset code";
pub const PASSWORD_RESET_BODY: &str = "Hello,\n\nyour code to reset your Paceless password is {code}. It is valid for {minutes} minutes.\n\nIf you did not ask for it, ignore this email.";

pub const TOTP_DIGITS: usize = 6;
pub const TOTP_SKEW: u8 = 1; // 1 step back and forward are also valid
pub const TOTP_SECONDS: u64 = 30;

/// Requests that check credentials: a burst of this many, then one more per replenish period
pub const CREDENTIALS_RATE_LIMIT_SLOTS: u32 = 5;
pub const CREDENTIALS_RATE_LIMIT_REPLENISH_SECONDS: u64 = 60;

/// Rows per insert, Postgres takes at most 65535 bind parameters per statement
pub const SYNC_BATCH_ROWS: usize = 1000;
/// Bytes of a sync request, a device pushes everything it has when it signs in
pub const SYNC_BODY_LIMIT: usize = 64 * 1024 * 1024;
