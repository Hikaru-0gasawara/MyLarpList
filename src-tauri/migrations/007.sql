-- The crew is one more kind of section. SQLite cannot change a CHECK, so the table is rebuilt with its rows.
CREATE TABLE work_extra_new (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('cast','crew','watch','trailer','facts','popularity','links')),
  source TEXT NOT NULL,
  json TEXT NOT NULL,
  fetched_on TEXT NOT NULL,
  PRIMARY KEY (work_id, kind)
);
INSERT INTO work_extra_new (work_id, kind, source, json, fetched_on)
  SELECT work_id, kind, source, json, fetched_on FROM work_extra;
DROP TABLE work_extra;
ALTER TABLE work_extra_new RENAME TO work_extra;
UPDATE work SET checked_at = NULL WHERE source IS NOT NULL AND media_type IN ('movie','series'); -- the types whose Sources give people are fetched once at the next opening
