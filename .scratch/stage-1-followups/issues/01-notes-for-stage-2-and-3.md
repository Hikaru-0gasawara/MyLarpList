# Notes for Stages 2 and 3

Status: ready-for-agent

- Stage 2: the first real `002` migration needs a permanent test that restores a version-1 backup zip, covers included.
- Stage 2: a table for source keys must stay out of the backup zip, with backup and restore using the same table-list function.
- Stage 2: no generated columns in tables that go into the zip (`pragma_table_info` omits them).
- Stage 2: restore reads every cover into memory before writing (backup.rs `read_zip`); stream them when the zip reader is touched.
- Stage 2: confirm whether OMDb gives per-episode ratings. The person creates the TMDB, OMDb and MyAnimeList accounts and pastes the keys; nobody else enters credentials for them.
- Stage 3: the restore read-back must also cover `event.on_date` and `pass.finished_time` once the Journal reads them.
- Stage 3: adding a work as In progress leaves Started blank, and adding it as Dropped records no drop event; the Journal decides both.
- `ScoreInput`'s non-solo branch is kept for the Parts of Stage 3.
