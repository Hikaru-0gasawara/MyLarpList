CREATE TABLE work (
  id INTEGER PRIMARY KEY,
  media_type TEXT NOT NULL CHECK (media_type IN ('movie','series','anime','manga','book')),
  title TEXT NOT NULL CHECK (trim(title) <> ''),
  year INTEGER CHECK (year BETWEEN 1 AND 9999),
  creator TEXT NOT NULL DEFAULT '',
  synopsis TEXT NOT NULL DEFAULT '',
  cover TEXT,
  status TEXT NOT NULL CHECK (status IN ('planned','in_progress','finished','dropped')),
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  review TEXT NOT NULL DEFAULT '',
  added_on TEXT NOT NULL,
  changed_at TEXT NOT NULL
);
CREATE TABLE topic (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE);
CREATE TABLE work_topic (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  topic_id INTEGER NOT NULL REFERENCES topic(id),
  position INTEGER NOT NULL,
  PRIMARY KEY (work_id, topic_id)
);
CREATE TABLE pass (
  id INTEGER PRIMARY KEY,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  started_on TEXT,
  finished_on TEXT,
  finished_time TEXT -- HH:MM do momento em que a pessoa marcou; vazio se a data foi escolhida à mão
);
-- O Journal só aparece na etapa 3, mas o histórico começa agora.
CREATE TABLE event (
  id INTEGER PRIMARY KEY,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('planned','dropped','scored')),
  on_date TEXT NOT NULL,
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  UNIQUE (work_id, kind, on_date)
);
CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
