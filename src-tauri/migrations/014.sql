-- The volumes of a manga, with the day each came out, are one more kind of section. SQLite cannot change a CHECK, so the table is rebuilt with its rows, as in 007.
CREATE TABLE work_extra_new (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('cast','crew','watch','trailer','facts','popularity','links','volumes')),
  source TEXT NOT NULL,
  json TEXT NOT NULL,
  fetched_on TEXT NOT NULL,
  PRIMARY KEY (work_id, kind)
);
INSERT INTO work_extra_new (work_id, kind, source, json, fetched_on)
  SELECT work_id, kind, source, json, fetched_on FROM work_extra;
DROP TABLE work_extra;
ALTER TABLE work_extra_new RENAME TO work_extra;
-- The edition of a manga that the person follows: none until they choose one.
ALTER TABLE work ADD COLUMN edition TEXT CHECK (edition IN ('original','br','pt','en'));
-- How many volumes of an edition are out, said by the person: for what no Source lists, or lists late.
CREATE TABLE volume_out (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  edition TEXT NOT NULL CHECK (edition IN ('original','br','pt','en')),
  count INTEGER NOT NULL CHECK (count > 0),
  PRIMARY KEY (work_id, edition)
);
-- The photos of Kitsu that were kept are of its broken copies, and no manga has its volumes yet: both types are fetched once at the next opening, as in 010.
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END
WHERE source IS NOT NULL AND media_type IN ('anime','manga');
