-- An anime film is among the anime and among the movies, and is still one work. `media_type` goes on saying which Sources know it and what its progress counts.
ALTER TABLE work ADD COLUMN anime_film INTEGER NOT NULL DEFAULT 0 CHECK (anime_film IN (0,1));
-- Of an anime, its format says so.
UPDATE work SET anime_film = 1
WHERE media_type = 'anime' AND EXISTS (SELECT 1 FROM work_extra e, json_each(e.json) f WHERE e.work_id = work.id AND e.kind = 'facts' AND f.value ->> 'key' = 'format' AND f.value ->> 'value' = 'Movie');
-- Of a movie, nothing here says that it is animation, so it is asked for once more, unless its language already tells that it is no anime. A dropped one is only asked for when it was never fetched.
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN status = 'dropped' OR substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END
WHERE source IS NOT NULL AND media_type = 'movie'
  AND NOT EXISTS (SELECT 1 FROM work_extra e, json_each(e.json) f WHERE e.work_id = work.id AND e.kind = 'facts' AND f.value ->> 'key' = 'language' AND f.value ->> 'value' <> 'ja' AND f.value ->> 'value' NOT LIKE '%Japanese%');
