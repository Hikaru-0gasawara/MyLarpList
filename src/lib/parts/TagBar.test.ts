import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api";
import { app } from "../state.svelte";
import { t } from "../strings";
import TagBar from "./TagBar.svelte";

vi.mock("../api");

beforeEach(() => {
  vi.resetAllMocks();
  app.tags = [{ name: "DVD", color: "#12ab9f" }, { name: "Gift", color: null }];
  app.filters = { type: "all", status: "all", topics: [], tags: ["DVD"], tier: null, sort: "recent", view: "covers" };
  vi.mocked(api.listTags).mockImplementation(async () => app.tags);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.setTagColor).mockResolvedValue(undefined);
  vi.mocked(api.renameTag).mockResolvedValue(undefined);
  vi.mocked(api.deleteTag).mockResolvedValue(undefined);
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
});

const colorField = () => screen.getByLabelText(t.tags.color) as HTMLInputElement;

test("a color that is not #rrggbb is refused before Rust is asked", async () => {
  render(TagBar, { name: "DVD" });
  expect(colorField().value).toBe("#12ab9f");
  await fireEvent.input(colorField(), { target: { value: "blue" } });
  await fireEvent.change(colorField());
  expect(screen.getByRole("alert").textContent).toBe(t.tags.badColor);
  expect(api.setTagColor).not.toHaveBeenCalled();
});

test("a color is saved in lowercase, and empty takes it away", async () => {
  render(TagBar, { name: "DVD" });
  await fireEvent.input(colorField(), { target: { value: " #AA00BB " } });
  await fireEvent.change(colorField());
  await vi.waitFor(() => expect(api.setTagColor).toHaveBeenLastCalledWith("DVD", "#aa00bb"));
  await fireEvent.input(colorField(), { target: { value: "" } });
  await fireEvent.change(colorField());
  await vi.waitFor(() => expect(api.setTagColor).toHaveBeenLastCalledWith("DVD", null));
});

test("picking a colour in the swatch saves it as lowercase hex", async () => {
  render(TagBar, { name: "Gift" });
  expect(colorField().value).toBe("");
  const swatch = screen.getByLabelText(t.tags.picker) as HTMLInputElement;
  await fireEvent.input(swatch, { target: { value: "#AA00BB" } });
  await fireEvent.change(swatch);
  await vi.waitFor(() => expect(api.setTagColor).toHaveBeenLastCalledWith("Gift", "#aa00bb"));
  expect(colorField().value).toBe("#aa00bb");
});

test("renaming keeps the tag in the filter under its new name", async () => {
  render(TagBar, { name: "DVD" });
  await fireEvent.input(screen.getByLabelText(t.tags.name), { target: { value: " Disc " } });
  await fireEvent.click(screen.getByRole("button", { name: t.tags.rename }));
  await vi.waitFor(() => expect(app.filters.tags).toEqual(["Disc"]));
  expect(api.renameTag).toHaveBeenCalledWith("DVD", "Disc");
});

test("a refused rename leaves the filter as it was and tells why", async () => {
  vi.mocked(api.renameTag).mockRejectedValue("Another tag already has that name.");
  render(TagBar, { name: "DVD" });
  await fireEvent.input(screen.getByLabelText(t.tags.name), { target: { value: "Gift" } });
  await fireEvent.click(screen.getByRole("button", { name: t.tags.rename }));
  await vi.waitFor(() => expect(app.toast?.text).toBe("Another tag already has that name."));
  expect(app.filters.tags).toEqual(["DVD"]);
});

test("deleting asks first, then takes the tag out of the filter", async () => {
  render(TagBar, { name: "DVD" });
  await fireEvent.click(screen.getByRole("button", { name: t.tags.delete }));
  expect(api.deleteTag).not.toHaveBeenCalled();
  await fireEvent.click(screen.getByRole("button", { name: t.tags.deleteYes }));
  await vi.waitFor(() => expect(app.filters.tags).toEqual([]));
  expect(api.deleteTag).toHaveBeenCalledWith("DVD");
});
