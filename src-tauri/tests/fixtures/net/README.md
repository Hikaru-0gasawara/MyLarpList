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
| `myanimelist-anime.json`, `myanimelist-manga.json`, `mangadex-manga-one-piece.json`, `mangaupdates-series-one-piece.json` | Changed by hand for stage B5, from each Source's documentation; the added fields were never fetched, and no key was ever used. The anime gained `popularity` (MyAnimeList's position by members, not `rank`, its position by score), `num_list_users`, `source`, `end_date`, `broadcast`, `average_episode_duration`, `rating`, and `alternative_titles.ja` with an invented synonym; its `status` became `finished_airing`, so its `end_date` counts as an end. The manga gained `end_date` and `alternative_titles.ja` with an invented synonym and an empty one. The MangaDex manga gained `originalLanguage` and an invented fourth `altTitles` entry; the MangaUpdates series gained `type`. `myanimelist-anime-airing.json` gained an `end_date` though it is still airing. Every MyAnimeList details reply now stands for the address with `fields=` the whole `DETAILS_FIELDS` | 2026-12-11 |
| `tmdb-find-movie-hand.json` | Written by hand from the TMDB documentation: a movie found by its IMDb code | 2026-12-19 |
| `search-more-hand.json` | Written by hand from each Source's documentation: an empty page that says, in the way of each Source, that there are more. Every first page of a search now also stands for the address with a page of 50 (20 for Kitsu) and its place (`page` or `offset`) | 2026-12-19 |
| `popular-more-hand.json` | Written by hand from the TMDB documentation: an empty page of a popular list that counts more pages than TMDB gives. The replies to a search also stand for the popular lists of TMDB, MyAnimeList, Kitsu and Open Library, which have the same shape | 2026-12-21 |

The fixtures below follow the official documentation of each keyed Source (TMDB: developer.themoviedb.org; MyAnimeList: myanimelist.net/apiconfig/references/api/v2; MDBList: docs.mdblist.com). They are written by hand, never fetched, and no key was ever used. The MDBList and MyAnimeList pages could not be read in full by the tool that wrote them, so the shapes are those of the documented fields as known; check them against a real reply when a key is at hand.

| File | Kind | Date |
| --- | --- | --- |
| `tmdb-search-movie.json`, `tmdb-search-tv.json`, `tmdb-movie-details.json`, `tmdb-tv-details.json`, `tmdb-find-tv.json` | Written by hand from the TMDB documentation (search, details with `append_to_response`, find by external id) | 2026-12-07 |
| `tmdb-search-obsessao-hand.json` | Written by hand from the TMDB documentation: a search by a Brazilian title, which finds a movie under its English title and an invented one | 2026-12-18 |
| `myanimelist-search-anime.json`, `myanimelist-search-manga.json`, `myanimelist-anime.json`, `myanimelist-manga.json` | Written by hand from the MyAnimeList API v2 documentation | 2026-12-07 |
| `mdblist-imdb-movie.json` | Written by hand from the MDBList documentation (ratings by IMDb code) | 2026-12-07 |
| `tmdb-tv-details-pt.json` | Written by hand from the TMDB documentation: a series with a Brazilian Portuguese overview, a title that differs from TVmaze's and votes, for the order tests | 2026-12-07 |
| `wikidata-refused-hand.json` | Written by hand: a question that Wikidata refuses, here for its length. |
| `openlibrary-editions-hand.json`, `wikidata-busy-hand.json` | Written by hand: the editions of a book in Portuguese, one with a prize at its end and one really in English, and an answer of Wikidata that is too busy | 2026-12-22 |

The Sources of games, music, podcasts, audiobooks, videos, comics and board games, and what Wikipedia gives. No key was ever used.

| File | Kind | Date |
| --- | --- | --- |
| `comicvine-search-hand.json`, `comicvine-volume-hand.json`, `comicvine-volume-bare-hand.json`, `comicvine-issues-hand.json`, `comicvine-issue-hand.json`, `comicvine-characters-hand.json` | Written by hand from the Comic Vine documentation, all works and people invented, no key ever used | 2026-12-22 |
| `comicvine-invalid-key-hand.json` | Written by hand from the answer to a call without a key (HTTP 401, status_code 100) | 2026-12-22 |
| `gcd-search-watchmen.json` | Fetched once from `https://www.comics.org/api/v2/series/?search=watchmen&page_size=50&format=json`, no key, cut to 3 results and the fields read (it stands for the address with page=1) | 2026-12-22 |
| `gcd-series-watchmen.json` | Fetched once from `https://www.comics.org/api/v2/series/3172/?format=json`, no key, cut to the fields read | 2026-12-22 |
| `gcd-issues-watchmen.json` | Fetched once from `https://www.comics.org/api/v2/issues/?series=3172&variant_of=false&page_size=200&format=json`, no key, cut to the fields read, the signature taken off each cover address | 2026-12-22 |
| `gcd-issue-watchmen.json` | Fetched once from `https://www.comics.org/api/v2/issues/41815/?format=json`, no key, cut to three stories and the fields read, notes and first lines left out, cover signature taken off | 2026-12-22 |
| `gcd-series-one-hand.json`, `gcd-issue-one-hand.json` | Written by hand, an invented Brazilian one-shot with no number, an unknown writer and a synopsis in Portuguese | 2026-12-22 |
| `gcd-series-volumes-hand.json`, `gcd-issues-volumes-hand.json` | Written by hand, an invented series that counts from one again in its second volume, with a second printing and an annual | 2026-12-22 |
| `boardgamegeek-search-hand.xml`, `boardgamegeek-things-hand.xml`, `boardgamegeek-thing-hand.xml`, `boardgamegeek-thing-bare-hand.xml`, `boardgamegeek-hot-hand.xml` | Written by hand in the shape of the XML API2, all games and people invented, never fetched, no token ever used | 2026-12-22 |
| `steam-search-hades.json` | Cut from a real reply (Hades II and Hades); the soundtrack at the end was added by hand | 2026-12-22 |
| `steam-search-adult-hand.json` | Written by hand in the shape of the real reply, one adult game with only a picture that lies down | 2026-12-22 |
| `steam-search-many-hand.json` | Written by hand, 52 invented games to test the pages and two with the same name; the total is a real one | 2026-12-22 |
| `steam-item-hades.json` | Cut from the real record of Hades; the description in Portuguese was replaced by an invented sentence | 2026-12-22 |
| `steam-page-hades.json` | Cut from the real store page data of Hades; the description in English was replaced by an invented sentence | 2026-12-22 |
| `steam-item-hand.json` | Written by hand, a game not out yet with almost nothing known | 2026-12-22 |
| `steam-item-gone.json` | Written by hand in the shape of the real answer for a game that is not in the store | 2026-12-22 |
| `igdb-token.json` | The example reply of the IGDB documentation, with its example token | 2026-12-22 |
| `igdb-search-hand.json`, `igdb-game-hand.json`, `igdb-game-bare-hand.json`, `igdb-game-none.json`, `igdb-external-hand.json`, `igdb-external-two-hand.json` | Written by hand from the IGDB documentation, all games, people and texts invented | 2026-12-22 |
| `vndb-search-ever17.json` | Cut from a real reply (two novels); two invented ones added by hand, one with an explicit picture and one with none, and `more` set to true | 2026-12-22 |
| `vndb-vn-ever17.json` | Cut from the real record of v17; the description was replaced by an invented one with the same codes, and three tags were added by hand | 2026-12-22 |
| `vndb-characters-ever17-hand.json` | Four characters cut from the real reply, put in another order, and one invented with a violent picture | 2026-12-22 |
| `vndb-releases-ever17-hand.json` | Written by hand in the shape of the real reply, with a trial, a collection and invented Steam codes | 2026-12-22 |
| `vndb-vn-hand.json` | Written by hand, a novel not out yet with an explicit cover | 2026-12-22 |
| `vndb-none.json` | Written by hand, an answer with no result | 2026-12-22 |
| `neodb-search-dune.json` | Three items from two searches at `https://neodb.social/api/catalog/search` (Dune, category book), cut to the fields read; every description replaced by an invented sentence | 2026-12-22 |
| `neodb-search-elden-ring.json` | Two items from the same address (Elden Ring, category game), cut; descriptions invented | 2026-12-22 |
| `neodb-book-dune.json` | The second item of neodb-search-dune.json on its own, standing for `https://neodb.social/api/book/3wi4lNRcX82hZWR1AterGw`; description invented | 2026-12-22 |
| `mangabaka-series-attack-on-titan.json` | From `https://api.mangabaka.org/v1/series/4024`, cut; description invented, scores of other sites set to 1, and start_date_is_estimated set to true by hand | 2026-12-22 |
| `mangabaka-source-one-piece.json` | From `https://api.mangabaka.org/v1/source/manga-updates/pb8uwds`, cut; also stands for the MyAnimeList and Kitsu addresses; description invented, scores of other sites set to 1 | 2026-12-22 |
| `mangabaka-search-hand.json` | Put together by hand from the real entries of One Piece and Berserk, cut to the fields a search reads | 2026-12-22 |
| `mangabaka-merged-hand.json` | Written by hand from the site's documentation of merged entries | 2026-12-22 |
| `mangabaka-none.json` | The site's reply to a code it does not know | 2026-12-22 |
| `brasilapi-isbn-1984.json` | From `https://brasilapi.com.br/api/isbn/v1/9788535914849?providers=cbl`, cut; synopsis replaced by an invented sentence | 2026-12-22 |
| `brasilapi-isbn-bare.json` | From `https://brasilapi.com.br/api/isbn/v1/9788533613409?providers=cbl`, cut; it really has no synopsis | 2026-12-22 |
| `openlibrary-editions-1984.json` | Real titles and ISBNs of editions of 1984, put together by hand; keys invented | 2026-12-22 |
| `openlibrary-work-authors-hand.json`, `openlibrary-extra-authors-hand.json`, `openlibrary-authors-hand.json` | Written by hand; only Frank Herbert, his key and his photo number are real | 2026-12-22 |
| `musicbrainz-search-dark-side.json` | Fetched from musicbrainz.org/ws/2/release-group (search), cut to the fields read; an audiobook row and a broadcast row added by hand | 2026-12-22 |
| `musicbrainz-group-ok-computer.json` | Fetched from musicbrainz.org/ws/2/release-group/b1392450-e666-3926-a536-22c65f834433, cut; a promo release dated 1997-04 added by hand | 2026-12-22 |
| `musicbrainz-release-ok-computer.json` | Fetched from musicbrainz.org/ws/2/release (the release of that album), cut to 3 tracks and the fields read | 2026-12-22 |
| `musicbrainz-popular.json` | Fetched from api.listenbrainz.org/1/stats/sitewide/release-groups, cut; a "Single Example" added by hand | 2026-12-22 |
| `musicbrainz-popular-years.json` | Fetched from api.listenbrainz.org/1/metadata/release_group, cut; the row of "Single Example" added by hand | 2026-12-22 |
| `musicbrainz-group-bare-hand.json`, `musicbrainz-release-bare-hand.json` | Written by hand, an album that lacks almost everything | 2026-12-22 |
| `itunes-search-podcast.json` | Fetched from itunes.apple.com/search?media=podcast (country BR), cut to 3 results and the fields read | 2026-12-22 |
| `itunes-search-audiobook.json` | Fetched from itunes.apple.com/search?media=audiobook (country US), cut to 3 results | 2026-12-22 |
| `itunes-podcast.json` | Fetched from itunes.apple.com/lookup?id=381816509&entity=podcastEpisode, cut to the show and 3 episodes; trackCount changed by hand from 1750 to 7 | 2026-12-22 |
| `itunes-audiobook.json` | The record of Quincas Borba (1755177210) from an itunes.apple.com audiobook search, cut; the description replaced by an invented one with HTML | 2026-12-22 |
| `itunes-none.json` | The empty answer of itunes.apple.com/lookup, written by hand | 2026-12-22 |
| `itunes-popular-podcasts.json`, `itunes-popular-audiobooks.json` | Fetched from rss.marketingtools.apple.com (br/podcasts and us/audio-books), cut to 3 rows | 2026-12-22 |
| `itunes-feed-hand.xml` | Written by hand in the shape of the NerdCast feed; description, hosts and guest invented, real episode titles and dates | 2026-12-22 |
| `librivox-search-dracula.json` | Fetched from librivox.org/api/feed/audiobooks (title=^dracula), cut to 3 books and the fields read | 2026-12-22 |
| `librivox-search-assis.json` | Fetched from the same address (author=assis), cut to 2 books | 2026-12-22 |
| `librivox-audiobook.json` | Fetched from the same address (id=13988&extended=1), cut to 3 sections; description invented, the reader of section 3 changed by hand | 2026-12-22 |
| `librivox-bare-hand.json` | Written by hand, a book that lacks almost everything | 2026-12-22 |
| `youtube-video.json` | Written by hand in the shape of the real oEmbed answer for jNQXAC9IVRw, with its real title and channel | 2026-12-22 |
| `kitsu-castings-hand.json`, `kitsu-staff-hand.json` | Written by hand in the shape of Kitsu's replies: voices with characters, and the people who made an anime, all invented | 2026-12-22 |
| `mangadex-title-hand.json` | Written by hand: a manga whose titles come in several languages | 2026-12-22 |
| `itunes-search-album-hand.json`, `itunes-album-hand.json` | Written by hand in the form of the replies of `https://itunes.apple.com/search` and `/lookup` for albums | 2026-12-22 |
| `wikidata-album-hand.json`, `wikidata-namesakes-hand.json` | Written by hand in the form of `wbgetentities` of Wikidata: an album with its codes, and two works with one name and one maker | 2026-12-22 |
| `wikipedia-wide-hand.json`, `json-list-hand.json` | Written by hand: a page whose picture lies down, and JSON that is a list where an object is due | 2026-12-22 |
| `wikidata-item-hand.json`, `wikidata-names-hand.json`, `wikidata-search-hand.json`, `wikidata-search-empty-hand.json`, `wikidata-photos-hand.json`, `wikidata-anime-hand.json`, `wikidata-game-hand.json`, `wikidata-games-hand.json`, `wikidata-search-games-hand.json`, `wikidata-search-comic-hand.json`, `wikidata-comics-hand.json` | Written by hand in the shape of Wikidata's replies: a work with its codes, people, photos, facts and scores, the names of the items it points to, and searches with and without a result | 2026-12-22 |
| `wikipedia-en-hand.json`, `wikipedia-pt-hand.json`, `wikipedia-pt-logo-hand.json`, `wikipedia-pictures-hand.json`, `wikipedia-boxes-hand.json` | Written by hand in the shape of Wikipedia's replies: invented articles in English and in Portuguese, one with only a logo as its picture, the pictures of a search, and the boxes of a game with the scores of the critics | 2026-12-22 |
| `kitsu-season.json` | Fetched from kitsu.app/api/edge/anime (the season fall 2026, with the categories), cut to 3 anime and the fields read | 2026-12-22 |
| `kitsu-sequels.json` | Fetched from kitsu.app/api/edge/anime (filter[id] of two anime, with mediaRelationships.destination), cut to a few relations | 2026-12-22 |
| `mangadex-recommendation.json`, `mangadex-alike.json` | Fetched from api.mangadex.org/manga/801513ba-a712-498c-8f57-cae55b38cc92/recommendation and /manga (ids[]), cut to 2 manga; the rows of the first turned around by hand | 2026-12-22 |
| `tvmaze-full.json` | Fetched from api.tvmaze.com/schedule/full, cut to 5 episodes and the fields read | 2026-12-22 |
| `openlibrary-subject-hand.json` | Written by hand: books of a subject, one that has it only after four others, one without subjects | 2026-12-22 |
| `openlibrary-trending.json` | Fetched from openlibrary.org/trending/weekly.json, cut to 2 books | 2026-12-22 |
| `musicbrainz-fresh.json` | Fetched from api.listenbrainz.org/1/explore/fresh-releases, cut to 4 releases and the fields read | 2026-12-22 |
| `steam-list.json` | Fetched from api.steampowered.com/IStoreQueryService/Query (with the tags), cut to 3 games and the fields read | 2026-12-22 |
| `igdb-similar-hand.json`, `myanimelist-alike-hand.json` | Written by hand: the works that IGDB and MyAnimeList take for alike to one | 2026-12-22 |
