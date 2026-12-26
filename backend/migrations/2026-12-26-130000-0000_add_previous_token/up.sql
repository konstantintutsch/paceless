-- The refresh token replaced last, still valid until the device uses the one that replaced it
ALTER TABLE sessions ADD COLUMN previous_token_hash TEXT;

CREATE INDEX sessions_previous_token_hash ON sessions (previous_token_hash);
