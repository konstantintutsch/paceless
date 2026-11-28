-- Feedback sent from the apps, read by admins in the dashboard at /admin
CREATE TABLE feedback (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- the account of a signed-in sender, none for a sender who is signed out
    user_id UUID REFERENCES users (id) ON DELETE CASCADE,
    -- of the account of a signed-in sender, entered by one who is signed out
    email TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX feedback_user_id ON feedback (user_id);

-- when an admin marked the feedback as done in the dashboard at /admin, none while it is new
ALTER TABLE feedback ADD COLUMN done_at TIMESTAMPTZ;
