<img src="src-tauri/icons/128x128.png" width="96" alt="">

# MyLarpList

A private, local tracker for 12 kinds of media: movies, series, anime, manga, books and more. It runs as a Windows desktop app (Tauri 2 + Svelte 5) and keeps your data on your own computer, in `%APPDATA%\dev.mylarplist.desktop`. It uses the internet only for the Sources you leave on; what is sent is listed below.

## What Stage 1 does

- Add a Work by hand: its Media Type, title, year, creator, synopsis, Topics and Status. Its cover is chosen on its page.
- Browse your list by Media Type as covers, a wall or a table, with a ribbon on each cover that shows its Status; filter it by Status, sort it or narrow it by Topic and Tag in the window of the funnel button, and search it with Ctrl+K.
- Change a Status right on the covers: click the ribbon and pick another one, or hold a cover, drag it and let it go over the Status you want.
- Group Works in Folders, inside one Media Type or in Everything: drag covers onto a Folder, or choose them in its window. Its name, color, icon (a drawing, a letter or an emoji) and picture are yours; without a picture, it shows the covers of what is inside.
- A film of anime, such as Your Name, is in Anime and in Movies. It is one Work, with one Score and one history, and counts once in Everything. Other animated movies are only in Movies.
- On a Work's page, set its Status and the dates of each Pass, give it a Score and write a short Review (500 characters). Everything saves as you type. The big Score, on the ticket and in Your score, is a field too: click it, type and press Enter.
- Keep as many Notes as you want on each Work, on a page of their own that opens from its page: sheets with text, post-its, pen, highlighter, arrows, shapes and photos (chosen, pasted or dropped). The photos stay in the covers folder and go into the backups
- Organize your thoughts on a Canvas, a sheet without edges that belongs to no Work: put Works from your list on it (their cover, title and Score stay up to date), tie them with arrows that follow them and take a word, gather them in named Groups, add Stickers, and write and draw as on a Note. Drag the background to move and turn the wheel to zoom. By the keyboard, Enter opens a Work, writes, or ties two pieces with the arrow tool; the arrow keys move a piece, and with Shift they change its size; C goes to its colors; +, - and 0 zoom. Keep as many as you want, each with a name and a card on the start of the Canvas page; they stay on your computer and go into the backups.
- Mark the volumes of a manga that you own, and follow the edition you buy: the Japanese one, or the one of Brazil, of Portugal or in English. The shelf shows which volumes are already out there and when the next one comes, and Update asks again.
- Link two Works of your list that belong together, such as a book and its movie. The link shows on both pages.
- Mark the next episode, chapter or issue with the +1 of each Work on Home and on Progress, or with − and + on its page. Choosing an episode there also marks everything up to it.
- Show every Score in the Score Format you choose (0 to 10, 0 to 100, percentage, letters or stars), with its Tier. Tiers can be added and removed, and you choose the name, the color and where each one starts.
- Make a backup copy at the first start of each day, or whenever you ask, and restore one from Settings.
- Light and dark themes, and every screen works from the keyboard.
- Shortcuts from anywhere: Ctrl+S hides the menu and brings it back, Ctrl+K searches, Ctrl+N adds a Work by hand, Ctrl+1 to Ctrl+8 open the pages of the menu and Alt+1 to Alt+9 its types, in the order you gave them, Ctrl+, opens Settings, Ctrl+Z undoes what the last notice says, and Alt with the arrows goes back and forward. They work with the menu hidden too, and it stays hidden the next time you open the app. The list is in Settings, under "Menu and pages".

## What Stage A adds

- A Home that shows, in this order, what you can continue, what is popular now, what is suggested from your scores, what is new in your list, a row of its own for each Media Type with something in progress, what you finished last, and what you planned with the best public score first. A side menu in two islands that you can reorder, hide and move to the other side.
- Progress (chapters, episodes, pages) on each Work, and a Progress page that shows how much is left, also in time, or that you are caught up with what is still coming out. The hours of a game are only written down, if you want: no total, and "I finished it" says when it is over.
- Tags with colors, and Collections of Works in an order you choose.
- A score and a short review for each episode, volume, act, chapter, issue or track (a manga switches between volumes and chapters, a book between acts and chapters), seen as a grid, wrapped, on a timeline or in a list. Choose one and type its score; Enter goes back to where you choose the next.
- A Journal of what you finished, dropped, scored and reviewed, day by day.
- A Statistics page that opens with the hours you spent and with how many different Works, for this year, the last 12 months, any year or all time, of every type or of one. Under it are your daily average, your Completion, your average score, your busiest day and your current streak, and each but the busiest day opens a window with more: where your hours go, what is left of every title, what you score highest, and the streak of each type. Then come every day of the year at a glance, your highlights, top content and top interests, the story of each month, the people behind what you saw and read, when you are active, and your scores. It also shows your Time Spent, how your scores compare with the public, how you scored each season, and the same story in two formats when you linked two Works.
- Time Spent: how long each Work took. The time you type wins; without it, the length the Source gives; without that, an Estimate, always written with "about". The numbers behind the Estimates are in Settings, Appearance.
- Your Score beside your review, and under them the ratings of each site, with the critics and the audience of Rotten Tomatoes apart and a picture for each: a tomato, a splat, a full or a tipped bucket of popcorn, and a seal when the site certified it. The pictures were drawn for this app. You choose which ratings you see, there or in Settings, Scores.
- Everyone in the cast and the crew opens a window with their photo and the Works of your list they are in.
- Settings in tabs, with themes: Dark, Light, Catppuccin, Dracula, Nord, Gruvbox, your own, and theme files to import and export.
- Seven more types: comics, music, games, podcasts, audiobooks, board games and videos. They start turned off; turn them on in Settings, Menu and pages. Each has its own Sources.

## What Stage B adds

Stage B1 adds the Sources tab in Settings: the list of every known Source, which types each one serves, and the order they are tried in for each type. Stage B2 adds searching and adding Works from a Source. Stage B3 adds Catalogs. Stage B4 adds Sync and the check at open.

- The search text is sent only when you press Enter or a button of the search, such as Show more, or go back to a search that was still waiting for an answer. It is never sent while you type.
- When you open a search result or add a Work, the Work's codes (such as its TMDB or IMDb id) and the address of its cover are sent to the other ready Sources, to fill in what is missing. External ratings and the Source are shown on the Work's page.
- A video is found by pasting its YouTube link in the search. Such a link is searched only among videos.
- Adult works are hidden in search and in Discover by default. The switch is in Settings, Sources, "Show adult works in search and in Discover".
- A list of 100 well-known Works (20 for each of movies, series, anime, manga and books) can be checked against the real Sources. It uses the internet, so it never runs with the normal tests. Run it on purpose, from the repository folder:

  ```
  cargo test --manifest-path src-tauri/Cargo.toml known_works_are_found_live -- --ignored --nocapture
  ```

  It prints the Works it did not find and fails if more than 10% are missing. It uses only the Sources that need no key. To also check movies, set your own TMDB key in that terminal first (`$env:MYLARPLIST_TMDB_KEY = "..."` in PowerShell); otherwise movies are skipped. It never reads the Windows Credential Manager.

### Catalogs

A Catalog is a file of titles kept on your computer, so that a search is also answered here. Every ready Source still gets the search text, and answers in a row of its own. There is one for each of these Sources:

| Catalog | Types | Download |
|---|---|---|
| IMDb | movies and series | about 825 MB, with the Brazilian and Portuguese titles (1.1 GB more for cast and crew names, if you choose them) |
| Open Library | books | about 3.4 GB |
| manami | anime | about 60 MB |
| VNDB | visual novels, among the games | about 196 MB |
| Podcast Index | podcasts | about 1.9 GB, and about 8.7 GB free on the disk while it is built |

- Nothing is downloaded until you press Download on the Source's card in Settings, Sources (or on the offer that appears when you turn a type on). The IMDb files are for personal, non-commercial use only.
- Catalogs are kept in the `catalogs` folder of the data folder. They are not in a backup or an export, and each one can be deleted on its card.
- The files of VNDB and of the Podcast Index also have things about people, such as votes, lists, and the names of who owns a feed. The app does not keep them, nor the addresses of the feeds.
- The Podcast Index marks which podcasts have strong language, not which are for adults, so the app marks none of them as adult.
- With a Catalog, a search runs on your computer and the search text also goes to every ready Source of the type, in the order you set, each with a row of its own. A Source that fails says why, with a Try again button, and the ones after it are still asked. The screen says after each search where its text went.
- A live Source with more results than its first page has a Show more button under its row. Each press asks only that Source for the next page of the same text.
- A Catalog you downloaded renews itself when the app opens: IMDb, VNDB and the Podcast Index at most once a week, Open Library once a month, and manami never (it no longer changes). Turn this off in Settings, Sources, "Refresh downloaded Catalogs when the app opens". A Source that is turned off is never renewed. An IMDb renewal downloads its files whole again, about 825 MB a week (more with cast and crew names), and so does the Podcast Index, about 1.9 GB a week. An IMDb Catalog downloaded before it had the Brazilian and Portuguese titles gets them at its next renewal, or when you press Update on its card.

### Discover

Discover is a page to look through the Works of each Media Type you use, without typing anything. It has three parts: Browse, Suggestions and New releases.

**Browse**

- With no filter, Browse opens with your queue: 12 Suggestions, seen one at a time. Next passes one over without hiding it: it stays out of the queues for about a month, and then may come back. At the end you can start another queue. One you do not finish is made again after 7 days, and a finished one on the next day.
- Under it come rows of covers: New for you, more Suggestions, "Because you liked" a Work, new releases, what is popular of each type, the best rated, and up to two genres you like. A row with nothing to show is left out.
- The funnel button opens one window with everything Browse can be filtered by: check any media types, genres and decades, and choose the order. Decades need the IMDb Catalog. A line in the window says which of the types have such a list, and what is in use stays on the page, each with its own way out.
- One type is a large grid that grows as you go down. Several types with a genre, a decade or Best rated share one grid, one Work of each in turn. Only the genres the Sources have are offered. Comics and videos have no such lists.
- The best rated come from TMDB, MyAnimeList, Kitsu, Open Library, IGDB, Steam or the IMDb Catalog.
- What is popular comes from the first ready Source that has such a list, in the order you set: TMDB (movies and series, with a key), Kitsu or MyAnimeList (anime and manga), Open Library (books, which takes a few seconds), IGDB, Steam or VNDB (games), MusicBrainz with ListenBrainz (music), Apple (music, podcasts and audiobooks) and BoardGameGeek (board games, with a key). While TMDB is not ready, the IMDb Catalog gives the movies and the series from your computer, with its most voted Works.
- With the IMDb or the Open Library Catalog on your computer, movies, series and books can also be seen from A to Z: the 5,000 best known, with a bar of letters. "The" and "A" do not count, and a letter starts the list at it.
- A Work already in your list stays in its place, with its status and score. The others have Bookmark (adds as Planned), Add to list and Hide from Discover, all with Undo. A hidden Work leaves Discover and the Home. Settings, Menu and pages, "Not interested" shows the hidden ones and brings them back.
- The lists are asked for when you open the page, and kept until the program closes, you open Settings, or another Source or Catalog is ready to answer.

**Suggestions**

- They start when three Works have a score. Works finished in the last 90 days count twice. The order, the reasons and the Warnings are made on your computer, and a new score changes them at once.
- Each Suggestion says why it is there, such as "You gave Salt Harbor 9.5 and Hollow Lantern 9.0."
- A Warning says that you usually give low scores to one of its genres. Suggestions with a Warning come last, at most one in five. Both the Suggestions and the ones with a Warning can be turned off in Settings, Menu and pages.
- Your Sources are asked for candidates once a day, or when you press Ask again now, with the codes of up to five Works of each type that you scored 8.0 or more and, for each type, the names of up to four genres you like, such as "horror". When one of them does not answer, they are asked again the next time the app opens. Only the genres of the app are sent, never a topic you made. Your scores are never sent.

**New releases**

- Movies in theaters and coming soon (TMDB), series premieres (TVmaze or TMDB) and new seasons (TVmaze), the anime of this season and the next (Kitsu or MyAnimeList), new manga and new chapters (MangaDex), games (Steam or IGDB) and the books people are reading this week (Open Library, which has no list of new ones). Comics, videos, podcasts, audiobooks and board games have no such list.
- Music shows the new albums of the last 30 days by artists in your list. ListenBrainz sends the same list to everyone and the artists are looked up on your computer, so their names are not sent.

**New for you**

- When a Work you finished gets more since, such as a new season or the sequel of an anime, it shows in Discover and in the Home. Its status does not change by itself. The X removes the news, and it does not come back.
- Sequels of anime come from Kitsu, which is asked about them once a week, in the check at open.

### Sync and the check at open

- The Sync button on a Work's page fetches the Work again from its Source and says what changed, such as "2 new episodes" or "Nothing new". It brings the release state, the latest episode or chapter, the total and the external ratings up to date, fills in the original title, year, creator or synopsis only where they are empty, and brings back a missing cover ("Cover added"). It never changes your score, review, status, progress, dates, topics, tags or collections, and never replaces a cover you chose.
- When the app opens, Works from a Source are checked in the background, one at a time, the most overdue first: series, anime, manga and podcasts still coming out every day, books, comics, music and audiobooks every 7 days, Works not out yet every 3 days, and Works that ended, movies, games and videos every 30 days. A series you finished is checked every 7 days when it comes from TVmaze or TMDB, to tell you of a new season. Dropped Works are not checked, except to renew what came from TMDB once it is 150 days old. When a Source or a picture does not answer, the Work is checked again the next day the app opens. The first check after an update may fetch every Work that has a Source again, so a Source with a daily limit, such as MDBList, may run out for that day; the Works it left out are asked again the next day. Turn this off in Settings, Sources, "Check for news when the app opens".
- When you save a key, the Works of the types its Source serves are checked again at once in the same way, so they get the covers, the cast and the ratings the key brings. TMDB is asked at most five times per second; you can go on using the app. With the check turned off, only the Sync button does this.
- IMDb gives no pictures. While TMDB has no key, a search and the page of a movie that came from IMDb say so, with a button that opens the place for the key.
- The check sends only the Works' codes, and only to the Sources that are on. It also asks TVmaze and TMDB for their lists of what changed lately, so a Work that did not change needs no call. Those lists carry nothing of yours. The check relies on them, so a show nobody edited since its last episode aired may wait for a later check; pressing Sync always fetches.

What leaves your computer from stage B on:

- Of what a Catalog finds, only the code of a result that shows on the screen leaves your computer, to bring its cover: one ready Source gets it (TMDB, TVmaze or Wikipedia an IMDb id, Kitsu its own id, Open Library its own id). The covers of visual novels and of podcasts come in one call for each search, with the codes of all the results that the Catalog found: VNDB gets its own ids, and Apple gets the Apple ids that the Podcast Index knows. With none ready, nothing is sent and the cover is drawn. Downloading a Catalog talks only to the site that keeps its files: that of IMDb, VNDB or the Podcast Index, openlibrary.org and archive.org for Open Library, and GitHub for manami.
- Only the search text (when you press Enter or a button of the search, such as Show more, or go back to a search that was still waiting), Work codes (such as an IMDb or TMDB id), and the address of a cover or of a result's thumbnail, and only to the Sources that are on. A Sync and the check at open send only Work codes, the address of a missing cover and what the next line tells; the TVmaze and TMDB lists of what changed are asked only for a span of days. Open Library covers come through archive.org. The topics of a Work are not sent, and the genres that Discover sends are told below. Your scores, reviews, statuses, dates, name and e-mail are never sent.
- Some Sources have no code in common with the others. To complete a Work, they get its title, and NeoDB also who made it, as the first Source wrote them, never as you changed them: NeoDB (books, music, games and podcasts), Steam and IGDB (games), MangaDex (manga), and Wikidata (comics, books, audiobooks and music). A Work you added by hand is never sent.
- When Sources give more than one synopsis, a Work keeps the one in Portuguese, unless it is under 500 characters and the one in English says at least twice as much.
- Wikipedia gives a synopsis, a cover, the people and the scores of the critics to a Work that the other Sources left without them, or with a synopsis under 500 characters. It also answers a search for games, comics and board games, and for movies while TMDB has no key and the IMDb Catalog is not on this computer or found nothing. The text is the article's synopsis section, never its plot; how the article starts only fills an album, or a Work with no other synopsis. Wikidata gets the Work's code (such as its IMDb, Steam or MusicBrainz id) and answers with its article; only a search of those four types also sends its text. It needs no key and can be turned off like any Source. The page of the Work links the article the text came from (CC BY-SA 4.0).
- Discover asks for pages of popular, best rated or new Works, or of the genre you pick in Browse, or gets a cover by its code or address. Nothing else goes with it. The Suggestions are the exception: they send the codes of some Works you liked and the names of some genres you like, as told above, and nothing else. Turn them off and neither is sent.
- The Calendar and its Season view ask for a month, a season, or what is ahead. TMDB and Steam also get the country you chose for where to watch. Nothing of your list goes with it: what you have is matched on your computer.
- A few Sources ask others for part of a page: MusicBrainz takes the covers from the Cover Art Archive and the popular albums from ListenBrainz; Open Library asks BrasilAPI for a synopsis in Portuguese, with the ISBN; and the episodes of a podcast come from the feed of that podcast, on the server its makers chose. Turning the Source off turns these off too.
- The address of a photo of the cast or the crew, or of a service logo, goes to the Source that serves it (TMDB, TVmaze, Kitsu, VNDB, IGDB, Comic Vine, Open Library, or Wikimedia Commons for Wikipedia), only while that Source is on. The pictures are kept until the app opens again. A trailer opens in your browser.
- "Look up on Wikipedia" and "Look up on IMDb", in the window of a person, open a search for that name in your browser. The app sends no name by itself.
- The volumes of a manga come from the lists of Wikipedia, in Portuguese and in English. They are asked for by the name of the article, which Wikidata gives for the Work's code, when you open or add a result, Sync, press Update, or the app checks the Work.
- Only the Rust side of the app talks to the internet. The screen itself cannot.
- No key is required. A key only unlocks a Source that asks for one, or makes a type better. When you turn a type on, Settings says which key helps it.
- Keys can be pasted one by one, or read from a text file with one line for each Source, such as `TMDB_KEY=...`, `MDBLIST_KEY=...`, `MAL_CLIENT_ID=...`, `COMICVINE_KEY=...` or `BGG_TOKEN=...`. IGDB needs two lines, `IGDB_CLIENT_ID=...` and `IGDB_CLIENT_SECRET=...`. The file is only read, never copied or changed.
- A key you add is kept in the Windows Credential Manager. It is never written to the database, the settings, a backup or an export, and once saved it is never shown again.

The credits of the Sources in use are in Settings, Data. The page of a Work links to its own page at each site that knows it, under "On the web". How the Sources were chosen, and which were left out, is in [docs/research/2026-12-22-sources-for-all-twelve-types.md](docs/research/2026-12-22-sources-for-all-twelve-types.md) (in Portuguese).

## The Calendar

- The Calendar page shows the dates of your list as a month, as a list, or by Season, and the movies in theaters. One button, "Options", holds the view, what is shown, "Save for another calendar" and "New schedule": there the buttons of the types show or hide each one, and "Planned" shows or hides the Works you have not started. A number on it says how many of those are off. "Find a title", beside it, leaves only what has that text in its title, in the month on the screen. A click on a date opens the Work.
- A Schedule is a rule you make: some weekdays, every so many days, or one date, with an hour in any time zone, an end and a pause for a hiatus. It can belong to a Work or stand alone, such as a radio show. Its dates are worked out when they are shown, and daylight saving is respected in its zone and in yours.
- Dates with a dashed outline come from your Sources and are only expected: the episodes of a series, the day and hour an anime airs in Japan (shown in your time), and releases. Your own Schedule for a Work takes their place.
- The page of each Work says what comes next, and a Schedule can be made there too.
- No source tells until when a movie stays in theaters. "In theaters until", on the page of a movie and in the view "In theaters", takes the day your cinema gives, and the Calendar shows it as the last day.
- "Save for another calendar" writes the dates of the next 12 months to an `.ics` file that Google Calendar, Outlook or a phone can open. It is a copy of that moment: the file does not change by itself later. Nothing is sent anywhere. New releases of Works outside your list are not in it.

**In theaters**

- This view has only movies: what is in theaters now, and until when. The ones of your list come first, by who leaves first, and each takes its last day right there. The others can be added with one button.
- Without a city, it shows what opened in your country in the last 6 weeks (TMDB, with a key), and the movies whose last day you wrote.
- In Brazil you can choose your city, and in it the cinemas you go to: chains such as Cinemark, Cinépolis or Cineflix, the public ones of Spcine, or single cinemas. The list then has what those cinemas showed in the last week they told of, in how many of them each movie is, and how many stopped showing it, which is the best sign that it is about to leave.
- This comes from ANCINE, the film agency of Brazil, where the cinemas tell their sessions. It has no key. Nothing is asked before you press "Choose your city and cinemas"; then about 15 MB are read, and once a day the app looks for something new. Your city is not sent: what is read is the same for the whole country.
- It is about the past: the newest day is often 2 to 7 days ago, and some public cinemas tell theirs two weeks late, which the list says. A movie that opened after that day has a part of its own. Museums, universities and cultural centers often tell ANCINE nothing, so they are not there.
- Those you add yourself, in any country, with "Add a cinema": the auditorium of MASP, for example. You say which movies of your list are in it, there or on the page of a movie, and it can be chosen in the filters like any other. A movie leaves it when its last day goes by, or when you take it out.

**New releases**

- Besides your list, the Calendar shows what comes out on each day, in the months ahead and in the ones that went by: movies in theaters in your country, and those that open abroad and have no day here in the months on the screen, marked so (TMDB, with a key), premieres and new seasons of series (TVmaze, and TMDB with a key), premieres and weekly episodes of anime (Kitsu or MyAnimeList), new volumes of manga in English (MangaBaka), games (Steam, VNDB, and IGDB with its keys) and albums (ListenBrainz, through MusicBrainz).
- "New releases" turns all of it on or off, and a type that is turned off hides its releases too. What you choose is kept. Turned off, no Source is asked.
- Your own dates come first, in a frame. The releases follow without one, the best known first, up to 60 of each type in a month (of games, what is out and what is to come in turn), plus those of Works and artists in your list. A Work you hid from Discover or dropped does not show.
- Only what has an exact day shows: a game that is out "in 2027" is on no day. The episodes of an anime are a guess from today on, since a week may be skipped.
- What cannot be shown for lack of an honest Source: books, comics, podcasts, audiobooks, board games and videos, volumes of manga in Portuguese, and the chapters of manga. TVmaze and MangaBaka only look ahead, so past volumes are the ones the app saw, and past premieres of series need the TMDB key.
- The Sources are asked once a day for each month you open, or when you press Ask again now. A Source that you turn off no longer shows, and one that you turn on is asked on your next visit.

**Season**

- The Season view of the Calendar opens on the season of today, with the one before and the one after a click away. It shows the anime of the season (winter, spring, summer or fall) by format, with what goes on from the seasons before, and the manga that began in it: the best known of Japan, Korea and China. Any season can be opened, before or after this one, and sorted by popularity, day or title.
- Each cover counts down to its next episode, or to the day it begins: to the second when a Source gives the hour, and in days when it does not. Under it is the day in words. A Work without a known day says so.
- Anime comes from Kitsu or MyAnimeList, and manga from MangaBaka. No other type comes out in seasons; the others are on the Calendar.

## Import

Import brings your history from other services, through the files they export. Open it in Settings, Data, or on the card of a service in Settings, Sources, which says how to get each file.

- It reads the files of Letterboxd, MyAnimeList (and apps with the same format), Kitsu, Goodreads, StoryGraph, Hardcover, IMDb, Trakt, SIMKL, HowLongToBeat and BoardGameGeek, and the podcasts you follow, as OPML. Audiobookshelf gives no file: it is read from your own server, with its address and a key.
- Several files can be chosen at once, zipped or not. The same Work in two of them enters once, and the same day is not counted twice.
- Each Work is looked for in your list, and then in your Sources. Nothing is written until you review three groups: Matched (by a code, an ISBN, or the exact title with its year or author), In doubt (you choose the right one) and Not found (you add it by hand or leave it out).
- An import never makes a second copy of a Work and never changes what you recorded. It only fills what is empty and adds the times your list lacks. A backup is made just before it writes.
- Scores become 0 to 100. Dates, reviews and the times you saw it again come along. Lists become Collections and shelves become Tags, if you want. A row without a day does not enter the Journal.
- At the end, a report says what came in, what did not, and why.

What leaves your computer in an import: what a search sends, which is the title, year, author, ISBN and codes of each Work that was not matched for sure in your list, to the Sources that are on. A Source you turn off while the search goes on gets nothing more. Your scores, dates, reviews, tags and the names of your lists are never sent, and neither is the address of a podcast feed. The key of Audiobookshelf goes only to the server you typed, and is kept nowhere.

## Measurements

With 5000 Works of 3 Topics each, 300 of them with a 200 kB cover, measured by `node scripts/smoke.mjs --big` on the release build. The time of an action runs from the click or key to the next painted frame. Three runs each.

| | Before | After | Target |
|---|---|---|---|
| First card, first start of the day (makes the daily copy) | 2336–2349 ms | 1377–1432 ms | 2 s |
| First card, a later start the same day | 609–623 ms | 415–428 ms | 2 s |
| A Topic filter on | 45–47 ms | 28 ms | 100 ms |
| The same Topic off | 156–178 ms | 21 ms | 100 ms |
| The first letter of a search | 268–299 ms | 33–34 ms | 100 ms |
| Erasing it | 231–238 ms | 27–28 ms | 100 ms |
| Switching to the table | 770–821 ms | 32–33 ms | 100 ms |
| Back to a Work on the second page of the list, scrolled about 13 000 px | 1006–1046 ms | 40–41 ms | 100 ms |

Back was measured again on the old build for its row, because the first runs of that check failed before timing it.

The first start of each day includes making the daily copy: about 1 s of it with 300 covers of your own.

What changed: a long list draws 200 Works and adds the next 200 as you scroll or Tab near its end, and backups store covers without compressing them.

**Connections:** with that list open on a Work's page, Settings and the covers, `mylarplist.exe` and its six `msedgewebview2.exe` processes had no connection other than the smoke test's own `127.0.0.1:9333` debug port (`Get-NetTCPConnection` and `Get-NetUDPEndpoint`, read every 0.3 s). Without that port they had none.

**Installer:** `MyLarpList_0.1.0_x64-setup.exe`. The program inside it is 20.8 MiB. It is not signed.

## Requirements

- Node.js and npm
- Rust (stable, via rustup)
- Visual Studio Build Tools with the C++ workload
- WebView2 144 or newer, for the time zones of the Calendar. Windows keeps it up to date by itself.

## Commands

```
npm install
npm run tauri dev        # run the app with hot reload
npm run check            # type and accessibility checks
npm test                 # unit tests
cargo test --manifest-path src-tauri/Cargo.toml          # Rust tests
npx tauri build --no-bundle && node scripts/smoke.mjs   # build and smoke-test the real program
node scripts/smoke.mjs --big                            # the measurements above, on the last build
npx tauri build          # build the NSIS installer, in src-tauri/target/release/bundle/nsis/
```

The smoke test opens the real window with a temporary data folder and the WebView2 debug port 9333, so close MyLarpList before running it.
