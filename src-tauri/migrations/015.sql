-- A game is not done at some number of hours: they are only counted. The time that IGDB and VNDB give to its story is a fact from now on, so those games are asked for once more, as in 014.
UPDATE work SET total = NULL WHERE media_type = 'game';
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END
WHERE media_type = 'game' AND id IN (SELECT work_id FROM work_code WHERE source IN ('igdb','vndb'));
-- A movie, an album and a video count the minute where one stopped, out of how long they run.
UPDATE work SET total = (
  SELECT CAST(f.value ->> 'value' AS INTEGER) FROM work_extra e, json_each(e.json) f
  WHERE e.work_id = work.id AND e.kind = 'facts' AND f.value ->> 'key' = 'runtime' AND f.value ->> 'value' GLOB '[1-9]* min')
WHERE media_type IN ('movie','music','video');
UPDATE pass SET done = (SELECT total FROM work WHERE id = work_id)
WHERE (SELECT total FROM work WHERE id = work_id AND media_type IN ('movie','music','video')) IS NOT NULL
  AND (finished_on IS NOT NULL OR id = (SELECT max(p.id) FROM pass p WHERE p.work_id = pass.work_id) AND EXISTS (SELECT 1 FROM work WHERE id = pass.work_id AND status = 'finished'));
-- The seal of Rotten Tomatoes, beside the number. Movies and series are asked for once more, for it and for the ratings that were not looked for before.
ALTER TABLE external_rating ADD COLUMN certified INTEGER NOT NULL DEFAULT 0;
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END
WHERE source IS NOT NULL AND media_type IN ('movie','series');
