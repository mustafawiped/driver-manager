// English plurals for the dictionary in this folder.
import { formatCount } from "../locale";

/** "1 device", "11,000 devices". */
export function count(n: number, one: string, many: string = `${one}s`): string {
  return `${formatCount(n)} ${Math.round(n) === 1 ? one : many}`;
}
