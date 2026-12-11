-- Display-only sections from a Source, one row per work and kind, with who gave it and when (the TMDB 6-month rule).
CREATE TABLE work_extra (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('cast','watch','trailer','facts','popularity','links')),
  source TEXT NOT NULL,
  json TEXT NOT NULL,
  fetched_on TEXT NOT NULL,
  PRIMARY KEY (work_id, kind)
);
UPDATE work SET checked_at = NULL WHERE source IS NOT NULL; -- every work from a Source is fetched once at the next opening
