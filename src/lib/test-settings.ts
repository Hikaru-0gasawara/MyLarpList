import type { Settings } from "./types";

// Test data only: the program always gets its settings from Rust.
export const DEFAULTS: Settings = {
  score_format: "ten",
  theme: "system",
  joke_tier: true,
  backup_folder: null,
  tiers: [
    { key: "cinema", name: "Absolute Cinema", min: 100, color: "#a9efff" },
    { key: "peak", name: "Peak Fiction", min: 97, color: "#2273b5" },
    { key: "awesome", name: "Awesome", min: 90, color: "#1d7a45" },
    { key: "great", name: "Great", min: 80, color: "#55b56f" },
    { key: "good", name: "Good", min: 70, color: "#e3bf3f" },
    { key: "average", name: "Average", min: 60, color: "#e08a3c" },
    { key: "six_seven", name: "Six Seven", min: 67, color: "#ff6bb0" },
    { key: "bad", name: "Bad", min: 40, color: "#c23b2b" },
    { key: "garbage", name: "Garbage", min: 1, color: "#7a3d9e" },
    { key: "juice", name: "Pure Dumpster Juice", min: 0, color: "#48450f" },
  ],
};
