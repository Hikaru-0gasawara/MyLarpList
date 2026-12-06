import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api";
import { app } from "../state.svelte";
import { t } from "../strings";
import { DEFAULTS } from "../test-settings";
import { toStored } from "../themes";
import type { Settings } from "../types";
import ThemeEditor from "./ThemeEditor.svelte";

vi.mock("../api");

const FILE = JSON.stringify({ name: "Night", base: "dark", colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff" } });
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const sent = () => vi.mocked(api.saveSettings).mock.calls.map(([s]) => s);
const use = (over: Partial<Settings>) => (app.settings = { ...structuredClone(DEFAULTS), ...over });

beforeEach(() => {
  vi.resetAllMocks();
  app.preview = null;
  app.previousTheme = null;
  app.toast = null;
  use({});
  vi.mocked(api.saveSettings).mockImplementation(async (s) => structuredClone(s));
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
});

test("a preview saves nothing until Apply, and Undo drops it", async () => {
  vi.mocked(api.readThemeFile).mockResolvedValue(["night.json", FILE]);
  render(ThemeEditor);
  await press(t.theme.import);
  await vi.waitFor(() => expect(app.preview?.name).toBe("Night"));
  expect(api.saveSettings).not.toHaveBeenCalled();
  await press(t.theme.undo);
  expect(app.preview).toBeNull();
  expect(api.saveSettings).not.toHaveBeenCalled();
  await press(t.theme.import);
  await vi.waitFor(() => expect(app.preview).not.toBeNull());
  await press(t.theme.apply);
  await vi.waitFor(() => expect(app.settings.theme).toBe("my:Night"));
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: "Night" })));
  expect(sent()).toHaveLength(1);
  expect(app.settings.my_themes.map((m) => m.name)).toEqual(["Night"]);
  expect(app.preview).toBeNull();
});

test("a file that is not a theme says so and shows nothing", async () => {
  vi.mocked(api.readThemeFile).mockResolvedValue(["x.css", "body { background: red }"]);
  render(ThemeEditor);
  await press(t.theme.import);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: t.theme.notThemeFile }));
  expect(app.preview).toBeNull();
});

test("Undo after choosing Dracula goes back, once", async () => {
  render(ThemeEditor);
  await press(t.settings.themes.dracula);
  await vi.waitFor(() => expect(app.settings.theme).toBe("dracula"));
  await press(t.theme.undo);
  await vi.waitFor(() => expect(app.settings.theme).toBe("system"));
  expect(screen.queryByRole("button", { name: t.theme.undo })).toBeNull();
});

test("changing a color of a preset makes a copy in My themes and chooses it", async () => {
  render(ThemeEditor);
  await press(t.settings.themes.dracula);
  await vi.waitFor(() => expect(app.settings.theme).toBe("dracula"));
  await fireEvent.change(screen.getByLabelText(t.theme.hex(t.theme.names.accent)), { target: { value: "FF0000" } });
  await vi.waitFor(() => expect(app.settings.theme).toBe("my:Dracula 2"));
  expect(app.settings.my_themes[0].colors).toMatchObject({ accent: "#ff0000", background: "#21222c" });
});

test("a color that is not a color is refused and the field goes back", async () => {
  render(ThemeEditor);
  const input = screen.getByLabelText(t.theme.hex(t.theme.names.text)) as HTMLInputElement;
  await fireEvent.change(input, { target: { value: "blue" } });
  expect(app.toast?.text).toBe(t.theme.badColor);
  expect(input.value).toBe("#eff1f5");
  expect(api.saveSettings).not.toHaveBeenCalled();
});

test.each([["dark", "dark"], ["light", "light"]] as const)("deleting the theme in use saves the %s preset", async (base, preset) => {
  const mine = toStored({ name: "Night", base, colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff" } });
  use({ theme: "my:Night", my_themes: [mine] });
  render(ThemeEditor);
  await press(t.theme.delete);
  await press(t.theme.deleteYes);
  await vi.waitFor(() => expect(app.settings.theme).toBe(preset));
  expect(app.settings.my_themes).toEqual([]);
  expect(sent()).toHaveLength(1);
});

test("a color of the person's own theme changes that theme, and makes no copy", async () => {
  const mine = toStored({ name: "Night", base: "dark", colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff" } });
  use({ theme: "my:Night", my_themes: [mine] });
  render(ThemeEditor);
  await fireEvent.change(screen.getByLabelText(t.theme.hex(t.theme.names.accent)), { target: { value: "#ff0000" } });
  await vi.waitFor(() => expect(app.settings.my_themes[0].colors.accent).toBe("#ff0000"));
  expect(app.settings.my_themes).toHaveLength(1);
  expect(app.settings.theme).toBe("my:Night");
});

test("a refused save puts the stored color back in the field", async () => {
  vi.mocked(api.saveSettings).mockRejectedValueOnce("No.");
  render(ThemeEditor);
  const input = screen.getByLabelText(t.theme.hex(t.theme.names.accent)) as HTMLInputElement;
  await fireEvent.change(input, { target: { value: "#ff0000" } });
  await vi.waitFor(() => expect(app.toast?.text).toBe("No."));
  await vi.waitFor(() => expect(input.value).toBe("#9aa0ff"));
});

test("Undo of a preview and Undo of a theme leave the focus on the pressed theme", async () => {
  const mine = toStored({ name: "Night", base: "dark", colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff" } });
  use({ theme: "my:Night", my_themes: [mine] });
  vi.mocked(api.readThemeFile).mockResolvedValue(["x.json", FILE]);
  render(ThemeEditor);
  await press(t.theme.import);
  await vi.waitFor(() => expect(app.preview).not.toBeNull());
  await press(t.theme.undo);
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: "Night" })));
  await press(t.settings.themes.nord);
  await vi.waitFor(() => expect(app.settings.theme).toBe("nord"));
  await press(t.theme.undo);
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: "Night" })));
});
