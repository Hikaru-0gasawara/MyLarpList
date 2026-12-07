# Catalog fixtures

Small samples written by hand in the documented format of each data file. They were never taken from the real data files, and no test downloads one. Each test compresses them with gzip into a temporary folder.

- `imdb/` (`title.basics`, `title.ratings`, `title.episode`, `name.basics`, `title.principals`): used by the tests in `src/catalog/imdb.rs`, and through its helper by the tests of `src/catalog/build.rs`.
