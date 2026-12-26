// The demo stands still on the day its public ratings were looked up, so what is new in it stays new. Only the hour is the real one.
import { on } from "./public.json";

const Real = Date;
const [year, month, day] = on.split("-").map(Number);
const then = () => {
  const d = new Real();
  return new Real(year, month - 1, day, d.getHours(), d.getMinutes(), d.getSeconds(), d.getMilliseconds()).getTime();
};
globalThis.Date = class extends Real {
  constructor(...given: [] | [number]) {
    super(...(given.length ? given : ([then()] as [number])));
  }
  static override now = then;
} as DateConstructor;
