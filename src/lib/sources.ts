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
  /** logo: the Source's own approved file, shown unchanged, only where its terms ask for it. */
  credit?: { text: string; link?: string; logo?: string };
  /** It answers only from its downloaded Catalog, as order.rs says. */
  catalogOnly?: true;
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
  // The ten the app uses in stage B.
  data("tmdb", "TMDB", "Movies and series with posters, backdrops, logos and cast.", SCREEN, "key", {
    arrives: "B",
    gives: {
      movie: [g("search", true), g("details", true), g("cover", true), g("logo", true), g("backdrop", true), g("cast", true), g("releases", true)],
      series: [g("search", true), g("details", true), g("cover", true), g("logo", true), g("backdrop", true), g("cast", true), g("releases", true)],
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
    arrives: "B",
    catalogOnly: true,
    gives: { movie: [g("search"), g("details"), g("score")], series: [g("search"), g("details"), g("score")] },
    credit: { text: "Information courtesy of IMDb (https://www.imdb.com). Used with permission.", link: "https://www.imdb.com" },
  }),
  data("mdblist", "MDBList", "Rotten Tomatoes, Metacritic and Letterboxd ratings for movies and series.", SCREEN, "key", {
    roles: ["data", "import"],
    arrives: "B",
    gives: { movie: [g("score", true)], series: [g("score", true)] },
    keyLink: "https://mdblist.com/preferences/",
    keySteps: ["Sign in at mdblist.com.", "Open Preferences and find the API section.", "Generate the key and paste it here."],
    credit: { text: "Ratings from MDBList.", link: "https://mdblist.com" },
  }),
  data("myanimelist", "MyAnimeList", "Anime and manga with official scores, relations and recommendations.", ["anime", "manga"], "key", {
    roles: ["data", "import"],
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
  data("kitsu", "Kitsu", "Anime and manga with synopses, ratings, characters and voice actors.", ["anime", "manga"], "none", {
    roles: ["data", "import"],
    arrives: "B",
    gives: {
      anime: [g("search"), g("details"), g("cover"), g("cast"), g("score"), g("releases")],
      manga: [g("search"), g("details"), g("cover"), g("score")],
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
    roles: ["data", "import"],
    arrives: "B",
    gives: { manga: [g("search"), g("details"), g("cover"), g("score"), g("releases")] },
    credit: { text: "Manga data from MangaDex.", link: "https://mangadex.org" },
  }),
  data("mangaupdates", "MangaUpdates", "Manga search, ratings, authors and release news.", ["manga"], "none", {
    arrives: "B",
    gives: { manga: [g("search"), g("details"), g("cover"), g("score"), g("releases")] },
    credit: { text: "Manga data from MangaUpdates.", link: "https://www.mangaupdates.com" },
  }),
  data("openlibrary", "Open Library", "Books with search, covers, authors and ratings.", ["book"], "none", {
    arrives: "B",
    gives: { book: [g("search"), g("details"), g("cover"), g("score")] },
    credit: { text: "Book data from Open Library.", link: "https://openlibrary.org" },
  }),

  // Other metadata Sources.
  data("thetvdb", "TheTVDB", "Series and anime data.", ["series", "anime"], "key"),
  data("shikimori", "Shikimori", "Anime characters, crew and episode calendar; many descriptions are in Russian.", ["anime"], "none"),
  data("anilist", "AniList", "Anime and manga lists and data.", ["anime", "manga"], "account", {
    roles: ["data", "import"],
    unavailable: "Its terms forbid list-tracking apps.",
  }),
  data("jikan", "Jikan", "An unofficial gateway to MyAnimeList data.", ["anime", "manga"], "none", {
    unavailable: "The service is down and has announced it is shutting down.",
  }),
  data("anidb", "AniDB", "Anime titles from a daily file.", ["anime"], "none", { unavailable: "Its API requires a registered app name and bans misuse." }),
  data("mangabaka", "MangaBaka", "Manga, manhwa and manhua search.", ["manga"], "none"),
  data("hardcover", "Hardcover", "Book ratings from readers.", ["book"], "account"),
  data("google-books", "Google Books", "Book search used as a backup.", ["book"], "key"),
  data("bookbrainz", "BookBrainz", "A weekly archive of book data.", ["book"], "none"),
  data("comicvine", "Comic Vine", "Comic covers, characters and creators.", ["comic"], "key", { arrives: "F" }),
  data("gcd", "Grand Comics Database", "Comic issues, without covers.", ["comic"], "optional", { arrives: "F" }),
  data("metron", "Metron", "Comic data, optional.", ["comic"], "account"),
  data("marvel", "Marvel API", "Marvel comics data.", ["comic"], "none", { unavailable: "The service has shut down." }),
  data("igdb", "IGDB", "Game covers, screenshots, completion times and people.", ["game"], "key", { arrives: "F" }),
  data("steam", "Steam", "Game details, screenshots and images from the Steam store.", ["game"], "none", { arrives: "F" }),
  data("vndb", "VNDB", "Visual novel search, ratings and length.", ["game"], "none", { arrives: "F" }),
  data("steamgriddb", "SteamGridDB", "Game logos, backdrops and grids.", ["game"], "key", { arrives: "F" }),
  data("thegamesdb", "TheGamesDB", "Game logos and fan art.", ["game"], "key"),
  data("screenscraper", "ScreenScraper", "Retro game logos, fan art and screenshots.", ["game"], "account", {
    unavailable: "It needs a developer credential the app does not have.",
  }),
  data("libretro", "Libretro", "Title screens for retro games.", ["game"], "none"),
  data("rawg", "RAWG", "Game search, people and screenshots.", ["game"], "key"),
  data("giantbomb", "Giant Bomb", "Game search and people.", ["game"], "key"),
  data("mobygames", "MobyGames", "Game search and screenshots.", ["game"], "key"),
  data("pcgamingwiki", "PCGamingWiki", "Maps game ids from Steam.", ["game"], "none", { unavailable: "It blocks automated requests." }),
  data("howlongtobeat", "HowLongToBeat", "Time to finish a game.", ["game"], "none", {
    roles: ["data", "import"],
    unavailable: "No public API.",
  }),
  data("boardgamegeek", "BoardGameGeek", "Board game covers, designers, ratings and rank.", ["board_game"], "key", { arrives: "F" }),
  data("musicbrainz", "MusicBrainz", "Albums, tracks, genres and cover art for music.", ["music"], "none", { arrives: "F" }),
  data("deezer", "Deezer", "Artist photos and album covers, with no guarantee of access.", ["music"], "none", { arrives: "F" }),
  data("itunes", "iTunes", "Album and podcast covers, with no guarantee of access.", ["music", "podcast"], "none", { arrives: "F" }),
  data("listenbrainz", "ListenBrainz", "Music popularity and listening history.", ["music"], "none", { roles: ["data", "import"] }),
  data("discogs", "Discogs", "Album community ratings and images.", ["music"], "key", { arrives: "F" }),
  data("cover-art-archive", "Cover Art Archive", "Album cover art for music.", ["music"], "none", { arrives: "F" }),
  data("steam-web-api", "Steam Web API", "Your Steam library, hours played and the full game list.", ["game"], "key", { arrives: "F" }),
  data("lastfm", "Last.fm", "Artist biographies and listening history.", ["music"], "key"),
  data("fanart", "fanart.tv", "Logos and backdrops for movies, series and music.", ["movie", "series", "music"], "key", { arrives: "F" }),
  data("spotify", "Spotify", "Music catalog.", ["music"], "account", { unavailable: "It now requires a Premium owner and limits the app to five users." }),
  data("youtube-music", "YouTube Music", "Music through an unofficial client.", ["music"], "none", { unavailable: "No public API." }),
  data("podcastindex", "Podcast Index", "Podcast search and a weekly archive.", ["podcast"], "optional", { arrives: "F" }),
  data("gpodder", "gPodder", "Podcast subscriptions.", ["podcast"], "none"),
  data("pocketcasts", "Pocket Casts", "Podcast subscriptions from your account.", ["podcast"], "account"),
  data("listennotes", "Listen Notes", "Podcast search.", ["podcast"], "key"),
  data("audiobookshelf", "Audiobookshelf", "Audiobooks and podcasts from your own server.", ["audiobook", "podcast"], "account", { roles: ["data", "import"], arrives: "E" }),
  data("audnexus", "Audnexus", "Audiobook data by Audible code; a community service.", ["audiobook"], "none", { arrives: "F" }),
  data("audible", "Audible", "Audiobook search.", ["audiobook"], "none"),
  data("librivox", "LibriVox", "Public-domain audiobooks.", ["audiobook"], "none", { arrives: "F" }),
  data("youtube", "YouTube", "Video title, channel and thumbnail; duration needs a key.", ["video"], "optional", { arrives: "F" }),
  data("wikidata", "Wikidata", "Links ids between Sources.", ["movie", "series", "book"], "none"),
  data("wikipedia", "Wikipedia", "Plain-text summaries.", ["movie", "series", "book"], "none"),
  data("imdb-api", "IMDb API", "The official IMDb service.", SCREEN, "paid", { unavailable: "Paid, and the terms have not been read." }),
  data("omdb", "OMDb", "The IMDb rating of a movie or series.", SCREEN, "key"),
  data("trakt", "Trakt", "Ratings and lists.", SCREEN, "key", { roles: ["data", "import"], arrives: "E" }),
  data("simkl", "SIMKL", "Ratings and lists.", SCREEN, "account", { roles: ["data"] }),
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

  // Importers and sync targets: stage E only for the ones the spec names, otherwise not planned.
  imp("letterboxd", "Letterboxd", "Import your Letterboxd export file.", ["movie"], "none", { arrives: "E" }),
  imp("goodreads", "Goodreads", "Import your Goodreads export file.", ["book"], "none", { arrives: "E" }),
  imp("storygraph", "StoryGraph", "Import your StoryGraph export file.", ["book"], "none", { arrives: "E" }),
  imp("clz", "CLZ", "Import your CLZ export file.", ["book", "movie", "game", "music", "comic"], "none"),
  imp("tvtime", "TV Time", "Import your TV Time export file.", SCREEN, "none"),
  imp("playnite", "Playnite", "Import your Playnite export file.", ["game"], "none"),
  imp("grouvee", "Grouvee", "Import your Grouvee export file.", ["game"], "none"),
  imp("youtube-takeout", "YouTube Takeout", "Import your Google Takeout watch history.", ["video"], "none"),
  imp("yamtrack-csv", "Yamtrack CSV", "Import a Yamtrack CSV file.", ["movie", "series", "anime", "manga", "book", "game"], "none"),
  imp("skoob", "Skoob", "Import from Skoob.", ["book"], "none", { arrives: "E" }),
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

/** The state a card shows, given what Rust says about the Source (undefined: the app does not use it yet). */
export function cardState(info: SourceInfo, live: SourceState | undefined): CardState {
  if (!live) return info.unavailable ? "unavailable" : "later";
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
