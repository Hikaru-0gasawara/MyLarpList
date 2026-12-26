<script module lang="ts">
  export const PATHS = {
    all: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    movie: "M4 5h16v14H4zM8 5v14M16 5v14M4 12h16M4 8.5h4M4 15.5h4M16 8.5h4M16 15.5h4",
    series: "M3 7h18v12H3zM8 3l4 4 4-4",
    anime: "M12 3a9 9 0 100 18 9 9 0 000-18zM10 8.5l6 3.5-6 3.5z",
    manga: "M3 5l7 2v13l-7-2zM21 5l-7 2v13l7-2zM10 7l4 0M10 20l4 0",
    book: "M6 3h13v18H6a2 2 0 01-2-2V5a2 2 0 012-2zM4 18a2 2 0 012-2h13",
    comic: "M4 4h16v12h-7l-5 4v-4H4zM8 9h8M8 12h5",
    music: "M9 18V5l11-2v13M9 18a3 3 0 11-6 0 3 3 0 016 0zM20 16a3 3 0 11-6 0 3 3 0 016 0z",
    game: "M7 8h10a4 4 0 014 4v2a3 3 0 01-5.2 2L14 15h-4l-1.8 1A3 3 0 013 14v-2a4 4 0 014-4zM8 10v4M6 12h4M16 11.5h.01M18 13.5h.01",
    podcast: "M12 3a3 3 0 013 3v5a3 3 0 01-6 0V6a3 3 0 013-3zM6 11a6 6 0 0012 0M12 17v4M9 21h6",
    audiobook: "M4 15v-3a8 8 0 0116 0v3M4 14h3v6H4zM17 14h3v6h-3z",
    board_game: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
    video: "M3 6h12a2 2 0 012 2v8a2 2 0 01-2 2H3zM17 10l4-2.5v9L17 14",
    progress: "M4 9h16v6H4zM13 9v6",
    statistics: "M4 20V10M10 20V4M16 20v-7M22 20H2",
    journal: "M5 3h14v18H5zM9 8h6M9 12h6M9 16h3",
    collections: "M7 4h13v13H7zM4 7v13h13",
    home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
    discover: "M12 3a9 9 0 100 18 9 9 0 000-18zM15.5 8.5l-2 5-5 2 2-5z",
    // The mask of the app icon (src-tauri/icons/icon.svg), the only one that is filled.
    logo: "M3.3 2.9c5.5 1.9 11.9 1.9 17.4 0 .7-.2 1.3.2 1.3.95V11c0 5.9-4.1 10.2-10 11.7C6.1 21.2 2 16.9 2 11V3.85c0-.75.6-1.15 1.3-.95zM5.9 7.3v6.2l5.2-3.1zM13.4 11.5h5.1a2.55 2.55 0 0 0-5.1 0zM7.9 15.9c2.6 1.5 5.6 1.5 8.2 0-.7 2.5-2.2 3.7-4.1 3.7s-3.4-1.2-4.1-3.7z",
    settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
    search: "M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l5 5",
    plus: "M12 5v14M5 12h14",
    edit: "M4 20h4L19 9l-4-4L4 16zM13 7l4 4",
    earlier: "M14 6l-6 6 6 6",
    right: "M10 6l6 6-6 6",
    out: "M8 16L17 7M9 7h8v8",
    up: "M6 14l6-6 6 6",
    down: "M6 10l6 6 6-6",
    back: "M20 12H5M11 6l-6 6 6 6",
    calendar: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
    close: "M6 6l12 12M18 6L6 18",
    warning: "M12 4l9 16H3zM12 10v4M12 17v.2",
    check: "M5 12.5l4.5 4.5L19 7",
    bookmark: "M7 4h10v16l-5-4-5 4z",
    hide: "M3 3l18 18M10.6 6.2A9.7 9.7 0 0112 6c5 0 8.5 4 9.5 6a13 13 0 01-3 3.7M6.6 7.6C4.8 8.8 3.4 10.5 2.5 12c1 2 4.5 6 9.5 6 1.7 0 3.2-.4 4.5-1.1M9.9 9.9a3 3 0 004.2 4.2",
    star: "M12 4l2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9 5.5-.8z",
    flame: "M12 3c1 4 6 6 6 11a6 6 0 01-12 0c0-2.5 1.5-4 3-5.5 0 2 .8 3 2 3.5 0-3-.5-6 1-9z",
    key: "M8 11.5a3.5 3.5 0 100 7 3.5 3.5 0 000-7zM10.5 12.5L20 3M17 6l2.5 2.5M14.5 8.5l2 2",
    power: "M12 3v8M7 6.5a7.5 7.5 0 1010 0",
    ban: "M12 3a9 9 0 100 18 9 9 0 000-18zM5.6 5.6l12.8 12.8",
    clock: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 7v5l3 2",
    dash: "M7 12h10",
    info: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 11v5M12 7.6v.2",
    play: "M7 4.5v15l12-7.5z",
    trash: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13M10.5 11v5M13.5 11v5",
    sync: "M20 11a8 8 0 00-14.3-4L4 9M4 4v5h5M4 13a8 8 0 0014.3 4L20 15M20 20v-5h-5",
    funnel: "M4 5h16l-6.2 7.4V19l-3.6-2v-4.6z",
    folder: "M3 6h6.5l2 2.5H21V19H3z",
    folder_new: "M3 6h6.5l2 2.5H21V19H3zM12 11v5M9.5 13.5h5",
    heart: "M12 20C5 15 3 12 3 8.8A4.5 4.5 0 0112 7a4.5 4.5 0 019 1.8C21 12 19 15 12 20z",
    moon: "M20 14.5A8.5 8.5 0 119.5 4 7 7 0 0020 14.5z",
    bolt: "M13 3L5 13.5h6L10 21l9-11h-6.5z",
    // Two of the ways to see the library; the third is `all`.
    wall: "M4 4h16v16H4zM9.3 4v16M14.7 4v16M4 12h16",
    table: "M4 6h16M4 12h16M4 18h16",
    sidebar: "M4 5h16v14H4zM9.5 5v14",
    notes: "M4 4h16v11l-5 5H4zM20 15h-5v5M8 9h8M8 12.5h4",
    next: "M5 5l9 7-9 7zM19 5v14",
    trophy: "M8 4h8v5a4 4 0 01-8 0zM8 6H4v1a4 4 0 004 4M16 6h4v1a4 4 0 01-4 4M12 13v4M8 20h8",
    sparkle: "M12 3l2.3 6.7L21 12l-6.7 2.3L12 21l-2.3-6.7L3 12l6.7-2.3z",
    pulse: "M3 12h4l3-8 4 16 3-8h4",
    person: "M12 4a4 4 0 100 8 4 4 0 000-8zM4.5 20a7.5 7.5 0 0115 0",
    undo: "M9 6L4 11l5 5M4 11h10a5 5 0 010 10h-3",
    redo: "M15 6l5 5-5 5M20 11H10a5 5 0 000 10h3",
    // The tools of the board of a Note.
    pointer: "M6 3l12 10-5.5.7L16 20l-2.8 1.3-3.2-6.5L6 18.5z",
    text: "M5 7V5h14v2M12 5v14M9 19h6",
    sticky: "M4 4h16v11l-5 5H4zM20 15h-5v5M8 9h8M8 12.5h4",
    pen: "M3 21c2-1 2.5-3.5 4-5L18 5l2.5 2.5L9.5 18.5C8 20 5.5 20.5 3 21zM15.5 7.5L18 10",
    marker: "M8 13l7-9 5 4-7 9zM8 13l-1.5 3.5L9 18.5l4-1.5M4 21h9",
    line: "M5 19L19 5",
    arrow: "M5 19L19 5M10 5h9v9",
    rect: "M4 6h16v12H4z",
    oval: "M12 6c5 0 9 2.7 9 6s-4 6-9 6-9-2.7-9-6 4-6 9-6z",
    eraser: "M4 15L14 5l6 6-9 9H8zM9 10l6 6M11 20h9",
    photo: "M4 5h16v14H4zM8.5 8.5a1.5 1.5 0 100 3 1.5 1.5 0 000-3zM4 17l5-4 3 2.5L16 11l4 4",
    // Of the Canvas.
    canvas: "M3 5h8v6H3zM13 14h8v6h-8zM7 11v3a3 3 0 003 3h3",
    group: "M4 4h7M4 8h16v12H4z",
    sticker: "M20 12a8 8 0 10-8 8zM12 20v-4a4 4 0 014-4h4",
    fit: "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5",
    // Where a search went: a screen for a Catalog on this computer, a globe for a live Source.
    here: "M4 5h16v11H4zM9 20h6M12 16v4",
    live: "M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c2.5 2.5 3.8 5.5 3.8 9s-1.3 6.5-3.8 9c-2.5-2.5-3.8-5.5-3.8-9s1.3-6.5 3.8-9z",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="ic" class:filled={name === "logo"} viewBox="0 0 24 24" aria-hidden="true"><path d={PATHS[name]} /></svg>

<style>
  .filled{fill:currentColor;fill-rule:evenodd;stroke:none}
</style>
