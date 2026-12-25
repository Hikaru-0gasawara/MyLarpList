ALTER TABLE work ADD COLUMN volumes_own INTEGER NOT NULL DEFAULT 0 CHECK (volumes_own IN (0,1)); -- the person said how many volumes there are, and no Source changes it
-- The Sources now give people with photos, scores of critics and facts that the works of the list did not get: each is looked at again.
-- One fetched today forgets that day, as in 010.
UPDATE work SET checked_at = NULL, fetched_at = CASE WHEN substr(fetched_at, 1, 10) = date('now','localtime') THEN NULL ELSE fetched_at END WHERE source IS NOT NULL;
