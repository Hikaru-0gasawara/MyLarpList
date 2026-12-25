# Anime and manga come from open sources and MyAnimeList, not AniList

The first design used AniList for anime and manga because it needs no key. AniList's terms forbid using its API in apps that track lists, which is exactly what MyLarpList is, so it is out. Jikan, the free unofficial MyAnimeList mirror, stopped answering in late 2026. Anime and manga therefore work with no key through Kitsu (anime and manga, with characters and voice actors), MangaDex (covers and the latest chapters) and MangaUpdates (manga releases), plus the frozen manami file for searching older anime on the computer. The official MyAnimeList API needs a free Client ID that you create and paste into the app; with it, the app adds the official MyAnimeList score, related entries, recommendations and the broadcast day and time.

## Consequences

- Each Work still matches one MyAnimeList entry ([ADR 0002](0002-anime-follow-myanimelist-entries.md)); Kitsu and manami carry the MyAnimeList code across.
- Without a Client ID, the External Rating is Kitsu's or MangaUpdates', labelled as such; with one, it is MyAnimeList's.
- A Work keeps the codes of every Source that knows it, so switching Sources later does not lose it.
