import type { Settings, Slot } from "./types";

// Test data only: the program always gets its settings from Rust.
const slots = (keys: string[], off: string[] = []): Slot[] => keys.map((key) => ({ key, shown: !off.includes(key) }));

export const DEFAULTS: Settings = {
  score_format: "ten",
  theme: "system",
  joke_tier: true,
  backup_folder: null,
  my_themes: [],
  font: "segoe",
  text_size: 14,
  density: "comfortable",
  corners: 12,
  cover_size: 148,
  card_topics: 3,
  menu_side: "right",
  brand: "name",
  menu_top: slots(["home", "discover", "progress", "statistics", "journal", "collections"]),
  menu_types: slots(["all", "movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "audiobook", "board_game", "video"], ["comic", "music", "game", "podcast", "audiobook", "board_game", "video"]),
  home_rows: slots(["in_progress", "up_next", "recently_finished", "planned", "highest"], ["highest"]),
  work_sections: slots(["scores", "story", "facts", "watch", "parts", "people", "links", "mine"]),
  read_by: "volumes",
  date_format: "long",
  clock: "h24",
  week_start: 0,
  sources_off: [],
  show_adult: false,
  catalog_refresh: true,
  imdb_cast: false,
  catalogs_offered: [],
  check_at_open: true,
  watch_country: "BR",
  source_order: {
    movie: ["tmdb", "imdb", "mdblist"],
    series: ["tvmaze", "tmdb", "imdb", "mdblist"],
    anime: ["myanimelist", "kitsu", "manami"],
    manga: ["myanimelist", "mangadex", "mangaupdates", "kitsu"],
    book: ["openlibrary"],
    comic: [],
    music: [],
    game: [],
    podcast: [],
    audiobook: [],
    board_game: [],
    video: [],
  },
  tiers: [
    { key: "cinema", name: "Absolute Cinema", min: 100, color: "#a9efff" },
    { key: "peak", name: "Peak Fiction", min: 97, color: "#2e9bff" },
    { key: "awesome", name: "Awesome", min: 90, color: "#05843b" },
    { key: "great", name: "Great", min: 80, color: "#25cb62" },
    { key: "good", name: "Good", min: 70, color: "#ffdc2b" },
    { key: "average", name: "Average", min: 60, color: "#ff8a14" },
    { key: "six_seven", name: "Six Seven", min: 67, color: "#ff5cb5" },
    { key: "bad", name: "Bad", min: 40, color: "#e4271b" },
    { key: "garbage", name: "Garbage", min: 1, color: "#962be0" },
    { key: "juice", name: "Pure Dumpster Juice", min: 0, color: "#524d00" },
  ],
};

/** The settings of most screen tests: with Home out of the top menu, the app opens on the library. */
export const LIBRARY: Settings = { ...DEFAULTS, menu_top: slots(["home", "discover", "progress", "statistics", "journal", "collections"], ["home", "discover", "progress", "statistics", "journal", "collections"]) };
