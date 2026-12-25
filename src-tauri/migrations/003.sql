-- What the app knows about each Source: the last check, a refused key, and the calls of the day.
-- No key is ever stored here; keys live in the Windows vault.
CREATE TABLE source_status (
  source TEXT PRIMARY KEY,
  checked_at TEXT,
  problem TEXT,
  auth_failed INTEGER NOT NULL DEFAULT 0,
  calls_on TEXT,
  calls INTEGER NOT NULL DEFAULT 0
);
