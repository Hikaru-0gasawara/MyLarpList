import tmdbLogo from "../assets/tmdb-logo.svg";
import type { MediaType, SourceState } from "./types";

export type Give = {
  what: "search" | "details" | "cover" | "logo" | "backdrop" | "cast" | "score" | "releases";
  key: boolean;
};

export type SourceInfo = {
  id: string;
  name: string;
  blurb: string;
  types: MediaType[];
  roles: ("data" | "import")[];
  connect: "none" | "key" | "account" | "paid" | "optional";
  /** Why the app cannot use it, in a short sentence. */
  unavailable?: string;
  /** The stage in which the app starts talking to it; null when not planned. */
  arrives?: "B" | "C" | "D" | "E" | "F" | null;
  gives?: Partial<Record<MediaType, Give[]>>;
  keyLink?: string;
  keySteps?: string[];
  /** Its key has two halves, each with a field of its own: they are saved together, with ":" between them. */
  secret?: true;
  /** logo: the Source's own approved file, shown unchanged, only where its terms ask for it. */
  credit?: { text: string; link?: string; logo?: string };
  /** It answers only from its downloaded Catalog, as order.rs says. */
  catalogOnly?: true;
  /** What its Catalog has, when that is only a part of its type. */
  catalogPart?: string;
  /** Its history can be imported: how to get the file. `server`: it gives none, and is read at its address. */
  file?: { steps: string[]; link?: string; server?: true };
  /** A Source the app cannot use itself, whose data arrives through this one: its credit shows while this one is on. */
  creditVia?: string;
};

export type CardState = "ready" | "no_key" | "needs_key" | "attention" | "off" | "unavailable" | "later";
export type Mark = "works" | "key" | "failed" | "off" | "none";

type Extra = Partial<Omit<SourceInfo, "id" | "name" | "blurb" | "types" | "connect">>;

const data = (id: string, name: string, blurb: string, types: MediaType[], connect: SourceInfo["connect"], extra: Extra = {}): SourceInfo =>
  ({ id, name, blurb, types, roles: ["data"], connect, arrives: null, ...extra });

const imp = (id: string, name: string, blurb: string, types: MediaType[], connect: SourceInfo["connect"], extra: Extra = {}): SourceInfo =>
  ({ id, name, blurb, types, roles: ["import"], connect, arrives: null, ...extra });

const g = (what: Give["what"], key = false): Give => ({ what, key });

const SCREEN: MediaType[] = ["movie", "series"];

export const SOURCE_CATALOG: SourceInfo[] = [
  // The first ones the app used.
  data("tmdb", "TMDB", "Movies and series with posters, backdrops, logos and cast. For anime, the cast and where to watch.", [...SCREEN, "anime"], "key", {
    arrives: "B",
    gives: {
      movie: [g("search", true), g("details", true), g("cover", true), g("logo", true), g("backdrop", true), g("cast", true), g("releases", true)],
      series: [g("search", true), g("details", true), g("cover", true), g("logo", true), g("backdrop", true), g("cast", true), g("releases", true)],
      anime: [g("details", true), g("cover", true), g("cast", true)],
    },
    keyLink: "https://www.themoviedb.org/settings/api",
    keySteps: [
      "Create an account at themoviedb.org and confirm your email.",
      "On a computer, open your account settings and choose API.",
      "Ask for a Developer key, accept the terms and fill in the short form.",
      "Copy the API Key or the API Read Access Token and paste it here.",
    ],
    credit: { text: "This product uses the TMDB API but is not endorsed or certified by TMDB.", link: "https://www.themoviedb.org", logo: tmdbLogo },
  }),
  data("tvmaze", "TVmaze", "Series with episodes, cast, schedule and images.", ["series"], "none", {
    arrives: "B",
    gives: { series: [g("search"), g("details"), g("cover"), g("backdrop"), g("cast"), g("releases")] },
    credit: { text: "Series data from TVmaze, licensed CC BY-SA 4.0.", link: "https://www.tvmaze.com" },
  }),
  data("imdb", "IMDb", "Movie and series titles, episodes and ratings from the free data files.", SCREEN, "none", {
    roles: ["data", "import"],
    file: {
      steps: ["Sign in at imdb.com. Open Your Ratings and choose Export, and do the same on your Watchlist and on each list.", "Wait until each file is ready on the exports page, then download them. If the name of a file is only numbers and letters, rename it to the name of its list.", "Choose them all here at once."],
      link: "https://www.imdb.com/exports/",
    },
    arrives: "B",
    catalogOnly: true,
    gives: { movie: [g("search"), g("details"), g("score")], series: [g("search"), g("details"), g("score")] },
    credit: { text: "Information courtesy of IMDb (https://www.imdb.com). Used with permission.", link: "https://www.imdb.com" },
  }),
  data("mdblist", "MDBList", "Rotten Tomatoes, Metacritic and Letterboxd ratings for movies and series.", SCREEN, "key", {
    arrives: "B",
    gives: { movie: [g("score", true)], series: [g("score", true)] },
    keyLink: "https://mdblist.com/preferences/",
    keySteps: ["Sign in at mdblist.com.", "Open Preferences and find the API section.", "Generate the key and paste it here."],
    credit: { text: "Ratings from MDBList.", link: "https://mdblist.com" },
  }),
  data("myanimelist", "MyAnimeList", "Anime and manga with official scores, relations and recommendations.", ["anime", "manga"], "key", {
    roles: ["data", "import"],
    file: {
      steps: ["Sign in to MyAnimeList on the website and open the export page.", "Export the anime list, then the manga list: each one is a file.", "Choose both here. They can stay zipped. Files of other apps in the same format also work."],
      link: "https://myanimelist.net/panel.php?go=export",
    },
    arrives: "B",
    gives: {
      anime: [g("search", true), g("details", true), g("cover", true), g("score", true), g("releases", true)],
      manga: [g("search", true), g("details", true), g("cover", true), g("score", true)],
    },
    keyLink: "https://myanimelist.net/apiconfig",
    keySteps: [
      "Sign in to MyAnimeList on the website.",
      "Open the API page and click Create ID.",
      "Fill in the form (it asks for a return address), then accept the agreement.",
      "Open the app you created, copy the Client ID and paste it here. Do not share it.",
    ],
    credit: { text: "Anime and manga data from MyAnimeList.", link: "https://myanimelist.net" },
  }),
  data("kitsu", "Kitsu", "Anime and manga with synopses, covers, characters, voices and ratings.", ["anime", "manga"], "none", {
    roles: ["data", "import"],
    file: { steps: ["Sign in at kitsu.app and open Settings, then Export. Not every account has it.", "Download the anime library and the manga library.", "Choose both files here."], link: "https://kitsu.app" },
    arrives: "B",
    gives: {
      anime: [g("search"), g("details"), g("cover"), g("cast"), g("score"), g("releases")],
      manga: [g("search"), g("details"), g("cover"), g("cast"), g("score")],
    },
    credit: { text: "Anime and manga data from Kitsu.", link: "https://kitsu.app" },
  }),
  data("manami", "manami", "An offline list of anime titles, frozen in July 2026.", ["anime"], "none", {
    arrives: "B",
    catalogOnly: true,
    gives: { anime: [g("search"), g("details")] },
    credit: { text: "Anime data from the manami anime database, licensed ODbL 1.0", link: "https://github.com/manami-project/anime-offline-database" },
  }),
  data("mangadex", "MangaDex", "Manga covers, authors, ratings and the latest chapters.", ["manga"], "none", {
    arrives: "B",
    gives: { manga: [g("search"), g("details"), g("cover"), g("score"), g("releases")] },
    credit: { text: "Manga data from MangaDex.", link: "https://mangadex.org" },
  }),
  data("mangaupdates", "MangaUpdates", "Manga search, ratings, authors and release news.", ["manga"], "none", {
    arrives: "B",
    gives: { manga: [g("search"), g("details"), g("cover"), g("score"), g("releases")] },
    credit: { text: "Manga data from MangaUpdates.", link: "https://www.mangaupdates.com" },
  }),
  data("openlibrary", "Open Library", "Books with search, covers, authors with photos, chapters and ratings.", ["book"], "none", {
    arrives: "B",
    gives: { book: [g("search"), g("details"), g("cover"), g("cast"), g("score"), g("releases")] },
    credit: { text: "Book data from Open Library.", link: "https://openlibrary.org" },
  }),
  data("wikipedia", "Wikipedia", "Synopses in Portuguese or English, posters, cast and crew with photos, and the scores of Rotten Tomatoes and Metacritic, for what the other Sources lack. It also finds games, comics and board games, and movies while TMDB has no key and the IMDb Catalog is not here.", ["movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "audiobook", "board_game"], "none", {
    arrives: "C",
    gives: {
      movie: [g("search"), g("details"), g("cover"), g("cast"), g("score")],
      series: [g("details"), g("cover"), g("cast"), g("score")],
      anime: [g("details"), g("cover"), g("cast")],
      manga: [g("details"), g("cover"), g("cast")],
      book: [g("details"), g("cover"), g("cast")],
      comic: [g("search"), g("details"), g("cover"), g("cast")],
      music: [g("details"), g("cover"), g("cast"), g("score")],
      game: [g("search"), g("details"), g("cover"), g("cast"), g("score")],
      podcast: [g("details"), g("cover"), g("cast")],
      audiobook: [g("details"), g("cover"), g("cast")],
      board_game: [g("search"), g("details"), g("cover"), g("cast")],
    },
    credit: { text: "Text from Wikipedia, cut to its synopsis section or its first paragraphs, under the CC BY-SA 4.0 license.", link: "https://creativecommons.org/licenses/by-sa/4.0/" },
  }),
  data("wikidata", "Wikidata", "Links the codes of the Sources, names the people and keeps the scores of critics. Wikipedia uses it.", ["movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "board_game"], "none", {
    creditVia: "wikipedia",
    credit: { text: "People, codes and critics' scores from Wikidata. The photos of people are from Wikimedia Commons, each under its own license.", link: "https://www.wikidata.org" },
  }),

  // Other metadata Sources.
  data("thetvdb", "TheTVDB", "Series and anime data.", ["series", "anime"], "key"),
  data("shikimori", "Shikimori", "Anime characters, crew and episode calendar; many descriptions are in Russian.", ["anime"], "none"),
  data("anilist", "AniList", "Anime and manga lists and data.", ["anime", "manga"], "account", {
    unavailable: "Its terms forbid list-tracking apps.",
  }),
  data("jikan", "Jikan", "An unofficial gateway to MyAnimeList data.", ["anime", "manga"], "none", {
    unavailable: "The service is down and has announced it is shutting down.",
  }),
  data("anidb", "AniDB", "Anime titles from a daily file.", ["anime"], "none", { unavailable: "Its API requires a registered app name and bans misuse." }),
  data("mangabaka", "MangaBaka", "Manga, manhwa and manhua with synopses, covers, authors, volumes and an average score.", ["manga"], "none", {
    arrives: "C",
    gives: { manga: [g("search"), g("details"), g("cover"), g("cast"), g("score"), g("releases")] },
    credit: { text: "Manga data from MangaBaka, under the CC BY-NC-SA 4.0 license.", link: "https://creativecommons.org/licenses/by-nc-sa/4.0/" },
  }),
  data("neodb", "NeoDB", "Scores that people gave to books, albums, games and podcasts, and some synopses.", ["book", "music", "game", "podcast"], "none", {
    arrives: "C",
    gives: { book: [g("details"), g("score")], music: [g("details"), g("score")], game: [g("score")], podcast: [g("details"), g("score")] },
    credit: { text: "Scores and some synopses come from the NeoDB API.", link: "https://neodb.social" },
  }),
  data("brasilapi", "BrasilAPI", "Synopses in Portuguese of books printed in Brazil, by their ISBN. Open Library uses it.", ["book"], "none", {
    creditVia: "openlibrary",
    credit: { text: "Some synopses in Portuguese come from the Câmara Brasileira do Livro, through BrasilAPI.", link: "https://brasilapi.com.br" },
  }),
  imp("hardcover", "Hardcover", "Import your Hardcover export file.", ["book"], "none", {
    file: { steps: ["Open the exports page of your account at hardcover.app.", "Generate the CSV export and download it when it is ready.", "Choose the file here."], link: "https://hardcover.app/account/exports" },
  }),
  data("google-books", "Google Books", "Book search used as a backup.", ["book"], "key"),
  data("bookbrainz", "BookBrainz", "A weekly archive of book data.", ["book"], "none"),
  data("comicvine", "Comic Vine", "Comics with synopses, covers, characters, creators and issues.", ["comic"], "key", {
    arrives: "C",
    gives: { comic: [g("search", true), g("details", true), g("cover", true), g("cast", true)] },
    keyLink: "https://comicvine.gamespot.com/api/",
    keySteps: ["Create a free account at comicvine.gamespot.com, or log in.", "Open the API page.", "Copy the API key that the page shows and paste it here."],
    credit: { text: "Comic data and pictures from Comic Vine.", link: "https://comicvine.gamespot.com/" },
  }),
  data("gcd", "Grand Comics Database", "Comics from all over the world, with covers, issues and creators. It allows about ten comics an hour.", ["comic"], "none", {
    arrives: "C",
    gives: { comic: [g("search"), g("details"), g("cover"), g("cast")] },
    credit: { text: "Comic data from the Grand Comics Database, under the CC BY-SA 4.0 license.", link: "https://www.comics.org/" },
  }),
  data("metron", "Metron", "Comic data, optional.", ["comic"], "account"),
  data("marvel", "Marvel API", "Marvel comics data.", ["comic"], "none", { unavailable: "The service has shut down." }),
  data("igdb", "IGDB", "Games of every platform, with covers, characters, trailers and ratings.", ["game"], "key", {
    arrives: "C",
    secret: true,
    gives: { game: [g("search", true), g("details", true), g("cover", true), g("cast", true), g("score", true), g("releases", true)] },
    keyLink: "https://dev.twitch.tv/console/apps",
    keySteps: [
      "Sign in to Twitch, which owns IGDB, and turn on two-factor authentication for the account.",
      "Open the developer console and register an application: any name, http://localhost as the address, and Confidential as the client type.",
      "Open the application, copy the Client ID, then press New Secret and copy that too.",
      "Paste both here. Do not share the secret.",
    ],
    credit: { text: "Game data from IGDB.com.", link: "https://www.igdb.com" },
  }),
  data("steam", "Steam", "Games of the Steam store, with texts in Portuguese, covers, reviews and the Metacritic score.", ["game"], "none", {
    arrives: "C",
    gives: { game: [g("search"), g("details"), g("cover"), g("score"), g("releases")] },
    credit: { text: "Game data and images from Steam. MyLarpList is not affiliated with or endorsed by Valve.", link: "https://store.steampowered.com/" },
  }),
  data("vndb", "VNDB", "Visual novels with covers, characters, voices, crew, ratings and length.", ["game"], "none", {
    arrives: "C",
    catalogPart: "visual novels",
    gives: { game: [g("search"), g("details"), g("cover"), g("cast"), g("score"), g("releases")] },
    credit: { text: "Visual novel data from VNDB, under the Open Database License.", link: "https://vndb.org/" },
  }),
  data("steamgriddb", "SteamGridDB", "Game logos, backdrops and grids.", ["game"], "key"),
  data("thegamesdb", "TheGamesDB", "Game logos and fan art.", ["game"], "key"),
  data("screenscraper", "ScreenScraper", "Retro game logos, fan art and screenshots.", ["game"], "account", {
    unavailable: "It needs a developer credential the app does not have.",
  }),
  data("libretro", "Libretro", "Title screens for retro games.", ["game"], "none"),
  data("rawg", "RAWG", "Game search, people and screenshots.", ["game"], "key"),
  data("giantbomb", "Giant Bomb", "Game search and people.", ["game"], "key"),
  data("mobygames", "MobyGames", "Game search and screenshots.", ["game"], "key"),
  data("pcgamingwiki", "PCGamingWiki", "Maps game ids from Steam.", ["game"], "none", { unavailable: "It blocks automated requests." }),
  imp("howlongtobeat", "HowLongToBeat", "Import your HowLongToBeat games.", ["game"], "none", {
    file: { steps: ["Open your profile at howlongtobeat.com and export your games as a CSV file.", "Choose the file here. It has no year, so you confirm which game each one is."], link: "https://howlongtobeat.com" },
  }),
  data("boardgamegeek", "BoardGameGeek", "Board games with covers, designers, players and ratings.", ["board_game"], "key", {
    roles: ["data", "import"],
    file: { steps: ["Sign in at boardgamegeek.com and open your collection.", "Choose Download board games, then All.", "Choose the CSV file here."], link: "https://boardgamegeek.com" },
    arrives: "C",
    gives: { board_game: [g("search", true), g("details", true), g("cover", true), g("cast", true), g("score", true)] },
    keyLink: "https://boardgamegeek.com/applications",
    keySteps: [
      "Log in at boardgamegeek.com, or create a free account.",
      "Open the applications page and register a non-commercial application for your own use.",
      "Wait for BoardGameGeek to approve it, which can take a week or more.",
      "Create a token for it on the same page and paste it here.",
    ],
    credit: { text: "Board game data from BoardGameGeek. Powered by BGG.", link: "https://boardgamegeek.com/" },
  }),
  data("musicbrainz", "MusicBrainz", "Albums with tracks, genres, labels, covers and ratings.", ["music"], "none", {
    arrives: "C",
    gives: { music: [g("search"), g("details"), g("cover"), g("cast"), g("score"), g("releases")] },
    credit: { text: "Album data from MusicBrainz. Its genres and scores are under the CC BY-NC-SA 3.0 license.", link: "https://musicbrainz.org" },
  }),
  data("deezer", "Deezer", "Artist photos and album covers, with no guarantee of access.", ["music"], "none"),
  data("itunes", "Apple", "Albums with their tracks, podcasts with every episode of their feed, and audiobooks.", ["music", "podcast", "audiobook"], "none", {
    arrives: "C",
    gives: { music: [g("search"), g("details"), g("cover")], podcast: [g("search"), g("details"), g("cover"), g("releases")], audiobook: [g("search"), g("details"), g("cover")] },
    credit: { text: "Albums, podcasts and audiobooks from Apple. Listen on Apple Music and Apple Podcasts, or get them on Apple Books.", link: "https://music.apple.com" },
  }),
  data("listenbrainz", "ListenBrainz", "The popular albums, and listening history. MusicBrainz uses it.", ["music"], "none", {
    creditVia: "musicbrainz",
    credit: { text: "Popular albums from ListenBrainz.", link: "https://listenbrainz.org" },
  }),
  data("discogs", "Discogs", "Album community ratings and images.", ["music"], "key"),
  data("cover-art-archive", "Cover Art Archive", "Album covers. MusicBrainz uses it.", ["music"], "none", {
    creditVia: "musicbrainz",
    credit: { text: "Album covers from the Cover Art Archive.", link: "https://coverartarchive.org" },
  }),
  data("steam-web-api", "Steam Web API", "Your Steam library, hours played and the full game list.", ["game"], "key"),
  data("lastfm", "Last.fm", "Artist biographies and listening history.", ["music"], "key"),
  data("fanart", "fanart.tv", "Logos and backdrops for movies, series and music.", ["movie", "series", "music"], "key"),
  data("spotify", "Spotify", "Music catalog.", ["music"], "account", { unavailable: "It now requires a Premium owner and limits the app to five users." }),
  data("youtube-music", "YouTube Music", "Music through an unofficial client.", ["music"], "none", { unavailable: "No public API." }),
  data("podcastindex", "Podcast Index", "Podcasts from a copy of its whole index, made every week. Apple adds the covers and the episodes of the ones it has.", ["podcast"], "none", {
    arrives: "F",
    catalogOnly: true,
    gives: { podcast: [g("search"), g("details")] },
    credit: { text: "Podcast data from the Podcast Index.", link: "https://podcastindex.org" },
  }),
  data("gpodder", "gPodder", "Podcast subscriptions.", ["podcast"], "none"),
  data("pocketcasts", "Pocket Casts", "Podcast subscriptions from your account.", ["podcast"], "account"),
  data("listennotes", "Listen Notes", "Podcast search.", ["podcast"], "key"),
  imp("audiobookshelf", "Audiobookshelf", "Import what you listened to from your own server.", ["audiobook", "podcast"], "account", {
    file: { steps: ["Get a key for your user. An administrator makes it in Audiobookshelf, under Settings, API Keys.", "Type the address of the server, as in the browser, and the key."], server: true },
  }),
  data("audnexus", "Audnexus", "Audiobook data by Audible code; a community service.", ["audiobook"], "none"),
  data("audible", "Audible", "Audiobook search.", ["audiobook"], "none"),
  data("librivox", "LibriVox", "Public-domain audiobooks, with chapters and readers.", ["audiobook"], "none", {
    arrives: "C",
    gives: { audiobook: [g("search"), g("details"), g("cover"), g("cast")] },
    credit: { text: "Public domain audiobooks from LibriVox.", link: "https://librivox.org" },
  }),
  data("youtube", "YouTube", "Videos by their link: title, channel and picture.", ["video"], "none", {
    arrives: "C",
    gives: { video: [g("search"), g("details"), g("cover")] },
    credit: { text: "Video title, channel and picture from YouTube.", link: "https://www.youtube.com" },
  }),
  data("imdb-api", "IMDb API", "The official IMDb service.", SCREEN, "paid", { unavailable: "Paid, and the terms have not been read." }),
  data("omdb", "OMDb", "The IMDb rating of a movie or series.", SCREEN, "key"),
  imp("trakt", "Trakt", "Import your Trakt export file.", SCREEN, "none", {
    file: { steps: ["Sign in to Trakt on the web, open Settings, then Data, and choose Export.", "Wait while the site makes the file. A long history can take a while.", "Choose the zip file here."], link: "https://app.trakt.tv/settings/data" },
  }),
  imp("simkl", "SIMKL", "Import your SIMKL backup file.", [...SCREEN, "anime"], "none", {
    file: { steps: ["Sign in at simkl.com and open the backup page.", "Choose Download backup, the one with the JSON file.", "Choose the file here. It can stay zipped."], link: "https://simkl.com/apps/backup/" },
  }),
  data("rottentomatoes", "Rotten Tomatoes", "Critic and audience scores.", SCREEN, "none", { unavailable: "Scraping is against its rules; use MDBList instead." }),
  data("justwatch", "JustWatch", "Where to watch.", SCREEN, "none", {
    unavailable: "No public API; reached only through TMDB.",
    creditVia: "tmdb",
    credit: { text: "Where-to-watch data courtesy of JustWatch.", link: "https://www.justwatch.com" },
  }),
  data("movielens", "MovieLens", "Movie ratings from a research project.", ["movie"], "none", { unavailable: "Research use only, with no redistribution." }),
  data("opencritic", "OpenCritic", "Critic scores for games.", ["game"], "key"),
  data("isbndb", "ISBNdb", "Book data by ISBN.", ["book"], "paid"),
  data("taddy", "Taddy", "A podcast archive.", ["podcast"], "key"),

  // Importers and sync targets: without `file`, not planned.
  imp("letterboxd", "Letterboxd", "Import your Letterboxd export file.", ["movie"], "none", {
    file: { steps: ["Sign in at letterboxd.com on a computer and open Settings, then Data.", "Choose Export your data.", "Choose the zip file here."], link: "https://letterboxd.com/settings/data/" },
  }),
  imp("goodreads", "Goodreads", "Import your Goodreads export file.", ["book"], "none", {
    file: { steps: ["Open Import and export, under My Books, on the Goodreads website.", "Choose Export Library, wait a little and load the page again.", "Download the CSV file and choose it here."], link: "https://www.goodreads.com/review/import" },
  }),
  imp("storygraph", "StoryGraph", "Import your StoryGraph export file.", ["book"], "none", {
    file: { steps: ["Open your profile on the StoryGraph website, then Manage Account, and choose Export StoryGraph Library.", "Generate the export. An email says when it is ready.", "Download the CSV file and choose it here."], link: "https://app.thestorygraph.com" },
  }),
  imp("opml", "Podcast apps", "Import the podcasts you follow in Pocket Casts, AntennaPod and other apps.", ["podcast"], "none", {
    file: { steps: ["In your podcast app, look for Export or OPML in the settings.", "Save the file and choose it here."] },
  }),
  imp("clz", "CLZ", "Import your CLZ export file.", ["book", "movie", "game", "music", "comic"], "none"),
  imp("tvtime", "TV Time", "Import your TV Time export file.", SCREEN, "none"),
  imp("playnite", "Playnite", "Import your Playnite export file.", ["game"], "none"),
  imp("grouvee", "Grouvee", "Import your Grouvee export file.", ["game"], "none"),
  imp("youtube-takeout", "YouTube Takeout", "Import your Google Takeout watch history.", ["video"], "none"),
  imp("yamtrack-csv", "Yamtrack CSV", "Import a Yamtrack CSV file.", ["movie", "series", "anime", "manga", "book", "game"], "none"),
  imp("skoob", "Skoob", "Import from Skoob.", ["book"], "none", { unavailable: "Skoob has no file with your shelf to export." }),
  imp("wetrakr", "WeTrakr", "Import from your WeTrakr account.", SCREEN, "account"),
  ...[
    ["plex", "Plex", SCREEN, "your Plex server"],
    ["jellyfin", "Jellyfin", SCREEN, "your Jellyfin server"],
    ["emby", "Emby", SCREEN, "your Emby server"],
    ["kodi", "Kodi", SCREEN, "your Kodi library"],
    ["stremio", "Stremio", SCREEN, "your Stremio account"],
    ["tautulli", "Tautulli", SCREEN, "your Tautulli watch history"],
    ["radarr", "Radarr", ["movie"], "your Radarr movie list"],
    ["sonarr", "Sonarr", ["series"], "your Sonarr series list"],
    ["seerr", "Seerr", SCREEN, "your Seerr requests"],
    ["kavita", "Kavita", ["book", "manga", "comic"], "your Kavita library"],
    ["komga", "Komga", ["manga", "comic"], "your Komga library"],
    ["bookorbit", "BookOrbit", ["book"], "your BookOrbit library"],
    ["storyteller", "Storyteller", ["book", "audiobook"], "your Storyteller library"],
    ["koreader", "KOReader", ["book"], "your KOReader reading history"],
    ["mylar3", "Mylar3", ["comic"], "your Mylar3 comic list"],
    ["kapowarr", "Kapowarr", ["comic"], "your Kapowarr comic list"],
    ["xbox", "Xbox", ["game"], "your Xbox games"],
    ["playstation", "PlayStation", ["game"], "your PlayStation games"],
    ["koito", "Koito", ["music"], "your Koito listening history"],
    ["navidrome", "Navidrome", ["music"], "your Navidrome listening history"],
  ].map(([id, name, types, what]) => imp(id as string, name as string, `Import from ${what as string}.`, types as MediaType[], "account")),
  imp("nuvio", "Nuvio", "Not released by its authors yet.", SCREEN, "account", { unavailable: "The service does not exist yet." }),
];

/** What can be imported, by name. */
export const IMPORTERS = SOURCE_CATALOG.filter((x) => x.file).sort((a, b) => a.name.localeCompare(b.name, "en", { sensitivity: "base" }));

/** The state a card shows, given what Rust says about the Source (undefined: the app does not use it yet). */
export function cardState(info: SourceInfo, live: SourceState | undefined): CardState {
  if (!live) return info.unavailable ? "unavailable" : info.file ? "ready" : "later";
  if (!live.on) return "off";
  if (!live.needs_key) return "no_key";
  if (!live.key_saved) return "needs_key";
  return live.auth_failed ? "attention" : "ready";
}

/** Whether a Source works for the person now: it is on, has the key it needs (also one that was refused) and one of its types is on, and one that is only a Catalog has it downloaded. */
export const inUse = (info: SourceInfo, live: SourceState | undefined, typesOn: MediaType[], installed: string[]) =>
  !!live?.on && (!live.needs_key || live.key_saved) && live.types.some((x) => typesOn.includes(x)) && (!info.catalogOnly || installed.includes(info.id));

/** How one item of "What it gives" reads, given the card's state. A Source the app does not use reads from the catalog alone. */
export function giveMark(give: Give | undefined, state: CardState): Mark {
  if (!give) return "none";
  if (state === "off") return "off";
  if (!give.key) return "works";
  return state === "ready" ? "works" : state === "attention" ? "failed" : "key";
}

/** The name a Source is shown by; an id the catalog does not know is shown as it is. */
export const sourceName = (id: string) => SOURCE_CATALOG.find((s) => s.id === id)?.name ?? id;

/** The countries the person can keep where to watch for, as codes like Rust's `watch_country`. */
export const WATCH_COUNTRIES = ["BR", "US", "PT", "GB", "CA", "AU", "IE", "DE", "FR", "ES", "IT", "NL", "MX", "AR", "CL", "CO", "JP", "KR", "IN"];
const REGIONS = new Intl.DisplayNames(["en"], { type: "region" });
/** "Brazil" for "BR". */
export const countryName = (code: string) => REGIONS.of(code) ?? code;
