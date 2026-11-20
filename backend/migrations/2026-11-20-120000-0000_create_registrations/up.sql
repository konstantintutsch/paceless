-- An account waiting for its email address to be confirmed with the code sent to it
CREATE TABLE registrations (
    email TEXT PRIMARY KEY,
    password_hash TEXT NOT NULL,
    code_hash TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);
