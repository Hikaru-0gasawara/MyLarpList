/** The first day that can be chosen. While someone types a year, the field passes through 0002, 0020 and 0202. */
export const FIRST_DAY = "1900-01-01";

/** The local day, written the way Rust writes it. */
export const today = () => new Date(Date.now() - new Date().getTimezoneOffset() * 60_000).toISOString().slice(0, 10);

export const isPastDay = (day: string) => day.length === 10 && day >= FIRST_DAY && day <= today();
