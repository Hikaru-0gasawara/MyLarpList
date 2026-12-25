-- The Canvas: sheets with a name, for thoughts about several works at once. They belong to no work.
CREATE TABLE canvas (
  id INTEGER PRIMARY KEY AUTOINCREMENT, -- never given twice: a save that comes late must not land on another sheet
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '', -- JSON of the screen, as in a note
  changed_at TEXT NOT NULL,
  used INTEGER NOT NULL DEFAULT 0 -- the highest is the one opened last
);
-- The works on each. The body has their numbers too, but SQLite gives the number of a deleted work to the next one: only this says that it is still the same.
CREATE TABLE canvas_work (
  canvas_id INTEGER NOT NULL REFERENCES canvas(id) ON DELETE CASCADE,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  PRIMARY KEY (canvas_id, work_id)
);
CREATE INDEX canvas_work_work ON canvas_work(work_id);
