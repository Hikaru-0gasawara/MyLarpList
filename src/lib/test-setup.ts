// What jsdom has not and Svelte asks a list that moves for. Nothing moves in the tests: see `motion` in test-settings.ts.
Element.prototype.getAnimations ??= () => [];
