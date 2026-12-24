# Catalog fixtures

Small samples written by hand in the documented format of each data file. They were never taken from the real data files, and no test downloads one. Each test compresses them with gzip into a temporary folder.

- `imdb/` (`title.basics`, `title.ratings`, `title.episode`, `title.akas`, `name.basics`, `title.principals`): used by the tests in `src/catalog/imdb.rs`, and through its helper by the tests of `src/catalog/build.rs`.
- `openlibrary/` (`ol_dump_authors`, `ol_dump_works`, `ol_dump_ratings`): used by the tests in `src/catalog/openlibrary.rs`. Tab-separated; the ratings separator and the author JSON shapes are assumed, not verified.
- VNDB and the Podcast Index have no file here: `src/catalog/vndb.rs` and `src/catalog/podcastindex.rs` make theirs in the tests, as archives (`sample`), with invented works.
- `manami/anime-offline-database.jsonl`: used by the tests in `src/catalog/manami.rs`. Plain JSON lines, first line is metadata; the metadata fields are assumed.
