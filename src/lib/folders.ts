import { contrast } from "./color";
import { colorOf } from "./library";
import { PATHS, type IconName } from "./parts/Icon.svelte";
import type { Folder, MediaType, WorkCard } from "./types";

// The Folders of the library. Each stands among the works of one type, or among everything.

export const placeOf = (x: Folder): MediaType | "all" => x.media_type ?? "all";

/** The drawings a Folder may wear, besides any letter or emoji. */
export const ICONS: IconName[] = ["folder", "movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "audiobook", "board_game", "video", "star", "heart", "trophy", "sparkle", "flame", "bolt", "moon", "bookmark", "clock", "check", "calendar", "live", "discover", "person", "photo", "key", "home"];
export const COLORS: [string, string][] = [["#c2413b", "Red"], ["#d9772b", "Orange"], ["#c79a1e", "Gold"], ["#3f8f4f", "Green"], ["#1f8a8a", "Teal"], ["#2f6fd0", "Blue"], ["#5a52c8", "Indigo"], ["#9145b8", "Purple"], ["#c24583", "Pink"], ["#5d6470", "Gray"]];

export const isDrawing = (icon: string): icon is IconName => Object.hasOwn(PATHS, icon);
/** The first letter or emoji of a text, whole: some are made of many characters. */
export const firstSign = (text: string) => [...new Intl.Segmenter().segment(text.trim())][0]?.segment ?? null;

/** The style of a Folder in its color, with a text over it that can be read. Without one, it wears the accent of the theme. */
export function paint(color: string | null) {
  const c = colorOf(color);
  return c ? `--c:${c};--on-c:${contrast(c, "#ffffff") >= 3 ? "#fff" : "#15171b"}` : "";
}

/** The works whose covers stick out of a Folder: the first ones that have a picture, then the others. */
export const peeking = (works: WorkCard[]) => [...works.filter((w) => w.cover), ...works.filter((w) => !w.cover)].slice(0, 3);
