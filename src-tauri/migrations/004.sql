-- Where a work came from (NULL when made by hand), its codes in other Sources and the ratings other places gave it.
ALTER TABLE work ADD COLUMN source TEXT;
ALTER TABLE work ADD COLUMN original_title TEXT;
ALTER TABLE work ADD COLUMN fetched_at TEXT;

CREATE TABLE work_code (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  source TEXT NOT NULL,
  code TEXT NOT NULL CHECK (trim(code) <> ''),
  PRIMARY KEY (work_id, source),
  UNIQUE (source, code)
);

CREATE TABLE external_rating (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  origin TEXT NOT NULL,
  value REAL NOT NULL,
  out_of INTEGER NOT NULL CHECK (out_of IN (5, 10, 100)),
  shown TEXT NOT NULL,
  votes INTEGER,
  via TEXT,
  fetched_on TEXT NOT NULL,
  PRIMARY KEY (work_id, origin)
);
