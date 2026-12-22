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
    // The ticket of the app icon, drawn as a stroke.
    logo: "M4 7.5a1.5 1.5 0 011.5-1.5h13A1.5 1.5 0 0120 7.5v3a1.5 1.5 0 000 3v3a1.5 1.5 0 01-1.5 1.5h-13A1.5 1.5 0 014 16.5v-3a1.5 1.5 0 000-3zM15 8v8",
    settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
    search: "M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l5 5",
    plus: "M12 5v14M5 12h14",
    edit: "M4 20h4L19 9l-4-4L4 16zM13 7l4 4",
    earlier: "M14 6l-6 6 6 6",
    right: "M10 6l6 6-6 6",
    up: "M6 14l6-6 6 6",
    down: "M6 10l6 6 6-6",
    back: "M20 12H5M11 6l-6 6 6 6",
    calendar: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
    close: "M6 6l12 12M18 6L6 18",
    warning: "M12 4l9 16H3zM12 10v4M12 17v.2",
    check: "M5 12.5l4.5 4.5L19 7",
    bookmark: "M7 4h10v16l-5-4-5 4z",
    star: "M12 4l2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9 5.5-.8z",
    flame: "M12 3c1 4 6 6 6 11a6 6 0 01-12 0c0-2.5 1.5-4 3-5.5 0 2 .8 3 2 3.5 0-3-.5-6 1-9z",
    key: "M8 11.5a3.5 3.5 0 100 7 3.5 3.5 0 000-7zM10.5 12.5L20 3M17 6l2.5 2.5M14.5 8.5l2 2",
    power: "M12 3v8M7 6.5a7.5 7.5 0 1010 0",
    ban: "M12 3a9 9 0 100 18 9 9 0 000-18zM5.6 5.6l12.8 12.8",
    clock: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 7v5l3 2",
    dash: "M7 12h10",
    info: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 11v5M12 7.6v.2",
    play: "M7 4.5v15l12-7.5z",
    // Where a search went: a screen for a Catalog on this computer, a globe for a live Source.
    here: "M4 5h16v11H4zM9 20h6M12 16v4",
    live: "M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c2.5 2.5 3.8 5.5 3.8 9s-1.3 6.5-3.8 9c-2.5-2.5-3.8-5.5-3.8-9s1.3-6.5 3.8-9z",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d={PATHS[name]} /></svg>
