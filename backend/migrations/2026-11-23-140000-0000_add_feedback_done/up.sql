-- when an admin marked the feedback as done in the dashboard at /admin, none while it is new
ALTER TABLE feedback ADD COLUMN done_at TIMESTAMPTZ;
