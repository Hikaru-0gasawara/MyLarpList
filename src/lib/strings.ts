// Every sentence shown on screen lives here.
export const t = {
  appName: "MyLarpList",
  score: {
    label: "Score",
    typeLabel: "Type the score",
    none: "No score yet",
    remove: "Remove score",
    invalidTen: "Use 0 to 10, with one decimal at most. Example: 8.7",
    invalidHundred: "Use a whole number from 0 to 100.",
    star: "★",
    percentSign: "%",
    stars: (n: number) => (n === 1 ? "1 star" : `${n} stars`),
    range: (low: string, high: string) => `${low} to ${high}`,
  },
};
