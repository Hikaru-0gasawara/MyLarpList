-- What the person writes about a work, as many as they want.
CREATE TABLE note (
  id INTEGER PRIMARY KEY,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  changed_at TEXT NOT NULL
);
CREATE INDEX note_work ON note(work_id);
ALTER TABLE part ADD COLUMN owned INTEGER NOT NULL DEFAULT 0 CHECK (owned IN (0,1)); -- the volumes on the person's shelf
ALTER TABLE work ADD COLUMN volumes INTEGER CHECK (volumes >= 1);
ALTER TABLE work ADD COLUMN article TEXT; -- the page of Wikipedia the synopsis is from
ALTER TABLE work ADD COLUMN cover_small INTEGER NOT NULL DEFAULT 0 CHECK (cover_small IN (0,1)); -- a cover that a better one replaces
-- Their synopses, covers and volumes are fetched once at the next opening. A work fetched today would wait for tomorrow (see check::due), so it forgets that day.
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END
WHERE source IS NOT NULL AND media_type IN ('movie','series','book','manga');
-- The Review now stands in the section of the scores: whoever hid that one, and not the one it was in, must not lose sight of it.
UPDATE settings SET json = replace(json, '{"key":"scores","shown":false}', '{"key":"scores","shown":true}') WHERE instr(json, '{"key":"story","shown":true}');
