<img src="src-tauri/icons/128x128.png" width="96" alt="">

# MyLarpList

**One list, and one way to score, for everything you watch, read, play and listen to.**

Movies, series, anime, manga, books, comics, music, games, podcasts, audiobooks, board games and videos, side by side, in a Windows app that keeps your list on your own computer.

## Try it now

**[Open the demo in your browser](https://hikaru-0gasawara.github.io/MyLarpList/)**. There is nothing to install and no account to make.

[![A list with the covers of movies, series, manga, podcasts and more, each with its status and its score](docs/images/everything.webp)](https://hikaru-0gasawara.github.io/MyLarpList/)

It is the real interface, filled with more than 100 works of all 12 types. The titles are real. The scores, reviews and dates are those of an example person, and the covers are drawn for the demo. Score things, move them around, change the theme: each visitor has a copy of their own, in the memory of the browser tab, and a reload starts over. What you type is sent to nobody, and nobody else sees it.

## Why it exists

If you like only movies, you are well served. If you like movies *and* anime *and* books *and* games, your taste ends up in pieces: films on Letterboxd or IMDb, critics on Rotten Tomatoes, anime and manga on MyAnimeList, books on Goodreads, games somewhere else, and the rest nowhere at all.

Each site has its own account, its own scale and its own idea of what counts. A 4 out of 5 in one and an 8 out of 10 in another never meet, and no site can answer simple questions such as "what was the best thing I saw this year?" or "what should I continue tonight?".

MyLarpList puts all of it in one place. A film and the book it came from sit in the same list, get a score on the same scale, and count in the same statistics.

## What it does

<table>
  <tr>
    <td width="50%"><img src="docs/images/work.webp" alt="The page of a series, with its status, its progress and a big score of 9.3"><br><b>Score anything.</b> A status, a score and a short review for every work.</td>
    <td width="50%"><img src="docs/images/episodes.webp" alt="A grid with a colored score for each episode of a series"><br><b>Go into the parts.</b> Score each episode, volume, chapter, issue or track.</td>
  </tr>
  <tr>
    <td><img src="docs/images/statistics.webp" alt="The statistics of a year: hours spent, averages, streaks and a square for each day"><br><b>See your year.</b> Hours, streaks, favorites and habits, of one type or of all.</td>
    <td><img src="docs/images/suggestions.webp" alt="Suggestions, each with the works and scores that explain it"><br><b>Find the next one.</b> Suggestions from your own scores, and each says why.</td>
  </tr>
  <tr>
    <td><img src="docs/images/calendar.webp" alt="A month with episodes, releases and personal schedules"><br><b>Know what is coming.</b> Episodes, releases and your own schedules.</td>
    <td><img src="docs/images/canvas.webp" alt="A board with works joined by arrows, notes and stickers"><br><b>Think on a canvas.</b> Works, arrows, notes, drawings and photos.</td>
  </tr>
</table>

**Keep your list**

- Mark each work as planned, in progress, finished or dropped, with dates, and log each time you see it again.
- Choose how scores look: 0 to 10, 0 to 100, percentage, letters or stars. The tiers have the names and colors you give them.
- Follow your progress in episodes, chapters, pages or hours, and see how much is left.
- Organize with folders, tags and ordered collections, and link related works, such as a book and its film.
- Write notes on a board of their own, with text, drawings and photos.

**Fill it without typing**

- Search more than 20 sources, such as TMDB, MyAnimeList, Open Library, MusicBrainz and Steam, and add a work with its cover, synopsis, cast and episodes.
- Compare your score with the ones of IMDb, Rotten Tomatoes, Metacritic, Letterboxd and others, on the same page.
- Bring your history from Letterboxd, MyAnimeList, Goodreads, IMDb, Trakt, HowLongToBeat, BoardGameGeek and more. You review everything before it enters your list.

**Look back and ahead**

- A journal shows what you finished, scored and reviewed, day by day.
- The statistics cover any year, or all of them: time spent, top genres, the people behind what you like, and how your scores are spread.
- Discover shows what is popular, what is new and what fits your taste.
- The calendar shows episodes, releases, the anime season and what is in theaters.

**Make it yours**

- Dark, light, Catppuccin, Dracula, Nord, Gruvbox, or a theme of your own.
- Turn on only the types you use. Movies, series, anime, manga and books are on from the start; the other seven wait in Settings.
- Reorder or hide the pages of the menu and the rows of the Home.
- Every screen works from the keyboard.

The [guide](docs/guide.md) explains each screen in detail.

## Your data is yours

- The list is a file on your computer, in `%APPDATA%\dev.mylarplist.desktop`. There is no account and no server.
- A backup is made on the first start of each day, and you can export the whole list at any time.
- Your scores, reviews, statuses and dates are never sent to anyone.
- The internet is used only for the sources you leave on, and you can turn off every one of them. The guide lists [exactly what is sent, and to whom](docs/guide.md#what-leaves-your-computer).

## Install it

There is no installer to download yet, so for now you build the app yourself, on Windows. You need:

- [Node.js](https://nodejs.org) with npm
- [Rust](https://rustup.rs) (stable)
- Visual Studio Build Tools with the C++ workload
- WebView2 144 or newer, which Windows keeps up to date by itself

```
npm install
npx tauri build
```

The installer is then in `src-tauri/target/release/bundle/nsis/`. It is not signed, so Windows may ask before it runs.

## Work on it

The app is made with Tauri 2 (Rust) and Svelte 5 (TypeScript).

```
npm run tauri dev        # run the app with hot reload
npm run demo             # run the demo in the browser, at http://localhost:1430
npm run check            # type and accessibility checks
npm test                 # unit tests
cargo test --manifest-path src-tauri/Cargo.toml          # Rust tests
npx tauri build --no-bundle && node scripts/smoke.mjs    # build and smoke-test the real program
node scripts/smoke.mjs --big                             # the measurements in the guide, on the last build
```

The smoke test opens the real window with a temporary data folder and the WebView2 debug port 9333, so close MyLarpList before running it.

The demo is the same Svelte code as the app. Only the Rust side is replaced, by a small backend in memory in [`demo/`](demo/). A command that is added to the app also needs an answer there, and `npm test` says when one is missing.

The demo has no server, no account and no key. The rule at the top of [`demo/index.html`](demo/index.html) makes the browser refuse every request that is not for the files of the page, so keep it when you add something there.

### Where the data of the demo comes from

The demo asks no site for anything. What it shows was looked up once, on December 26, 2026, and is kept in [`demo/public.json`](demo/public.json), so it is always that day in the demo.

- Names, days and ratings of the episodes of series: [TVmaze](https://www.tvmaze.com), under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). That part of the file has the same license.
- Anime and manga: [Kitsu](https://kitsu.app), [AniList](https://anilist.co) and [MangaUpdates](https://www.mangaupdates.com). Books: [Open Library](https://openlibrary.org). Albums: [MusicBrainz](https://musicbrainz.org).
- The rest of the days, and the ratings of IMDb, Rotten Tomatoes, Metacritic and OpenCritic: [Wikidata](https://www.wikidata.org) and [Wikipedia](https://en.wikipedia.org). Some of these are older, and the demo says from when.

The titles and the names belong to their owners, who have nothing to do with this project.

## License

[MIT](LICENSE)
