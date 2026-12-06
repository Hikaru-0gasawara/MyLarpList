import { changeSettings, fail } from "../../lib/state.svelte";
import type { Settings } from "../../lib/types";

/** Saves a change to the settings at once; a refusal is said on screen. Ends when Rust answered. */
export const set = (change: Partial<Settings>) => changeSettings((s) => ({ ...s, ...change })).catch(fail);
