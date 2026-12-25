# Notes for Stages 2 and 3

Status: ready-for-agent

- Stage 2: a table for source keys must stay out of the backup zip, with backup and restore using the same table-list function.
- Stage 2: no generated columns in tables that go into the zip (`pragma_table_info` omits them).
- Stage 2: restore reads every cover into memory before writing (backup.rs `read_zip`); stream them when the zip reader is touched.
- Stage 2: confirm whether OMDb gives per-episode ratings. The person creates the TMDB, OMDb and MyAnimeList accounts and pastes the keys; nobody else enters credentials for them.
- `ScoreInput`'s non-solo branch is kept for the Parts of Stage 3.
