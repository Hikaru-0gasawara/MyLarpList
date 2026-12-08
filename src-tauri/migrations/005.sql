ALTER TABLE work ADD COLUMN release TEXT CHECK (release IN ('upcoming','running','ended'));
ALTER TABLE work ADD COLUMN latest TEXT CHECK (latest IS NULL OR trim(latest) <> '');
ALTER TABLE work ADD COLUMN latest_from TEXT;
ALTER TABLE work ADD COLUMN latest_on TEXT;
ALTER TABLE work ADD COLUMN checked_at TEXT;
CREATE TABLE news (id INTEGER PRIMARY KEY, work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE, said TEXT NOT NULL CHECK (trim(said) <> ''), found_on TEXT NOT NULL);
