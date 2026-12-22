-- When more of a work comes out, as the person knows it. Its days are computed on the screen, each time: none is stored.
-- With a work, the title is the one of the work, and this one is empty.
CREATE TABLE schedule (
  id INTEGER PRIMARY KEY,
  work_id INTEGER REFERENCES work(id) ON DELETE CASCADE,
  title TEXT NOT NULL DEFAULT '',
  repeat TEXT NOT NULL CHECK (repeat IN ('weekly','every','once')),
  weekdays TEXT NOT NULL DEFAULT '', -- one digit each, 0 is Sunday: "03"
  every_days INTEGER CHECK (every_days >= 1),
  time TEXT, -- none: the whole day
  zone TEXT NOT NULL,
  starts_on TEXT NOT NULL,
  ends_on TEXT,
  paused_on TEXT, -- the days before it stay on the Calendar
  paused_until TEXT,
  CHECK (work_id IS NOT NULL OR title <> '')
);
CREATE INDEX schedule_work ON schedule(work_id);
ALTER TABLE part ADD COLUMN airs_at TEXT; -- the exact moment, in UTC, when the Source says it: `aired_on` is the day where it airs
-- What is still coming out gets those moments, and an anime its weekday, once at the next opening. One fetched today forgets that day, as in 010.
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END
WHERE source IS NOT NULL AND media_type IN ('series','anime') AND release IS NOT 'ended';
