-- Every write of a synced row takes the next revision, devices ask for the rows after the
-- revision they have seen last.
CREATE SEQUENCE revisions;

CREATE FUNCTION set_revision() RETURNS TRIGGER AS $$
BEGIN
    NEW.revision := nextval('revisions');
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TABLE goals (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    position INTEGER NOT NULL,
    archived BOOLEAN NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    deleted BOOLEAN NOT NULL
);

CREATE TABLE tasks (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    goal_id UUID NOT NULL,
    routine_id UUID,
    title TEXT NOT NULL,
    day DATE NOT NULL,
    position INTEGER NOT NULL,
    completed_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL,
    deleted BOOLEAN NOT NULL
);

CREATE TABLE entries (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    task_id UUID NOT NULL,
    started_at TIMESTAMPTZ NOT NULL,
    ended_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL,
    deleted BOOLEAN NOT NULL
);

CREATE TABLE routines (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    goal_id UUID NOT NULL,
    title TEXT NOT NULL,
    weekday SMALLINT NOT NULL,
    variants TEXT[] NOT NULL,
    next_variant INTEGER NOT NULL,
    position INTEGER NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    deleted BOOLEAN NOT NULL
);

CREATE INDEX goals_user_id_revision ON goals (user_id, revision);
CREATE INDEX tasks_user_id_revision ON tasks (user_id, revision);
CREATE INDEX entries_user_id_revision ON entries (user_id, revision);
CREATE INDEX routines_user_id_revision ON routines (user_id, revision);

CREATE TRIGGER goals_revision BEFORE INSERT OR UPDATE ON goals FOR EACH ROW EXECUTE FUNCTION set_revision();
CREATE TRIGGER tasks_revision BEFORE INSERT OR UPDATE ON tasks FOR EACH ROW EXECUTE FUNCTION set_revision();
CREATE TRIGGER entries_revision BEFORE INSERT OR UPDATE ON entries FOR EACH ROW EXECUTE FUNCTION set_revision();
CREATE TRIGGER routines_revision BEFORE INSERT OR UPDATE ON routines FOR EACH ROW EXECUTE FUNCTION set_revision();
