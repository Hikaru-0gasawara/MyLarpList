<script module lang="ts">
  const PATHS = {
    all: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    movie: "M4 5h16v14H4zM8 5v14M16 5v14M4 12h16M4 8.5h4M4 15.5h4M16 8.5h4M16 15.5h4",
    series: "M3 7h18v12H3zM8 3l4 4 4-4",
    anime: "M12 3a9 9 0 100 18 9 9 0 000-18zM10 8.5l6 3.5-6 3.5z",
    manga: "M3 5l7 2v13l-7-2zM21 5l-7 2v13l7-2zM10 7l4 0M10 20l4 0",
    book: "M6 3h13v18H6a2 2 0 01-2-2V5a2 2 0 012-2zM4 18a2 2 0 012-2h13",
    settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
    search: "M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l5 5",
    plus: "M12 5v14M5 12h14",
    edit: "M4 20h4L19 9l-4-4L4 16zM13 7l4 4",
    earlier: "M14 6l-6 6 6 6",
    back: "M20 12H5M11 6l-6 6 6 6",
    close: "M6 6l12 12M18 6L6 18",
    warning: "M12 4l9 16H3zM12 10v4M12 17v.2",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d={PATHS[name]} /></svg>
