-- Works the person hid from Discover: "Not interested". What the shelf in Settings shows of each is kept with it.
CREATE TABLE hidden (
  source TEXT NOT NULL,
  code TEXT NOT NULL,
  media_type TEXT NOT NULL,
  title TEXT NOT NULL CHECK (trim(title) <> ''),
  year INTEGER,
  creator TEXT NOT NULL DEFAULT '',
  thumb TEXT,
  hidden_at TEXT NOT NULL,
  PRIMARY KEY (source, code)
);
-- "New for you". A closed one stays, so that the same news does not come back.
ALTER TABLE news ADD COLUMN key TEXT; -- the season, or the code of the sequel: the same news of a work is told once
ALTER TABLE news ADD COLUMN found TEXT; -- JSON of a work that is not in the list: the sequel
ALTER TABLE news ADD COLUMN closed INTEGER NOT NULL DEFAULT 0 CHECK (closed IN (0, 1));
CREATE UNIQUE INDEX news_key ON news(work_id, key) WHERE key IS NOT NULL;
-- Nothing showed this table before. A page count that changed was written there too, and only what comes out in parts has news.
DELETE FROM news WHERE work_id IN (SELECT id FROM work WHERE media_type NOT IN ('series', 'anime', 'manga', 'comic', 'podcast'));
ALTER TABLE work ADD COLUMN sequels_at TEXT; -- the last day its sequels were looked for
