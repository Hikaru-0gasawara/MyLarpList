// Every work, person, place to watch and number of the demo. All of it is made up.
// Days are counted from the one of the visit, back or ahead, so that the list always looks as if it were in use.
import type { MediaType, Release, Status } from "../src/lib/types";
import type { Face, Hue, Motif } from "./covers";

/** What the person of the demo did with a work. `from`, `to`: the first and the last day of it, in days ago. */
export interface Mine {
  status: Status;
  score?: number;
  from?: number;
  to?: number;
  done?: number;
  /** Earlier times through it, the oldest first. */
  before?: [from: number, to: number][];
  tags?: string[];
  review?: string;
  /** How many of its pieces have a score. */
  scored?: number;
  /** How many volumes are on the shelf. */
  owned?: number;
  banner?: true;
  /** The last day in theaters, in days from now. */
  theaters?: number;
}

export interface Made {
  type: MediaType;
  title: string;
  /** Without one, it is the year of `out`. */
  year?: number;
  by: string;
  look: [Motif, Hue, Face?];
  topics: string[];
  story?: string;
  /** What the public gave it, out of 100. */
  pub?: number;
  total?: number;
  /** Episodes of each season, or issues, tracks, chapters: the pieces that a list has. */
  parts?: number[];
  volumes?: number;
  facts?: Record<string, string>;
  /** "Name as Role, Name as Role". */
  cast?: string;
  crew?: string;
  watch?: string[];
  film?: true;
  original?: string;
  release?: Release;
  latest?: string;
  /** The day it came or comes out, in days from now. */
  out?: number;
  /** What comes out that day, when it is not the whole work, and its number. */
  kind?: string;
  part?: string;
  mine?: Mine;
}

const movie = (title: string, year: number, by: string, look: Made["look"], topics: string[], minutes: number, more: Partial<Made> = {}): Made => ({ type: "movie", title, year, by, look, topics, total: minutes, release: "ended", ...more, facts: { runtime: `${minutes} min`, ...more.facts } });
const series = (title: string, year: number, by: string, look: Made["look"], topics: string[], parts: number[], minutes: number, more: Partial<Made> = {}): Made => ({ type: "series", title, year, by, look, topics, parts, total: parts.reduce((a, b) => a + b, 0), release: "ended", ...more, facts: { runtime: `${minutes} min`, ...more.facts } });
const anime = (title: string, year: number, by: string, look: Made["look"], topics: string[], episodes: number, more: Partial<Made> = {}): Made => ({ type: "anime", title, year, by, look, topics, parts: [episodes], total: episodes, release: "ended", ...more, facts: { format: "TV", studio: by, runtime: "24 min", ...more.facts } });
const film = (title: string, year: number, by: string, look: Made["look"], topics: string[], minutes: number, more: Partial<Made> = {}): Made => ({ type: "anime", film: true, title, year, by, look, topics, total: 1, release: "ended", ...more, facts: { format: "Movie", studio: by, runtime: `${minutes} min`, ...more.facts } });
const manga = (title: string, year: number, by: string, look: Made["look"], topics: string[], chapters: number, volumes: number, more: Partial<Made> = {}): Made => ({ type: "manga", title, year, by, look, topics, volumes, release: "ended", ...(more.release === "running" ? { latest: String(chapters) } : { total: chapters }), ...more, facts: { format: "Manga", publisher: "Weekly Tanuki", ...more.facts } });
const book = (title: string, year: number, by: string, look: Made["look"], topics: string[], pages: number, more: Partial<Made> = {}): Made => ({ type: "book", title, year, by, look, topics, total: pages, release: "ended", ...more, facts: { publisher: "Tidewater & Finch", language: "en", ...more.facts } });
const comic = (title: string, year: number, by: string, look: Made["look"], topics: string[], issues: number, more: Partial<Made> = {}): Made => ({ type: "comic", title, year, by, look, topics, total: issues, parts: [issues], release: "ended", ...more, facts: { publisher: "Brass Beetle Comics", ...more.facts } });
const music = (title: string, year: number, by: string, look: Made["look"], topics: string[], tracks: number, minutes: number, more: Partial<Made> = {}): Made => ({ type: "music", title, year, by, look, topics, parts: [tracks], total: minutes, release: "ended", ...more, facts: { format: "Album", label: "Slow Lantern Records", runtime: `${minutes} min`, ...more.facts } });
const game = (title: string, year: number, by: string, look: Made["look"], topics: string[], hours: number, more: Partial<Made> = {}): Made => ({ type: "game", title, year, by, look, topics, release: "ended", ...more, facts: { developer: by, platforms: "PC, Console, Handheld", time_to_beat: `About ${hours} hours`, ...more.facts } });
const podcast = (title: string, year: number, by: string, look: Made["look"], topics: string[], parts: number[], minutes: number, more: Partial<Made> = {}): Made => ({ type: "podcast", title, year, by, look, topics, parts, total: parts.reduce((a, b) => a + b, 0), release: "ended", ...more, facts: { runtime: `${minutes} min`, language: "en", ...more.facts } });
const audiobook = (title: string, year: number, by: string, look: Made["look"], topics: string[], chapters: number, minutes: number, more: Partial<Made> = {}): Made => ({ type: "audiobook", title, year, by, look, topics, parts: [chapters], total: minutes, release: "ended", ...more, facts: { runtime: `${minutes} min`, language: "en", ...more.facts } });
const board = (title: string, year: number, by: string, look: Made["look"], topics: string[], players: string, playtime: string, more: Partial<Made> = {}): Made => ({ type: "board_game", title, year, by, look, topics, release: "ended", ...more, facts: { players, playtime, publisher: "Wooden Nickel Games", ...more.facts } });
const video = (title: string, year: number, by: string, look: Made["look"], topics: string[], minutes: number, more: Partial<Made> = {}): Made => ({ type: "video", title, year, by, look, topics, total: minutes, release: "ended", ...more, facts: { runtime: `${minutes} min`, ...more.facts } });

/** What is in the list. */
const LIST: Made[] = [
  movie("The Saltglass Coast", 2024, "Maren Oduya", ["lighthouse", "sea", "serif"], ["Mystery", "Drama", "Family"], 128, {
    pub: 84, watch: ["Lumira", "Nebbo"], original: "A Costa de Vidro",
    story: "Every seven years the tide leaves letters made of glass on the beach of a small fishing town. When Ilka finds one with her own name on it, she has until the next full moon to learn who has been writing to the sea, and why her mother never answered.",
    cast: "Ilka Morven as Ilka Storm, Henrik Solbakk as The Keeper, Amara Devlin as Mother Storm, Davi Montrose as Tobias Reed, Suri Valdane as The Postmistress",
    crew: "Odile Brandt as Writer, Lior Vantongeren as Composer, Bram Achterhof as Cinematographer",
    facts: { based_on: "The Saltglass Coast, by Odile Brandt", age_rating: "PG-13" },
    mine: { status: "finished", score: 94, from: 12, to: 12, tags: ["favorite", "cried"], banner: true, review: "I was sure that nobody could film this book, and I was wrong. The scene where the whole town reads the letters out loud, with nothing but the wind behind it, is the best thing I saw this year. It cuts the uncle, and I did not miss him." },
  }),
  movie("A Quiet Theft of Suns", 2025, "Wren Halloway", ["orbit", "dusk", "thin"], ["Sci-fi", "Heist", "Space"], 141, {
    pub: 88, watch: ["Orbita+"],
    story: "Five retired astronomers plan the largest robbery in history: a small, unloved star that nobody will notice for eight minutes.",
    cast: "Noor Castellane as Dr. Imani Sol, Bastien Okoro as Fuse, Lena Fairwick as Comet, Oskar Penhall as The Auditor, Yara Lindqvist as Wick",
    crew: "Priya Dastane as Writer, Mirelle Asante as Composer",
    mine: { status: "finished", score: 97, from: 75, to: 75, before: [[318, 318]], tags: ["favorite", "rewatch"], banner: true, review: "A heist where the vault is ninety million miles away, and the plan still makes sense. Better the second time, when you know what Wick is really counting." },
  }),
  movie("Last Train to Vermilion", 2023, "Teodor Valk", ["tracks", "ember", "heavy"], ["Thriller", "Crime", "Detective"], 112, { pub: 79, watch: ["Lumira"], story: "A detective boards a night train to arrest a man, and finds that all forty passengers have the same ticket, the same seat and the same alibi.", cast: "Oskar Penhall as Inspector Hale, Yara Lindqvist as The Conductor, Tomé Albuquer as Seat 14", mine: { status: "finished", score: 88, from: 41, to: 41, tags: ["with friends"], review: "Everybody in the room had a different theory by the second tunnel. Mine was the worst one." } }),
  movie("Eleven Winters of Marguerite Dool", 2019, "Inês Quintal", ["peaks", "ice", "serif"], ["Drama", "History", "Biography"], 154, { pub: 81, story: "The life of a mountain guide who never existed, told by the eleven people who swear that she saved them.", cast: "Amara Devlin as Marguerite Dool, Henrik Solbakk as Pastor Lind", mine: { status: "finished", score: 81, from: 133, to: 133 } }),
  movie("The Beekeeper's Alibi", 2021, "Teodor Valk", ["hexes", "lemon", "slab"], ["Mystery", "Comedy", "Crime"], 104, { pub: 76, watch: ["PlayNorte"], story: "The only witness to the crime is a hive, and it will only talk to one person.", cast: "Suri Valdane as Pearl Amberley, Davi Montrose as Constable Moss, Oskar Penhall as The Mayor", mine: { status: "finished", score: 84, from: 166, to: 166, tags: ["with friends"] } }),
  movie("House of Nine Keys", 2020, "Wren Halloway", ["key", "blood", "serif"], ["Horror", "Ghosts", "Gothic"], 98, { pub: 71, story: "Nine keys, eight doors, and a sound behind the wallpaper.", cast: "Lena Fairwick as Agnes, Bastien Okoro as The Locksmith", mine: { status: "finished", score: 67, from: 56, to: 56, tags: ["with friends"], review: "Eight good doors and one very silly ninth." } }),
  movie("Nobody Waters the Moon", 2022, "Rafael Sorell", ["moon", "plum", "hand"], ["Romance", "Comedy"], 101, { pub: 68, watch: ["Nebbo"], story: "Two gardeners on opposite shifts of a lunar greenhouse fall in love through the notes they leave on the tomatoes.", cast: "Yara Lindqvist as June, Tomé Albuquer as Milo", mine: { status: "finished", score: 72, from: 201, to: 201 } }),
  movie("Grandpa Versus the Robots", 2024, "Rafael Sorell", ["mask", "candy", "wide"], ["Comedy", "Family", "Artificial intelligence"], 93, { pub: 74, story: "He never read a manual in his life, and that is what will save us.", cast: "Henrik Solbakk as Grandpa Otis, Suri Valdane as Unit 7", mine: { status: "finished", score: 76, from: 245, to: 245 } }),
  movie("Kites Over Red Harbor", 2016, "Inês Quintal", ["birds", "ember", "serif"], ["Drama", "War", "Friendship"], 137, { pub: 86, story: "Two children on either side of a blockade learn to talk with kites.", cast: "Ilka Morven as Teacher Oriel, Noor Castellane as The Captain", mine: { status: "finished", score: 90, from: 421, to: 421, tags: ["cried"] } }),
  movie("Concrete Mermaids", 2018, "Rafael Sorell", ["city", "sky", "thin"], ["Satire", "Drama"], 119, { pub: 57, story: "The fountains of a luxury building go on strike.", mine: { status: "dropped", score: 38, from: 98, to: 98, done: 47, review: "Forty-seven minutes of people looking at a fountain. I looked at my phone." } }),
  movie("The Long Weekend of Arthur Plum", 2023, "Maren Oduya", ["stairs", "rose", "slab"], ["Comedy", "Time travel"], 128, { pub: 77, watch: ["Lumira"], story: "Arthur has lived the same three-day holiday four hundred times, and he still cannot find the corkscrew.", cast: "Davi Montrose as Arthur Plum, Amara Devlin as Aunt Cordelia", mine: { status: "in_progress", from: 2, to: 2, done: 52 } }),
  movie("Every Door in the City", 0, "Maren Oduya", ["door", "neon", "thin"], ["Mystery", "Fantasy"], 122, { pub: 85, out: -18, story: "A locksmith finds that every door in the city opens into the same room, and that someone has started to furnish it.", cast: "Noor Castellane as Vesna, Oskar Penhall as The Tenant", mine: { status: "planned", from: 16, theaters: 6, tags: ["with friends"] } }),
  movie("The Cartographer's Daughter", 2017, "Inês Quintal", ["waves", "paper", "serif"], ["Adventure", "History"], 146, { pub: 80, story: "She draws the islands first. Then the ships find them.", mine: { status: "planned", from: 60 } }),
  movie("Static Between Stations", 2025, "Teodor Valk", ["bars", "noir", "mono"], ["Thriller", "Psychological"], 109, { pub: 82, watch: ["Orbita+"], story: "A night radio host takes a call from a listener who describes the studio she is sitting in.", mine: { status: "planned", from: 28 } }),

  series("Harbor Nine", 0, "Odile Brandt", ["boat", "dusk", "heavy"], ["Crime", "Drama", "Detective"], [8, 8, 10, 10], 52, {
    pub: 89, release: "running", watch: ["Lumira"], out: -1133,
    story: "Detective Runa Vale works the smallest police station on the coast: two desks, one boat, and a sea that keeps giving things back.",
    cast: "Yara Lindqvist as Runa Vale, Bastien Okoro as Sergeant Pim, Amara Devlin as The Harbormaster, Tomé Albuquer as Nico Ferro, Lena Fairwick as Dr. Isaksen",
    crew: "Teodor Valk as Director, Lior Vantongeren as Composer", facts: { network: "Lumira", language: "English" },
    mine: { status: "in_progress", score: 91, from: 74, to: 1, done: 31, tags: ["favorite"], scored: 31, banner: true, review: "Season two finds what the show is: not the crimes, but the forms that have to be filled in after them." },
  }),
  series("Glass Parliament", 2019, "Cassio Ferreval", ["blocks", "noir", "serif"], ["Politics", "Thriller", "Drama"], [6, 6, 6, 8], 58, { pub: 87, watch: ["Nebbo"], story: "In a country where every wall of the government is made of glass, the secrets had to become very good.", cast: "Noor Castellane as Minister Ade, Henrik Solbakk as The Speaker, Suri Valdane as Junia Marsh", facts: { network: "Nebbo" }, mine: { status: "finished", score: 93, from: 214, to: 171, scored: 26, tags: ["favorite"], review: "The rare political series where the best speech is the one that nobody gives." } }),
  series("The Understudies", 2022, "Priya Dastane", ["arches", "candy", "wide"], ["Comedy", "Work", "Friendship"], [10, 10, 8], 28, { pub: 83, watch: ["PlayNorte"], out: 24, kind: "season", part: "4", story: "The backup cast of a musical that has not missed a night in thirty years.", cast: "Suri Valdane as Bea, Davi Montrose as Lorenzo, Ilka Morven as Stage Manager Kit", mine: { status: "finished", score: 86, from: 131, to: 99, scored: 28 } }),
  series("The Tidewardens", 0, "Anselm Roque", ["whale", "mint", "slab"], ["Fantasy", "Adventure", "Mythology"], [10], 55, { pub: 81, out: -39, release: "running", watch: ["Orbita+"], story: "Four families take turns to hold back the sea. This year it is the turn of the one that nobody trusts.", cast: "Tomé Albuquer as Corin Wade, Amara Devlin as Old Maud, Yara Lindqvist as Sister Ebb", facts: { network: "Orbita+", schedule: "Weekly at 20:00", language: "English" }, mine: { status: "in_progress", score: 80, from: 37, to: 3, done: 5, scored: 5 } }),
  series("Motel Andromeda", 2024, "Wren Halloway", ["orbit", "neon", "mono"], ["Sci-fi", "Dark comedy", "Space"], [8, 8], 44, { pub: 78, watch: ["Orbita+"], story: "The last motel before the edge of the galaxy has eleven rooms, one towel and a strict policy about the ice machine.", cast: "Lena Fairwick as Dot, Bastien Okoro as Room 6", mine: { status: "in_progress", from: 23, to: 5, done: 11, scored: 7 } }),
  series("Small Gods of Apartment 6B", 2023, "Priya Dastane", ["petals", "lemon", "hand"], ["Fantasy", "Slice of life", "Comedy"], [12], 31, { pub: 80, story: "The gods of lost keys, warm bread and Tuesday share a flat, and the rent is late.", cast: "Amara Devlin as Tuesday, Davi Montrose as Warm Bread", mine: { status: "finished", score: 79, from: 290, to: 268, scored: 12 } }),
  series("Kitchen Table Diplomacy", 2024, "Oskar Penhall", ["cup", "sand", "serif"], ["Documentary", "Food", "Politics"], [6], 47, { pub: 77, story: "Six peace talks that began with somebody burning the rice.", mine: { status: "finished", score: 74, from: 156, to: 149 } }),
  series("Room for One More Ghost", 2018, "Odile Brandt", ["cat", "plum", "serif"], ["Ghosts", "Comedy", "Family"], [6, 6], 26, { pub: 82, story: "A very haunted guest house gets its first living guest.", cast: "Ilka Morven as Mrs. Vesper, Henrik Solbakk as The Colonel", mine: { status: "finished", score: 82, from: 452, to: 436 } }),
  series("The Butcher's Almanac", 2020, "Teodor Valk", ["eye", "blood", "heavy"], ["Horror", "Serial killer", "Thriller"], [10, 10], 51, { pub: 72, story: "Each chapter of an old farming almanac predicts a murder. The new edition is out in spring.", mine: { status: "dropped", score: 41, from: 188, to: 181, done: 4, review: "Well made, and not for me. I kept looking at the lamp instead of the screen." } }),
  series("North of Nowhere Fast", 2025, "Cassio Ferreval", ["peaks", "sand", "slab"], ["Western", "Adventure"], [8], 49, { pub: 84, watch: ["Nebbo"], story: "Two sisters deliver a piano across a desert that has not decided where it ends.", mine: { status: "planned", from: 19 } }),
  series("The Lamplighters' Strike", 2022, "Inês Quintal", ["city", "ember", "serif"], ["History", "Society", "Drama"], [8], 56, { pub: 79, story: "One night in 1887, the whole city stayed dark.", mine: { status: "planned", from: 88 } }),

  anime("Lantern Street Exorcists", 2022, "Studio Kazebune", ["tower", "dusk", "heavy"], ["Supernatural", "Action", "Monsters"], 24, {
    pub: 87, watch: ["Lumira"], original: "提灯通りの祓い屋",
    story: "By day, a street of small shops. By night, the only place in the city where a ghost can file a complaint. Hina inherits her grandmother's lantern, and the paperwork that comes with it.",
    cast: "Haruka Shirase as Hina Tachibana, Daigo Murasame as Boiler Oni, Aoi Tsukihara as The Umbrella, Kaito Renjou as Master Suzu",
    crew: "Natsuo Hibarigi as Creator, Mirelle Asante as Composer", facts: { based_on: "Manga", schedule: "Saturdays at 23:30" },
    mine: { status: "finished", score: 92, from: 118, to: 96, tags: ["favorite"], scored: 24, banner: true, review: "Came for the monsters, stayed for the counter where they take a number and wait. Episode 17 has no fight at all, and it is the best one." },
  }),
  anime("Blade of the Ninth Autumn", 2018, "Amber Kite", ["blade", "ember", "serif"], ["Samurai", "Drama", "Revenge"], 26, { pub: 91, original: "九つ目の秋の刃", story: "A swordsman has sworn to fight only in autumn. His enemies have a calendar too.", cast: "Kaito Renjou as Shigure, Mio Hoshikage as Nadeshiko, Daigo Murasame as The Monk", crew: "Tetsuhiko Orito as Creator, Lior Vantongeren as Composer", facts: { based_on: "Manga" }, mine: { status: "finished", score: 96, from: 62, to: 44, before: [[640, 611]], tags: ["favorite", "rewatch"], scored: 26, review: "The second time I noticed that the leaves fall slower each episode, until the last one, where they stop." } }),
  anime("Echoes from Dormitory K", 2021, "Paper Lantern Works", ["maze", "noir", "mono"], ["Psychological", "Mystery", "School"], 13, { pub: 85, story: "Thirteen students, twelve rooms, and a corridor that is a little longer every night.", cast: "Mio Hoshikage as Rei, Haruka Shirase as Room 13", mine: { status: "finished", score: 89, from: 151, to: 146, scored: 13 } }),
  anime("Orbital Bento Delivery", 2024, "Paper Lantern Works", ["cup", "candy", "wide"], ["Comedy", "Space", "Food"], 12, { pub: 79, story: "Thirty minutes or it is free, even on the far side of the moon.", cast: "Aoi Tsukihara as Mochi, Kaito Renjou as Captain Tamago", mine: { status: "finished", score: 85, from: 236, to: 228, scored: 12, tags: ["with friends"] } }),
  anime("Rust Garden Mechanica", 0, "Amber Kite", ["mask", "moss", "slab"], ["Sci-fi", "Post-apocalyptic", "Artificial intelligence"], 24, { pub: 86, out: -80, release: "running", watch: ["Nebbo"], story: "The last gardener on Earth is a war machine with one arm and forty-one tomato plants.", cast: "Daigo Murasame as Unit Basil, Haruka Shirase as Ame", mine: { status: "in_progress", score: 88, from: 78, to: 1, done: 11, scored: 11, tags: ["favorite"] } }),
  anime("Starlight Postal Service", 0, "Studio Kazebune", ["moon", "ice", "hand"], ["Slice of life", "Fantasy"], 12, { pub: 80, out: -76, release: "running", story: "Letters to people who moved to other constellations.", cast: "Aoi Tsukihara as Postmaster Lyra", mine: { status: "in_progress", from: 70, to: 6, done: 9, scored: 6 } }),
  anime("Clockwork Shrine Maiden", 2019, "Amber Kite", ["rays", "rose", "serif"], ["Fantasy", "Action"], 12, { pub: 74, story: "The goddess of the shrine needs winding every eleven hours.", mine: { status: "finished", score: 78, from: 322, to: 309, scored: 12 } }),
  anime("My Rival Is a Vending Machine", 2023, "Paper Lantern Works", ["cubes", "lemon", "wide"], ["Comedy", "School"], 12, { pub: 66, story: "He came second in every contest of the school. First place takes coins.", mine: { status: "finished", score: 63, from: 353, to: 341 } }),
  anime("Hundred Demon Karaoke", 2017, "Studio Kazebune", ["dots", "neon", "heavy"], ["Music", "Supernatural", "Comedy"], 11, { pub: 63, story: "If you score under eighty, they keep your voice.", mine: { status: "dropped", score: 48, from: 262, to: 259, done: 3 } }),
  anime("Volleyball at the End of the World", 2020, "Amber Kite", ["rays", "sky", "heavy"], ["Sports", "Post-apocalyptic", "Friendship"], 25, { pub: 83, story: "Six players left on the planet, and exactly one net.", mine: { status: "planned", from: 33 } }),
  film("The Whale Who Kept the Rain", 2023, "Studio Kazebune", ["whale", "sea", "hand"], ["Fantasy", "Family", "Friendship"], 107, { pub: 90, watch: ["Lumira"], original: "雨をしまうクジラ", story: "It has not rained in the village for three years, and Nao knows who has the rain. She only has to ask nicely.", cast: "Haruka Shirase as Nao, Daigo Murasame as The Whale", crew: "Sayo Amemori as Director, Mirelle Asante as Composer", mine: { status: "finished", score: 95, from: 27, to: 27, tags: ["favorite", "cried"], banner: true, review: "I have no notes. I have a wet shirt." } }),
  film("Paper Cranes at Zero Gravity", 2025, "Paper Lantern Works", ["birds", "neon", "thin"], ["Sci-fi", "Romance", "Space"], 96, { pub: 82, story: "She folds one for every day that he is away. In orbit, they have started to fly.", mine: { status: "planned", from: 11 } }),

  manga("Lantern Street Exorcists", 2019, "Natsuo Hibarigi", ["tower", "ember", "heavy"], ["Supernatural", "Action", "Monsters"], 148, 17, { pub: 86, release: "running", original: "提灯通りの祓い屋", story: "The shops of Lantern Street close at eight. The other customers come at nine.", mine: { status: "in_progress", score: 90, from: 92, to: 2, done: 131, owned: 12, scored: 15, tags: ["favorite"] }, facts: { schedule: "Weekly" } }),
  manga("The Girl Who Drew Tomorrow", 2016, "Sayo Amemori", ["eye", "sky", "hand"], ["Drama", "Time travel", "Coming of age"], 62, 8, { pub: 90, story: "Whatever she sketches happens the next day, so she has become very good at drawing nothing.", mine: { status: "finished", score: 95, from: 54, to: 47, owned: 8, scored: 8, tags: ["favorite", "cried"], review: "Eight volumes, and not a page too many. The last chapter is a blank sheet, and I understood it." } }),
  manga("Blade of the Ninth Autumn", 2012, "Tetsuhiko Orito", ["blade", "noir", "serif"], ["Samurai", "Drama", "Revenge"], 140, 15, { pub: 89, story: "The story that made a generation afraid of September.", mine: { status: "finished", score: 91, from: 505, to: 468, owned: 15, scored: 9 } }),
  manga("Umbrella Repair Shop", 2020, "Sayo Amemori", ["rain", "paper", "slab"], ["Slice of life", "Work"], 45, 6, { pub: 81, story: "Every broken umbrella comes with a story of where it was going.", mine: { status: "finished", score: 83, from: 142, to: 136, owned: 4, scored: 6 } }),
  manga("Ink & Iron", 2014, "Tetsuhiko Orito", ["blocks", "blood", "heavy"], ["Martial arts", "Action", "History"], 203, 22, { pub: 84, story: "A calligrapher and a blacksmith settle a debt in the only language they share.", mine: { status: "finished", score: 87, from: 330, to: 276 } }),
  manga("Moss Kingdom Chronicle", 2018, "Rin Kuzuha", ["forest", "moss", "serif"], ["Fantasy", "Adventure", "Politics"], 96, 11, { pub: 83, release: "running", story: "The throne is a tree stump, and the heir is four inches tall.", mine: { status: "in_progress", from: 31, to: 4, done: 40, owned: 3 } }),
  manga("Goodnight, Kaiju", 2021, "Rin Kuzuha", ["peaks", "plum", "wide"], ["Monsters", "Family", "Comedy"], 30, 4, { pub: 78, story: "Somebody has to put it to bed.", mine: { status: "finished", score: 77, from: 219, to: 216 } }),
  manga("The Salaryman Who Would Be Dragon", 2017, "Goro Minakuchi", ["stairs", "ember", "heavy"], ["Comedy", "Fantasy", "Work"], 110, 12, { pub: 70, story: "Promotion, at last.", mine: { status: "dropped", score: 52, from: 304, to: 297, done: 22 } }),
  manga("Afterimage Station", 2023, "Sayo Amemori", ["tracks", "ice", "thin"], ["Mystery", "Sci-fi"], 28, 4, { pub: 84, story: "The people waiting on platform four left an hour ago.", mine: { status: "planned", from: 22 } }),
  manga("Seven Ways to Lose a Duel", 2022, "Goro Minakuchi", ["rays", "paper", "slab"], ["Comedy", "Martial arts"], 57, 6, { pub: 76, release: "running", story: "He has tried five so far.", mine: { status: "planned", from: 47 } }),

  book("The Saltglass Coast", 2015, "Odile Brandt", ["waves", "sea", "serif"], ["Mystery", "Drama", "Family"], 412, { pub: 88, story: "The novel behind the film: a town, a tide, and seven years of letters that nobody dared to open.", cast: "Ilka Storm as Protagonist, Tobias Reed as Fisherman, Uncle Bertil as Storyteller", mine: { status: "finished", score: 98, from: 380, to: 366, before: [[1105, 1090]], tags: ["favorite", "book club"], banner: true, review: "I read the last forty pages standing up in the kitchen. Then I went to the sea to check." } }),
  book("What the Lighthouse Swallowed", 2018, "Odile Brandt", ["lighthouse", "blood", "serif"], ["Gothic", "Mystery", "Cosmic horror"], 368, { pub: 82, story: "The light turns once every nine seconds. Lately, it has been skipping one.", mine: { status: "finished", score: 88, from: 69, to: 58, tags: ["book club"] } }),
  book("The Last Honest Automaton", 2022, "Priya Dastane", ["mask", "sand", "slab"], ["Sci-fi", "Artificial intelligence", "Philosophy"], 396, { pub: 85, story: "A machine that cannot lie is called to the witness stand.", mine: { status: "finished", score: 90, from: 128, to: 113, tags: ["book club"], review: "The cross-examination takes ninety pages, and I would have read ninety more." } }),
  book("A Dictionary of Small Storms", 2021, "Priya Dastane", ["rain", "sky", "serif"], ["Romance", "Grief"], 288, { pub: 80, story: "From A, for argument, to Z, for the sound of sleeping beside someone again.", mine: { status: "finished", score: 84, from: 185, to: 177 } }),
  book("The Tea Thief of Calder Row", 2020, "Bettina Crowle", ["cup", "moss", "slab"], ["Mystery", "Comedy", "Food"], 312, { pub: 77, story: "Nothing else is ever missing. Only the tea, and only the good tea.", mine: { status: "finished", score: 80, from: 224, to: 218 } }),
  book("Letters to a Drowned City", 2008, "Anselm Roque", ["city", "sea", "thin"], ["History", "Grief"], 256, { pub: 79, story: "The post office was the last building to go under, and it is still open.", mine: { status: "finished", score: 73, from: 410, to: 402 } }),
  book("The Arithmetic of Foxes", 2011, "Anselm Roque", ["forest", "ember", "serif"], ["Fantasy", "Mythology"], 344, { pub: 83, story: "One fox is a tale. Two are a warning. Three are a sum.", mine: { status: "in_progress", from: 17, to: 1, done: 212, tags: ["book club"] } }),
  book("Nine Hundred Rooms", 2019, "Cassio Ferreval", ["key", "paper", "serif"], ["Fantasy", "Gothic", "Philosophy"], 624, { pub: 86, story: "The hotel has a room for everybody who ever lived. Yours has been ready for some time.", mine: { status: "in_progress", from: 40, to: 9, done: 118 } }),
  book("Meridian Burning", 2016, "Cassio Ferreval", ["rays", "blood", "heavy"], ["War", "Alternate history"], 702, { pub: 69, story: "An empire draws a line around the world and sets it on fire.", mine: { status: "dropped", score: 44, from: 256, to: 240, done: 140, review: "A hundred and forty pages of maps. I like maps. Not that many." } }),
  book("How to Fold a River", 2024, "Bettina Crowle", ["maze", "ice", "hand"], ["Adventure", "Magic"], 240, { pub: 81, story: "Step one: ask it.", mine: { status: "planned", from: 8 } }),
  book("The Orchard at the End of Winter", 2023, "Odile Brandt", ["petals", "rose", "serif"], ["Drama", "Family", "Magic"], 336, { pub: 84, story: "Four sisters, five trees, and a will that names only the trees.", mine: { status: "planned", from: 44, tags: ["book club"] } }),

  comic("Captain Monsoon", 2018, "Dara Whitlock", ["rays", "sea", "heavy"], ["Superheroes", "Action", "Satire"], 48, { release: "running", story: "Her power is weather, and her weakness is small talk.", crew: "Ignacio Vell as Penciler", mine: { status: "in_progress", score: 85, from: 84, to: 7, done: 37, scored: 37 } }),
  comic("Gutterglass", 2019, "Milo Trask", ["maze", "blood", "mono"], ["Crime", "Cyberpunk", "Detective"], 24, { story: "A private eye with a glass eye, in a city that watches back through it.", crew: "Ignacio Vell as Penciler", mine: { status: "finished", score: 91, from: 112, to: 103, tags: ["favorite"], scored: 24, review: "Issue 11 is drawn entirely in reflections. I had to turn the page upside down twice, and it was worth it." } }),
  comic("The Unpaid Interns of Doom", 2021, "Dara Whitlock", ["mask", "candy", "wide"], ["Comedy", "Work", "Superheroes"], 12, { story: "Somebody has to feed the sharks.", mine: { status: "finished", score: 88, from: 163, to: 159, scored: 12 } }),
  comic("Moth & Lantern", 2022, "Edda Sorrel", ["moon", "sand", "hand"], ["Fantasy", "Romance"], 6, { story: "A love story with a very predictable problem.", mine: { status: "finished", score: 79, from: 247, to: 246 } }),
  comic("Sidewalk Titans", 2015, "Milo Trask", ["city", "lemon", "heavy"], ["Superheroes", "Society"], 30, { story: "Giants, rent control and one very patient mayor.", mine: { status: "finished", score: 70, from: 398, to: 385 } }),
  comic("Neon Abbey", 2023, "Edda Sorrel", ["arches", "neon", "thin"], ["Cyberpunk", "Religion", "Mystery"], 18, { story: "The monks keep the last server that has never been switched off.", mine: { status: "planned", from: 36 } }),

  music("Low Tide Radio", 2021, "The Paper Harbors", ["waves", "sea", "thin"], ["Music"], 11, 43, { pub: 86, facts: { genres: "Dream pop, Folk" }, story: "Recorded in a boathouse, with the doors open.", mine: { status: "finished", score: 95, from: 34, to: 34, before: [[148, 148], [260, 260], [372, 372]], tags: ["favorite"], scored: 11, review: "You can hear the actual tide on track six. They kept it in. Of course they did." } }),
  music("Varanda Azul", 2019, "Dalva Serena", ["blocks", "sky", "hand"], ["Music"], 10, 38, { pub: 84, facts: { genres: "MPB, Samba-jazz", language: "pt" }, story: "Ten songs for one hammock.", mine: { status: "finished", score: 92, from: 83, to: 83, before: [[208, 208]], tags: ["favorite"], scored: 10 } }),
  music("Hollow Crown Valley (Original Soundtrack)", 2023, "Mirelle Asante", ["peaks", "dusk", "serif"], ["Music", "Fantasy"], 22, 96, { pub: 88, facts: { format: "Soundtrack", genres: "Orchestral" }, story: "The music of the game, played by an orchestra that was asked to sound tired.", mine: { status: "finished", score: 90, from: 105, to: 105, scored: 9 } }),
  music("Ultraviolet Sundays", 2024, "Velvet Meridian", ["dots", "plum", "wide"], ["Music"], 12, 47, { pub: 80, facts: { genres: "Synth-pop" }, mine: { status: "finished", score: 88, from: 19, to: 19, scored: 12 } }),
  music("Maps of the Inland Sea", 2023, "The Paper Harbors", ["whale", "ice", "thin"], ["Music"], 9, 51, { pub: 82, facts: { genres: "Folk, Ambient" }, mine: { status: "finished", score: 86, from: 192, to: 192, scored: 9 } }),
  music("Hymns for Vending Machines", 2022, "Cobalt Choir", ["cubes", "neon", "mono"], ["Music"], 8, 34, { pub: 77, facts: { genres: "Electronic, Choral" }, mine: { status: "finished", score: 81, from: 281, to: 281, scored: 8 } }),
  music("Blue Elevator", 2016, "Nina Arroyo Trio", ["vinyl", "ice", "serif"], ["Music"], 7, 41, { pub: 83, facts: { genres: "Jazz" }, mine: { status: "finished", score: 78, from: 433, to: 433 } }),
  music("Everything Loud Forever", 2018, "Tin Satellites", ["bars", "blood", "heavy"], ["Music"], 13, 58, { pub: 61, facts: { genres: "Noise rock" }, mine: { status: "finished", score: 58, from: 313, to: 313, review: "Truth in advertising." } }),
  music("Songs from a Parked Car", 2025, "Dalva Serena", ["vinyl", "ember", "slab"], ["Music"], 11, 42, { pub: 81, facts: { genres: "MPB, Soul", language: "pt" }, mine: { status: "planned", from: 14 } }),

  game("Hollow Crown Valley", 2023, "Fernhollow Games", ["peaks", "moss", "serif"], ["Fantasy", "Adventure", "Dark fantasy"], 60, {
    pub: 93, story: "The king is dead, the crown is empty, and it still gives orders. Cross a valley where every hill was once a knight.",
    crew: "Mirelle Asante as Composer", facts: { publisher: "Fernhollow Games", age_rating: "M" },
    mine: { status: "finished", score: 96, from: 146, to: 106, done: 64, tags: ["favorite"], banner: true, review: "Sixty-four hours, and I still take the long road past the sleeping knights. The last boss asks if you are tired. I was, and I said no." },
  }),
  game("Parry Queen", 2024, "Tin Parade", ["blade", "candy", "heavy"], ["Action", "Martial arts"], 28, { pub: 86, story: "She has no attack button. She has never needed one.", mine: { status: "finished", score: 93, from: 38, to: 21, done: 31, tags: ["favorite"] } }),
  game("The Cats of Cathedral Hill", 2025, "Low Orbit Club", ["cat", "dusk", "slab"], ["Detective", "Mystery", "Comedy"], 7, { pub: 88, story: "Twelve cats saw the murder. Eleven will say anything for a sardine.", mine: { status: "finished", score: 91, from: 66, to: 63, done: 7, before: [[91, 89]], tags: ["favorite", "rewatch"] } }),
  game("Saltglass: Tidebound", 2025, "Nine Lanterns", ["boat", "sea", "thin"], ["Mystery", "Adventure"], 35, { pub: 84, story: "Sail between the letters. A game set in the world of the novel, forty years before it.", crew: "Odile Brandt as Writer", facts: { publisher: "Nine Lanterns", based_on: "The Saltglass Coast, by Odile Brandt" }, mine: { status: "in_progress", score: 87, from: 18, to: 0, done: 23, banner: true } }),
  game("Turnip Republic", 2022, "Tin Parade", ["forest", "lemon", "wide"], ["Slice of life", "Politics", "Comedy"], 80, { pub: 87, story: "Grow turnips. Win elections. In that order.", mine: { status: "finished", score: 89, from: 244, to: 172, done: 78, tags: ["with friends"] } }),
  game("Night Shift at the Moon Arcade", 2021, "Low Orbit Club", ["moon", "neon", "mono"], ["Horror", "Space"], 9, { pub: 82, story: "The machines switch themselves on at three. Do not beat their scores.", mine: { status: "finished", score: 84, from: 59, to: 55, done: 9 } }),
  game("Dungeon Accountant", 2023, "Tin Parade", ["cubes", "moss", "slab"], ["Comedy", "Fantasy", "Work"], 14, { pub: 78, story: "Heroes come and go. The receipts stay.", mine: { status: "finished", score: 75, from: 271, to: 263, done: 14 } }),
  game("Gravity Golf Deluxe", 2020, "Nine Lanterns", ["orbit", "lemon", "wide"], ["Sports", "Space"], 6, { pub: 70, story: "Par is relative.", mine: { status: "finished", score: 66, from: 346, to: 344, done: 6, tags: ["with friends"] } }),
  game("Deep Sea Librarian", 2022, "Fernhollow Games", ["whale", "mint", "serif"], ["Mystery", "Cosmic horror"], 18, { pub: 85, story: "Four thousand meters down, somebody is overdue.", mine: { status: "in_progress", from: 13, to: 5, done: 5 } }),
  game("Iron Meridian IV", 2019, "Grand Arsenal", ["tracks", "noir", "heavy"], ["War", "Action"], 11, { pub: 68, story: "The fourth war to end all wars.", mine: { status: "dropped", score: 50, from: 206, to: 204, done: 3 } }),
  game("Wandering Sword Atlas", 2024, "Nine Lanterns", ["tower", "sand", "serif"], ["Samurai", "Adventure"], 60, { pub: 90, story: "The map is drawn by walking.", mine: { status: "planned", from: 25 } }),
  game("Rally of the Lost Highways", 2021, "Grand Arsenal", ["tracks", "candy", "heavy"], ["Sports", "Adventure"], 12, { pub: 79, story: "No road, no map, and one very good song on the radio.", mine: { status: "planned", from: 71, tags: ["with friends"] } }),

  podcast("The Cold Case Kettle", 2020, "Bettina Crowle", ["cup", "noir", "mono"], ["True crime", "Comedy"], [142], 48, { pub: 84, release: "running", story: "Two retired judges, one unsolved case, and a pot of tea that lasts as long as the episode.", mine: { status: "in_progress", score: 87, from: 160, to: 0, done: 138, tags: ["favorite"], scored: 9 } }),
  podcast("Overheard in Orbit", 2023, "Low Orbit Club", ["bars", "dusk", "thin"], ["Sci-fi", "Mystery", "Space"], [10, 10], 32, { pub: 88, story: "Twenty recordings from a station that was never launched.", mine: { status: "finished", score: 94, from: 88, to: 70, scored: 20, tags: ["favorite"], review: "Wear headphones for the seventh one. Do not wear headphones for the eighth." } }),
  podcast("Ask a Medieval Plumber", 2024, "Oskar Penhall", ["key", "sand", "slab"], ["History", "Comedy"], [51], 36, { pub: 79, release: "running", story: "You have questions about castles. He has answers, and they are all about drains.", mine: { status: "in_progress", score: 79, from: 45, to: 3, done: 22 } }),
  podcast("Two Maps and a Microphone", 2018, "Inês Quintal", ["waves", "sand", "serif"], ["History", "Adventure"], [60], 41, { pub: 82, story: "Two maps of the same place that do not agree, and the reason why.", mine: { status: "finished", score: 82, from: 299, to: 203 } }),
  podcast("Startup Séance", 2022, "Milo Trask", ["dots", "plum", "wide"], ["Work", "Ghosts"], [35], 55, { pub: 58, story: "Founders pitch to investors who are no longer with us.", mine: { status: "dropped", score: 45, from: 233, to: 229, done: 4 } }),
  podcast("The Slow Cinema Hour", 2021, "Maren Oduya", ["door", "sand", "thin"], ["Documentary"], [44], 62, { pub: 81, story: "One film, one shot, one hour.", mine: { status: "planned", from: 52 } }),

  audiobook("The Saltglass Coast", 2016, "Odile Brandt", ["lighthouse", "ice", "serif"], ["Mystery", "Drama", "Family"], 31, 742, { crew: "Amara Devlin as Narrator", story: "The whole novel, read by the voice that later played the mother in the film.", mine: { status: "finished", score: 93, from: 26, to: 13, tags: ["favorite"] } }),
  audiobook("The Last Honest Automaton", 2022, "Priya Dastane", ["mask", "ice", "mono"], ["Sci-fi", "Artificial intelligence"], 28, 655, { crew: "Henrik Solbakk as Narrator", story: "Read without a single change of tone, and that is the point.", mine: { status: "in_progress", from: 10, to: 1, done: 310 } }),
  audiobook("Voices Under the Ice", 2019, "Edda Sorrel", ["peaks", "ice", "thin"], ["Horror", "Survival"], 22, 540, { crew: "Yara Lindqvist as Narrator", story: "The drill stopped at three kilometers, because something knocked.", mine: { status: "finished", score: 85, from: 189, to: 174 } }),
  audiobook("Breakfast with Volcanoes", 2021, "Suri Valdane", ["peaks", "ember", "hand"], ["Biography", "Adventure"], 16, 412, { crew: "Suri Valdane as Narrator", story: "Thirty years of field work, and as many burnt eggs.", mine: { status: "finished", score: 80, from: 287, to: 280 } }),
  audiobook("The Midnight Gardener's Handbook", 2020, "Bettina Crowle", ["petals", "neon", "serif"], ["Magic", "Slice of life"], 14, 365, { crew: "Lena Fairwick as Narrator", story: "What to plant when nobody is looking.", mine: { status: "planned", from: 39 } }),

  board("Lighthouse Keepers' Guild", 2021, "Edda Sorrel", ["lighthouse", "dusk", "slab"], ["Work", "Adventure"], "1–4", "60–90 min", { pub: 82, story: "Keep the light on, keep the ships off the rocks, and keep the soup warm.", mine: { status: "finished", score: 92, from: 20, to: 20, before: [[90, 90], [194, 194], [336, 336]], tags: ["favorite", "with friends"], review: "Four nights, four wrecks, and we have already picked the fifth date." } }),
  board("The Night Ferry", 2023, "Ignacio Vell", ["boat", "neon", "serif"], ["Mystery", "Ghosts"], "2–5", "40 min", { pub: 80, story: "Everyone on board is dead, except one player. Nobody knows which.", mine: { status: "in_progress", score: 88, from: 62, to: 8, tags: ["with friends"] } }),
  board("Moss & Mushrooms", 2022, "Rin Kuzuha", ["hexes", "moss", "hand"], ["Family"], "2–4", "45 min", { pub: 77, story: "A slow race between two things that grow in the dark.", mine: { status: "finished", score: 83, from: 121, to: 121, tags: ["with friends"] } }),
  board("Dragon Tax Season", 2020, "Dara Whitlock", ["cubes", "ember", "slab"], ["Fantasy", "Comedy"], "3–5", "90–120 min", { pub: 74, story: "Fill in the form before it wakes up.", mine: { status: "finished", score: 77, from: 253, to: 253, tags: ["with friends"] } }),
  board("Hexhaven", 2017, "Goro Minakuchi", ["hexes", "sand", "heavy"], ["War", "Politics"], "2–6", "120–180 min", { pub: 72, story: "Six provinces, one winter, no friends by the end.", mine: { status: "finished", score: 61, from: 359, to: 359 } }),
  board("Caravan of Small Disasters", 2024, "Edda Sorrel", ["stairs", "sand", "slab"], ["Adventure", "Comedy"], "1–5", "60 min", { pub: 79, story: "You will lose the camel. The question is when.", mine: { status: "planned", from: 21, tags: ["with friends"] } }),

  video("I Walked the Length of an Imaginary River", 2024, "Slow Atlas", ["waves", "mint", "serif"], ["Documentary", "Adventure"], 96, { story: "No music and no talking: a man, a tent, and a river that he drew himself.", mine: { status: "finished", score: 90, from: 30, to: 30, tags: ["favorite"] } }),
  video("Why Every Fantasy Map Has a Mountain Range", 2023, "Cartographic Nonsense", ["peaks", "paper", "slab"], ["Documentary", "Fantasy"], 38, { mine: { status: "finished", score: 86, from: 116, to: 116 } }),
  video("Restoring an Arcade Machine That Never Existed", 2022, "Solder & Sons", ["cubes", "candy", "mono"], ["Documentary", "Work"], 51, { mine: { status: "finished", score: 82, from: 212, to: 212 } }),
  video("The Four-Hour History of a Fictional Toaster", 2025, "Cartographic Nonsense", ["rays", "lemon", "wide"], ["Documentary", "Comedy", "History"], 242, { mine: { status: "in_progress", from: 5, to: 4, done: 95 } }),
  video("How to Cook Stone Soup, Seriously", 2024, "Pan Theory", ["cup", "ember", "heavy"], ["Food", "Comedy"], 22, { mine: { status: "planned", from: 9 } }),
];

/** What is not in the list: for the search, Discover, the Calendar and the seasons. */
const OUTSIDE: Made[] = [
  movie("The Grand Umbrella Heist", 0, "Wren Halloway", ["rain", "candy", "wide"], ["Heist", "Comedy", "Crime"], 116, { pub: 81, out: -11, story: "Seven thieves, one storm, and four thousand identical black umbrellas.", cast: "Suri Valdane as Drizzle, Bastien Okoro as Gale" }),
  movie("Snow Falls Upward", 0, "Inês Quintal", ["peaks", "sky", "thin"], ["Drama", "Fantasy", "Grief"], 133, { pub: 87, out: -25, story: "A widower climbs after the only thing that is leaving faster than he is." }),
  movie("Hotel for Retired Villains", 0, "Rafael Sorell", ["key", "plum", "slab"], ["Comedy", "Superheroes"], 99, { pub: 73, out: -33, story: "The breakfast is at eight. The revenge is at nine." }),
  movie("Paper Tigers of Mercury", 0, "Teodor Valk", ["eye", "ember", "heavy"], ["Action", "Space", "Politics"], 124, { pub: 69, out: -4, story: "Two armies made of nothing but posters." }),
  movie("The Second Sunrise", 0, "Maren Oduya", ["rays", "dusk", "serif"], ["Sci-fi", "Mystery"], 127, { out: 6, release: "upcoming", story: "It came up again at noon, and nobody at the office mentioned it." }),
  movie("Marrow Lake", 0, "Wren Halloway", ["whale", "noir", "serif"], ["Horror", "Cosmic horror"], 103, { out: 13, release: "upcoming", story: "The lake is only four feet deep. They have not found the bottom." }),
  movie("Captain Monsoon: First Rain", 0, "Rafael Sorell", ["rays", "sea", "heavy"], ["Superheroes", "Action", "Satire"], 138, { out: 20, release: "upcoming", facts: { based_on: "Comic" }, story: "The comic comes to the theaters, with an umbrella for each seat." }),
  movie("An Orchestra of One", 0, "Inês Quintal", ["bars", "rose", "serif"], ["Music", "Drama", "Biography"], 118, { out: 34, release: "upcoming", story: "She played all forty parts, on forty nights, for the same empty hall." }),
  movie("The Clockmaker's Funeral", 2014, "Teodor Valk", ["petals", "noir", "serif"], ["Mystery", "Gothic"], 121, { pub: 85, story: "At the service, all the clocks of the town stopped. One started." }),
  movie("Neon Sparrow", 1998, "Wren Halloway", ["birds", "candy", "heavy"], ["Cyberpunk", "Action"], 108, { pub: 83, story: "The courier with paper wings, and the city that wants them back." }),
  movie("Dust on the Violin", 2009, "Maren Oduya", ["arches", "sand", "serif"], ["Drama", "Music", "Family"], 129, { pub: 80, story: "Three brothers inherit one violin." }),

  series("The Night Bakery", 0, "Priya Dastane", ["cup", "dusk", "hand"], ["Slice of life", "Food", "Drama"], [8], 34, { pub: 83, out: -9, release: "running", watch: ["Lumira"], story: "Open from midnight to six, for the people who need bread and a chair." }),
  series("Cloud Court", 0, "Cassio Ferreval", ["arches", "ice", "serif"], ["Fantasy", "Politics", "Satire"], [10], 50, { out: 4, release: "upcoming", story: "The weather is on trial, and it has hired a good lawyer." }),
  series("Parallel Parents", 0, "Odile Brandt", ["dots", "sky", "wide"], ["Sci-fi", "Family", "Comedy"], [12], 27, { out: 12, release: "upcoming", kind: "season", part: "2", story: "The same family, in two worlds, with one school run." }),
  series("The Ferryman's Union", 0, "Anselm Roque", ["boat", "moss", "slab"], ["Mythology", "Work", "Dark comedy"], [8], 45, { out: 25, release: "upcoming", story: "Two coins has not been a fair wage for three thousand years." }),
  series("Blue Hour Precinct", 2012, "Teodor Valk", ["city", "ice", "heavy"], ["Crime", "Detective", "Drama"], [13, 13, 13], 43, { pub: 86, story: "Every case in the last hour before dawn." }),
  series("Tomorrow's Weather, Yesterday", 2019, "Priya Dastane", ["moon", "sky", "thin"], ["Time travel", "Comedy", "Romance"], [10, 10], 30, { pub: 82, story: "A forecaster who is always right, one day late." }),
  series("Five Acres of Fog", 2016, "Odile Brandt", ["forest", "noir", "serif"], ["Mystery", "Gothic", "Family"], [6, 6], 54, { pub: 84, story: "The farm is five acres. The fence is six." }),

  anime("Moonlit Ramen Detective", 0, "Paper Lantern Works", ["cup", "neon", "heavy"], ["Detective", "Food", "Mystery"], 12, { pub: 82, out: -84, release: "running", story: "He reads the case in the broth." }),
  anime("The Duke's Third Reincarnation Went Fine, Actually", 0, "Amber Kite", ["petals", "candy", "wide"], ["Fantasy", "Comedy"], 13, { pub: 71, out: -82, release: "running", story: "No revenge, no harem, and a very good library." }),
  anime("Skyrail Symphony", 0, "Studio Kazebune", ["tracks", "dusk", "serif"], ["Music", "Adventure", "Coming of age"], 24, { pub: 85, out: -75, release: "running", story: "An orchestra lives on a train that never stops, so nobody has heard the end of a concert." }),
  anime("Glass Samurai Zero", 0, "Amber Kite", ["blade", "ice", "thin"], ["Samurai", "Sci-fi"], 12, { pub: 77, out: -71, release: "running", story: "One strike. Whichever of them breaks." }),
  anime("Kitsune Tax Office", 0, "Paper Lantern Works", ["mask", "lemon", "slab"], ["Comedy", "Supernatural", "Work"], 10, { pub: 76, out: -68, release: "running", facts: { format: "ONA" }, kind: "ona", story: "They know what you did, and they know what you can deduct." }),
  anime("Dreaming Submarine Club", 0, "Studio Kazebune", ["whale", "dusk", "hand"], ["Slice of life", "School"], 12, { pub: 80, out: -78, release: "running", story: "Four girls, one pool, and a periscope." }),
  film("Festival of Falling Stars", 0, "Studio Kazebune", ["dots", "dusk", "serif"], ["Romance", "Fantasy"], 112, { pub: 88, out: -30, kind: "movie", story: "Each star that falls is a wish that somebody gave back." }),
  anime("Winter Moth Alchemist", 0, "Amber Kite", ["moon", "ice", "serif"], ["Fantasy", "Magic", "Drama"], 24, { out: 12, release: "upcoming", story: "She turns lead into light, for one night each." }),
  anime("Gearheart Academy", 0, "Paper Lantern Works", ["cubes", "sand", "wide"], ["School", "Sci-fi", "Friendship"], 12, { out: 15, release: "upcoming", story: "Bring your own heart. Spare parts are in the lab." }),
  anime("Lantern Street Exorcists Season 2", 0, "Studio Kazebune", ["tower", "neon", "heavy"], ["Supernatural", "Action", "Monsters"], 12, { pub: 88, out: -73, release: "running", story: "The street has a new shop, and nobody remembers who built it." }),
  anime("Summer of the Tin Giants", 0, "Amber Kite", ["mask", "sky", "slab"], ["Sci-fi", "Family", "Friendship"], 12, { pub: 84, out: -172, story: "They sleep in the rice fields, and one of them snores." }),
  anime("Poolside Phantom", 0, "Paper Lantern Works", ["waves", "ice", "hand"], ["Ghosts", "Comedy", "Romance"], 12, { pub: 73, out: -168, story: "He only appears after three. She only swims after three." }),

  manga("Crow Letters", 0, "Natsuo Hibarigi", ["birds", "paper", "serif"], ["Supernatural", "Mystery"], 21, 2, { pub: 82, out: -60, release: "running", story: "The crows deliver the mail that the post office refuses." }),
  manga("My Neighbor the Volcano", 0, "Rin Kuzuha", ["peaks", "ember", "wide"], ["Comedy", "Slice of life"], 14, 1, { pub: 80, out: -42, release: "running", story: "He is quiet, mostly." }),
  manga("Tower of Rust", 0, "Park Hanbyeol", ["tower", "sand", "heavy"], ["Action", "Dystopia"], 33, 3, { pub: 78, out: -70, release: "running", kind: "manhwa", facts: { format: "Manhwa" }, story: "Ten thousand floors, and the lift is broken." }),
  manga("The Jade Accountant", 0, "Lin Zhaoyue", ["hexes", "mint", "slab"], ["Fantasy", "Work", "Comedy"], 40, 3, { pub: 77, out: -51, release: "running", kind: "manhua", facts: { format: "Manhua" }, story: "Immortality, minus expenses." }),
  manga("Lighthouse for Two", 2017, "Sayo Amemori", ["lighthouse", "rose", "hand"], ["Romance", "Slice of life"], 38, 5, { pub: 85, story: "One light, two shifts, and a note on the fridge." }),
  manga("The Swordsmith's Apprentice Sleeps In", 2015, "Tetsuhiko Orito", ["blade", "lemon", "slab"], ["Samurai", "Comedy"], 88, 10, { pub: 83, story: "The best blade in the province is always a little late." }),
  manga("Orchid Protocol", 2021, "Goro Minakuchi", ["petals", "neon", "mono"], ["Cyberpunk", "Psychological", "Spies"], 54, 7, { pub: 84, story: "The password is a flower, and it is dying." }),

  book("The Museum of Unsent Mail", 2020, "Odile Brandt", ["door", "paper", "serif"], ["Mystery", "Grief", "Romance"], 352, { pub: 87, story: "Every drawer is a letter that somebody could not send. One of them is addressed to the guard." }),
  book("A Short History of Doors", 2013, "Cassio Ferreval", ["door", "ember", "serif"], ["Philosophy", "Fantasy"], 296, { pub: 81, story: "The first one was built to keep the wind in." }),
  book("The Salt Accountant", 2017, "Bettina Crowle", ["cubes", "paper", "slab"], ["History", "Crime"], 418, { pub: 79, story: "The war was won by the only man who counted the barrels twice." }),
  book("Moonfall for Beginners", 2022, "Priya Dastane", ["moon", "lemon", "hand"], ["Sci-fi", "Dark comedy", "Survival"], 324, { pub: 83, story: "Chapter one: do not look up. Chapter two: fine, look up." }),
  book("The Fox Who Married Winter", 2006, "Anselm Roque", ["forest", "ice", "serif"], ["Fantasy", "Mythology", "Romance"], 270, { pub: 85, story: "It was a small ceremony, and nobody has been warm since." }),
  book("Every Bridge but One", 1999, "Cassio Ferreval", ["arches", "paper", "thin"], ["War", "Drama"], 480, { pub: 82, story: "They had orders for eleven bridges. There were twelve." }),

  comic("Postcards from Planet Zed", 2024, "Dara Whitlock", ["orbit", "candy", "wide"], ["Sci-fi", "Comedy"], 9, { release: "running", story: "Wish you were here. Bring oxygen." }),
  comic("The Midnight Cartoonist", 2020, "Milo Trask", ["moon", "noir", "heavy"], ["Mystery", "Dark fantasy"], 16, { story: "What he draws at night has moved by the morning." }),
  comic("Atlas of Broken Heroes", 2017, "Edda Sorrel", ["blocks", "ember", "slab"], ["Superheroes", "Drama"], 20, { story: "A retirement home on a very strong hill." }),

  music("Lanterns at Low Volume", 0, "The Paper Harbors", ["moon", "sea", "thin"], ["Music"], 10, 44, { pub: 85, out: -12, facts: { genres: "Dream pop" } }),
  music("Second Balcony", 0, "Dalva Serena", ["arches", "rose", "hand"], ["Music"], 9, 36, { out: 9, release: "upcoming", facts: { genres: "MPB" } }),
  music("Slow Electricity", 0, "Velvet Meridian", ["bars", "neon", "wide"], ["Music"], 12, 49, { pub: 78, out: -27, facts: { genres: "Synth-pop" } }),
  music("Choir Practice for Robots", 2020, "Cobalt Choir", ["mask", "neon", "mono"], ["Music"], 9, 39, { pub: 80, facts: { genres: "Electronic, Choral" } }),
  music("Rain Check", 2014, "Nina Arroyo Trio", ["rain", "ice", "serif"], ["Music"], 8, 46, { pub: 84, facts: { genres: "Jazz" } }),
  music("Marrow & Pine", 2017, "Hollis Fenn", ["forest", "sand", "slab"], ["Music"], 10, 40, { pub: 82, facts: { genres: "Folk" } }),

  game("The Glass Orchard", 0, "Fernhollow Games", ["petals", "mint", "serif"], ["Fantasy", "Mystery", "Magic"], 22, { out: 8, release: "upcoming", story: "Grow a memory. Prune it. Eat it." }),
  game("Ember Road", 0, "Grand Arsenal", ["tracks", "blood", "heavy"], ["Post-apocalyptic", "Survival"], 40, { out: 17, release: "upcoming", story: "Keep the fire, keep the car, keep going." }),
  game("Tidebreaker Online", 0, "Nine Lanterns", ["waves", "neon", "heavy"], ["Adventure", "Pirates"], 90, { pub: 74, out: -5, story: "Two hundred players, one very small ocean." }),
  game("Kernel the Popcorn Knight", 0, "Tin Parade", ["dots", "lemon", "wide"], ["Comedy", "Adventure"], 10, { pub: 83, out: -21, story: "A hero with a short fuse." }),
  game("The Shape of Echoes", 2020, "Low Orbit Club", ["maze", "ice", "thin"], ["Mystery", "Psychological"], 8, { pub: 89, story: "You are blindfolded, and the cave is not empty." }),
  game("Knights of the Laundry Room", 2022, "Tin Parade", ["cubes", "sky", "hand"], ["Comedy", "Fantasy"], 15, { pub: 81, story: "One sock is missing. The kingdom will not rest." }),
  game("Lighthouse Keeper Simulator", 2019, "Low Orbit Club", ["lighthouse", "moss", "mono"], ["Work", "Cosmic horror"], 11, { pub: 85, story: "Trim the wick. Log the ships. Do not log the other thing." }),

  podcast("The Museum After Dark", 2022, "Lena Fairwick", ["door", "dusk", "serif"], ["Ghosts", "History"], [36], 39, { pub: 83, story: "The guard of the night shift tells what each room does when it is alone." }),
  podcast("Recipes from Countries That Never Were", 2023, "Suri Valdane", ["cup", "mint", "hand"], ["Food", "Comedy"], [28], 33, { pub: 80, story: "Fictional kitchens, real stains." }),
  podcast("Nine Minutes of Weather", 2019, "Henrik Solbakk", ["rain", "sea", "thin"], ["Slice of life"], [120], 9, { pub: 78, release: "running", story: "A calm man reads the forecast of places that do not exist." }),

  audiobook("The Museum of Unsent Mail", 2021, "Odile Brandt", ["key", "rose", "serif"], ["Mystery", "Grief"], 24, 603, { crew: "Amara Devlin as Narrator", story: "Each letter has its own voice, and all of them are the same one." }),
  audiobook("Every Bridge but One", 2012, "Cassio Ferreval", ["arches", "noir", "thin"], ["War", "Drama"], 40, 911, { crew: "Oskar Penhall as Narrator", story: "Fifteen hours, and the last one is silent for a minute." }),

  board("The Clock Thieves", 2019, "Ignacio Vell", ["petals", "sand", "slab"], ["Heist", "Time travel"], "2–4", "50 min", { pub: 81, story: "Steal an hour. Spend it before the others notice." }),
  board("Small Town, Large Bear", 2023, "Dara Whitlock", ["forest", "lemon", "wide"], ["Comedy", "Survival"], "3–6", "30 min", { pub: 79, story: "One of you is the bear. It is not a secret." }),

  video("A Complete Tour of a House I Dreamed About", 2023, "Slow Atlas", ["stairs", "plum", "serif"], ["Documentary", "Psychological"], 44),
];

export const MADE = [...LIST, ...OUTSIDE];

/** Works that the person linked to each other, by "type/title". */
export const LINKS: [string, string][] = [
  ["book/The Saltglass Coast", "movie/The Saltglass Coast"],
  ["book/The Saltglass Coast", "audiobook/The Saltglass Coast"],
  ["book/The Saltglass Coast", "game/Saltglass: Tidebound"],
  ["manga/Lantern Street Exorcists", "anime/Lantern Street Exorcists"],
  ["manga/Blade of the Ninth Autumn", "anime/Blade of the Ninth Autumn"],
  ["game/Hollow Crown Valley", "music/Hollow Crown Valley (Original Soundtrack)"],
  ["book/The Last Honest Automaton", "audiobook/The Last Honest Automaton"],
];

export const TAGS: [string, string][] = [["favorite", "#d9a520"], ["with friends", "#1f8a8a"], ["cried", "#2f6fd0"], ["rewatch", "#9145b8"], ["book club", "#3f8f4f"]];

export const COLLECTIONS: { name: string; description: string; works: string[] }[] = [
  { name: "Stories that smell of the sea", description: "Lighthouses, letters, whales and one very small ocean.", works: ["book/The Saltglass Coast", "movie/The Saltglass Coast", "game/Saltglass: Tidebound", "anime/The Whale Who Kept the Rain", "series/Harbor Nine", "music/Low Tide Radio", "board_game/Lighthouse Keepers' Guild", "book/What the Lighthouse Swallowed", "game/Deep Sea Librarian"] },
  { name: "For somebody who says they hate comics", description: "Start at the top.", works: ["comic/Gutterglass", "manga/The Girl Who Drew Tomorrow", "comic/The Unpaid Interns of Doom", "manga/Umbrella Repair Shop"] },
  { name: "Rainy Sunday, no plans", description: "Nothing here asks anything of you.", works: ["anime/Starlight Postal Service", "music/Varanda Azul", "series/Small Gods of Apartment 6B", "manga/Umbrella Repair Shop", "video/I Walked the Length of an Imaginary River", "music/Blue Elevator"] },
  { name: "Halloween night", description: "In this order, and with the lights on for the third.", works: ["series/Room for One More Ghost", "movie/House of Nine Keys", "game/Night Shift at the Moon Arcade", "audiobook/Voices Under the Ice"] },
];

/** `type`: among whose works it stands; none is among everything. */
export const FOLDERS: { type: MediaType | null; name: string; icon: string | null; color: string | null; works: string[] }[] = [
  { type: "movie", name: "Teodor Valk nights", icon: "star", color: "#c2413b", works: ["movie/Last Train to Vermilion", "movie/The Beekeeper's Alibi", "movie/Static Between Stations"] },
  { type: "game", name: "Done in a weekend", icon: "clock", color: "#1f8a8a", works: ["game/The Cats of Cathedral Hill", "game/Night Shift at the Moon Arcade", "game/Gravity Golf Deluxe", "game/Dungeon Accountant"] },
  { type: "book", name: "Book club", icon: "heart", color: "#3f8f4f", works: ["book/The Saltglass Coast", "book/What the Lighthouse Swallowed", "book/The Last Honest Automaton", "book/The Arithmetic of Foxes"] },
  { type: "anime", name: "Studio Kazebune", icon: "sparkle", color: "#5a52c8", works: ["anime/Lantern Street Exorcists", "anime/Starlight Postal Service", "anime/The Whale Who Kept the Rain", "anime/Hundred Demon Karaoke"] },
  { type: null, name: "The Saltglass world", icon: "bookmark", color: "#2f6fd0", works: ["book/The Saltglass Coast", "movie/The Saltglass Coast", "audiobook/The Saltglass Coast", "game/Saltglass: Tidebound"] },
];

export const CITY = "Porto Aurora, SP";
export const CINEMAS: { id: string; name: string; chain: string | null; district: string }[] = [
  { id: "c1", name: "Lumen Riverside", chain: "Lumen", district: "Riverside" },
  { id: "c2", name: "Lumen Old Town", chain: "Lumen", district: "Old Town" },
  { id: "c3", name: "Estrela Mall", chain: "Estrela", district: "North Side" },
  { id: "c4", name: "Cine Farol", chain: null, district: "Harbor" },
];

/** The words that name an episode, a track or a chapter. */
export const FIRST = "The Long,A Borrowed,The Last,Two,A Paper,The Wrong,An Honest,Seven,The Quiet,A Second,No More,The Crooked,Almost a,The Patient,A Small,The Upside-Down".split(",");
export const SECOND = "Tide,Promise,Lantern,Witnesses,Kingdom,Umbrella,Answer,Staircases,Harbor,Winter,Miracles,Key,Goodbye,Machine,Storm,Orchard,Alibi,Moon,Letter,Hour".split(",");
