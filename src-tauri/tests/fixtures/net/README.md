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
| `tvmaze-search-breaking-bad.json` | Fetched once from `https://api.tvmaze.com/search/shows?q=breaking%20bad`, no key, cut to 3 results and the fields read | 2026-12-07 |
| `tvmaze-show-breaking-bad.json` | Fetched once from `https://api.tvmaze.com/shows/169?embed%5B%5D=episodes&embed%5B%5D=crew`, no key; episodes cut to ids, crew cut to the Creators. On 2026-12-08 `_embedded.previousepisode` (only its id) and `status` were added by hand, never fetched, so it also stands for the same address with `&embed%5B%5D=previousepisode`. Also stands for the answer of `lookup/shows?imdb=tt0903747`, which redirects to this show | 2026-12-07 |
| `openlibrary-search-dune.json` | Fetched once from `https://openlibrary.org/search.json?q=dune&limit=20&fields=key,title,author_name,first_publish_year,cover_i`, no key, cut to 3 results | 2026-12-07 |
| `openlibrary-work-dune.json` | Fetched once from `https://openlibrary.org/works/OL893414W.json`, no key, cut to the fields read | 2026-12-07 |
| `openlibrary-extra-dune.json` | Fetched once from `https://openlibrary.org/search.json?q=key:/works/OL893414W&fields=author_name,first_publish_year,number_of_pages_median,ratings_average,ratings_count`, no key (the `key:` form works) | 2026-12-07 |
| `tvmaze-search-anime.json`, `tvmaze-show-messy.json`, `openlibrary-work-value.json`, `openlibrary-work-bare.json`, `openlibrary-extra-bare.json`, `openlibrary-extra-value.json`, `not-json-example.html` | Written by hand to cover Japanese animation, HTML and entities, a description given as `{ "value": ... }`, and a work with no year, cover or synopsis | 2026-12-07 |
| `kitsu-search-anime-one-piece.json`, `kitsu-search-manga-one-piece.json` | Fetched once from `https://kitsu.app/api/edge/<anime\|manga>?filter[text]=one%20piece&page[limit]=20` with `Accept: application/vnd.api+json`, no key, cut to 3 results and the fields read | 2026-12-07 |
| `kitsu-anime-one-piece.json` | Fetched once from `https://kitsu.app/api/edge/anime/12?include=categories,mappings`, same header, no key; categories cut to 5, mappings to `myanimelist/anime` and `anidb` | 2026-12-07 |
| `mangadex-search-one-piece.json` | Fetched once from `https://api.mangadex.org/manga?title=one%20piece&limit=20&includes[]=cover_art&includes[]=author&contentRating[]=safe&contentRating[]=suggestive`, no key, cut to 3 results and the fields read | 2026-12-07 |
| `mangadex-manga-one-piece.json`, `mangadex-stats-one-piece.json` | Fetched once from `https://api.mangadex.org/manga/a1c7c817-4e59-43b7-9365-09675a149a6f?includes[]=cover_art&includes[]=author` and `.../statistics/manga/<same id>`, no key, cut to the fields read (descriptions kept for `en` and `pt-br`) | 2026-12-07 |
| `mangaupdates-search-one-piece.json`, `mangaupdates-series-one-piece.json` | Fetched once from `POST https://api.mangaupdates.com/v1/series/search` with `{"search":"one piece","perpage":20}` and `GET .../v1/series/55099564912`, no key, cut to 3 results and the fields read | 2026-12-07 |
| `kitsu-search-hand.json`, `kitsu-manga-hand.json`, `mangadex-search-hand.json`, `mangadex-manga-hand.json`, `mangadex-stats-hand.json`, `mangaupdates-search-hand.json` | Written by hand to cover a light novel, adult works (flag, rating, genre, content rating), works with no English title, an English-only description, numeric `kt` and `mal` links, and a work with no statistics | 2026-12-07 |
| `tvmaze-show-no-image.json` | Written by hand: a show with an IMDb code and no image, so its cover comes from the Source that fills the gaps | 2026-12-07 |
| `tvmaze-show-no-name.json` | Written by hand: a show with no `name`, so the add is refused rather than saved without a title | 2026-12-07 |
| `tvmaze-show-other-imdb.json` | Written by hand from `tvmaze-show-breaking-bad.json`, with another `id` (1690) and another `externals.imdb` (tt7777777): a live Source whose IMDb code disagrees with the Catalog's | 2026-12-07 |
| `image-example.png` | A 1×1 PNG written by hand, the answer to every cover and thumbnail address in the order tests | 2026-12-07 |
| `kitsu-anime-tba.json`, `kitsu-anime-unreleased.json`, `kitsu-anime-upcoming.json`, `mangadex-aggregate-hand.json`, `mangadex-manga-cancelled.json`, `mangadex-manga-hiatus.json`, `mangaupdates-series-completed.json`, `myanimelist-anime-airing.json`, `myanimelist-anime-finished.json`, `myanimelist-anime-upcoming.json`, `myanimelist-manga-discontinued.json`, `myanimelist-manga-hiatus.json`, `tmdb-movie-canceled.json`, `tmdb-movie-changes.json`, `tmdb-movie-planned.json`, `tmdb-tv-canceled.json`, `tmdb-tv-changes-three-pages.json`, `tmdb-tv-changes.json`, `tmdb-tv-in-production-aired.json`, `tmdb-tv-in-production.json`, `tmdb-tv-pilot.json`, `tmdb-tv-planned.json`, `tmdb-tv-returning.json`, `tmdb-tv-season-gap.json`, `tmdb-tv-special-last.json`, `tmdb-tv-unknown-status.json`, `tvmaze-show-in-development.json`, `tvmaze-show-lost-episode.json`, `tvmaze-show-running.json`, `tvmaze-show-to-be-determined.json`, `tvmaze-updates.json` | Written by hand for stage B4 (release states, latest episode or chapter, lists of what changed), from each Source's documentation; never fetched, and no key was ever used. The same day `status` was added by hand to `kitsu-anime-one-piece.json` and `mangadex-manga-one-piece.json`, and `completed` to `mangaupdates-series-one-piece.json` | 2026-12-08 |
| `tmdb-tv-changes-two-pages.json`, `tmdb-tv-changes-page-2.json`, `kitsu-anime-finished-hand.json`, `mangaupdates-series-finished-hand.json` | Written by hand: a TMDB list of what changed read past its first page, a finished anime with an episode count, and a finished series not completely scanlated. The same day `status` (the status in the country of origin) was added by hand to `mangaupdates-series-one-piece.json` and `mangaupdates-series-completed.json` | 2026-12-10 |
| `tmdb-movie-details.json`, `tmdb-tv-details.json`, `tmdb-tv-in-production-aired.json`, `tmdb-tv-canceled.json` | Changed by hand for stage B5, from the TMDB documentation; never fetched, and no key was ever used. The movie gained a cast of 14 invented people (one with no `profile_path`, listed out of `order`), where to watch in BR and US with invented services, four videos (an official YouTube trailer, a teaser, an unofficial trailer and a Vimeo trailer), `runtime`, `original_language` and `production_companies`. The series gained `type`, `networks`, `episode_run_time`, `original_language` and `last_air_date`; the series in production and the canceled one gained only `last_air_date`. Every TMDB details reply now stands for the address with `append_to_response=external_ids,translations,credits,videos,watch/providers` | 2026-12-11 |
| `tvmaze-show-breaking-bad.json`, `kitsu-anime-one-piece.json` | Changed by hand for stage B5, from each Source's documentation; the added fields were never fetched. The show gained `_embedded.cast` with 4 invented people (one with an empty name, and one of the other three with no image), `ended`, `runtime`, `averageRuntime`, `schedule`, an invented `network` and `webChannel` (null). The anime gained `endDate` (null), `subtype`, `episodeLength`, `ageRating` and an invented `youtubeVideoId`. Every TVmaze show reply now stands for the address with `&embed%5B%5D=cast` | 2026-12-11 |

The fixtures below follow the official documentation of each keyed Source (TMDB: developer.themoviedb.org; MyAnimeList: myanimelist.net/apiconfig/references/api/v2; MDBList: docs.mdblist.com). They are written by hand, never fetched, and no key was ever used. The MDBList and MyAnimeList pages could not be read in full by the tool that wrote them, so the shapes are those of the documented fields as known; check them against a real reply when a key is at hand.

| File | Kind | Date |
| --- | --- | --- |
| `tmdb-search-movie.json`, `tmdb-search-tv.json`, `tmdb-movie-details.json`, `tmdb-tv-details.json`, `tmdb-find-tv.json` | Written by hand from the TMDB documentation (search, details with `append_to_response`, find by external id) | 2026-12-07 |
| `myanimelist-search-anime.json`, `myanimelist-search-manga.json`, `myanimelist-anime.json`, `myanimelist-manga.json` | Written by hand from the MyAnimeList API v2 documentation | 2026-12-07 |
| `mdblist-imdb-movie.json` | Written by hand from the MDBList documentation (ratings by IMDb code) | 2026-12-07 |
| `tmdb-tv-details-pt.json` | Written by hand from the TMDB documentation: a series with a Brazilian Portuguese overview, a title that differs from TVmaze's and votes, for the order tests | 2026-12-07 |
