-- The pieces of a work that can have a score of their own. `source` is who told of it: none when the person did.
CREATE TABLE part (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  unit TEXT NOT NULL CHECK (unit IN ('episode','volume','act','chapter','issue','track')),
  season INTEGER NOT NULL DEFAULT 1 CHECK (season >= 0),
  number INTEGER NOT NULL CHECK (number >= 1),
  title TEXT NOT NULL DEFAULT '',
  aired_on TEXT,
  rating REAL,
  source TEXT,
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  review TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (work_id, unit, season, number)
);
UPDATE work SET checked_at = NULL WHERE source IS NOT NULL AND media_type = 'series'; -- their episodes are fetched once at the next opening
