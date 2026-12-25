-- The cinemas that the person writes, as they tell nobody what they show, and the movies the person says are there.
CREATE TABLE cinema (
  id INTEGER PRIMARY KEY AUTOINCREMENT, -- never given twice: the settings keep the chosen ones by it
  name TEXT NOT NULL CHECK (trim(name) <> ''),
  country TEXT NOT NULL,
  city TEXT -- none: it was written with no city chosen, and is there in all of them
);
CREATE TABLE cinema_work (
  cinema_id INTEGER NOT NULL REFERENCES cinema(id) ON DELETE CASCADE,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  PRIMARY KEY (cinema_id, work_id)
);
CREATE INDEX cinema_work_work ON cinema_work(work_id);
