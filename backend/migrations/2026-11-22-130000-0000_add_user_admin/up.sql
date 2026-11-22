-- may manage all users in the admin dashboard at /admin
ALTER TABLE users ADD COLUMN admin BOOLEAN NOT NULL DEFAULT FALSE;
