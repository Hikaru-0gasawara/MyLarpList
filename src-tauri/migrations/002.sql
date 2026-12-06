-- SQLite cannot change a CHECK, so work and event are rebuilt. db.rs runs this with foreign keys off
-- and checks them again before the commit; with them on, DROP TABLE work would delete every child row.
CREATE TABLE work_new (
  id INTEGER PRIMARY KEY,
  media_type TEXT NOT NULL CHECK (media_type IN ('movie','series','anime','manga','book','comic','music','game','podcast','audiobook','board_game','video')),
  title TEXT NOT NULL CHECK (trim(title) <> ''),
  year INTEGER CHECK (year BETWEEN 1 AND 9999),
  creator TEXT NOT NULL DEFAULT '',
  synopsis TEXT NOT NULL DEFAULT '',
  cover TEXT,
  status TEXT NOT NULL CHECK (status IN ('planned','in_progress','finished','dropped')),
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  review TEXT NOT NULL DEFAULT '',
  added_on TEXT NOT NULL,
  changed_at TEXT NOT NULL,
  total INTEGER CHECK (total BETWEEN 1 AND 1000000)
);
INSERT INTO work_new (id, media_type, title, year, creator, synopsis, cover, status, score, review, added_on, changed_at)
  SELECT id, media_type, title, year, creator, synopsis, cover, status, score, review, added_on, changed_at FROM work;
DROP TABLE work;
ALTER TABLE work_new RENAME TO work;

ALTER TABLE pass ADD COLUMN done INTEGER NOT NULL DEFAULT 0 CHECK (done BETWEEN 0 AND 1000000);
ALTER TABLE pass ADD COLUMN in_journal INTEGER NOT NULL DEFAULT 1 CHECK (in_journal IN (0, 1));

CREATE TABLE event_new (
  id INTEGER PRIMARY KEY,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('planned','dropped','scored','reviewed','progress')),
  on_date TEXT NOT NULL,
  at_time TEXT, -- HH:MM of when the person logged it; empty on the old events
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  done INTEGER CHECK (done BETWEEN 0 AND 1000000),
  in_journal INTEGER NOT NULL DEFAULT 1 CHECK (in_journal IN (0, 1)),
  UNIQUE (work_id, kind, on_date)
);
INSERT INTO event_new (id, work_id, kind, on_date, score) SELECT id, work_id, kind, on_date, score FROM event;
DROP TABLE event;
ALTER TABLE event_new RENAME TO event;

CREATE TABLE tag (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(name) <> ''),
  color TEXT CHECK (color GLOB '#[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'));
CREATE TABLE work_tag (work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE, PRIMARY KEY (work_id, tag_id));
CREATE TABLE collection (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(name) <> ''),
  description TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL);
CREATE TABLE collection_work (collection_id INTEGER NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE, position INTEGER NOT NULL,
  PRIMARY KEY (collection_id, work_id));
