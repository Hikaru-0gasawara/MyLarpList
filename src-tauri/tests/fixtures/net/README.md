# Recorded replies for tests

Tests never use the internet. They read the files in this folder through `crate::net::Recorded`.

Each file is one of two kinds. Write which one, and the date, in the list below.

- Invented from the Source's documentation.
- Fetched once from a Source that needs no key, with the app's own User-Agent.

A POST is written as one entry, `"POST <address> <body>"`: the address is redacted like any other, and the body is the exact JSON text sent. Headers are not matched.

No key, token or client id ever goes in this folder, not in a file and not in an address.

| File | Kind | Date |
| --- | --- | --- |
| `tvmaze-search-example.json` | Invented from the TVmaze documentation | 2026-12-06 |
| `tmdb-configuration-example.json` | Invented from the TMDB documentation (no key ever used) | 2026-12-06 |
| `tmdb-invalid-key-example.json` | Invented from the TMDB documentation (no key ever used) | 2026-12-06 |
| `myanimelist-search-example.json` | Invented from the MyAnimeList documentation (no key ever used) | 2026-12-06 |
| `mdblist-user-example.json` | Invented from the MDBList documentation (no key ever used) | 2026-12-06 |
