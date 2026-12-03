import { readFileSync } from "node:fs";
import path from "node:path";

const API = path.resolve(import.meta.dirname, "../../docs/api");

/**
 * `docs/api/<name>.md` and its parts (the folder `docs/api/<name>/`), in the order the page links them: the contract as
 * one text, as it was before the page was cut in parts of 2,400 words. A test that reads a contract page reads this.
 */
export function readContract(name: string): string {
  const page = readFileSync(path.join(API, `${name}.md`), "utf8");
  const link = `](${name}/`;
  const parts: string[] = [];
  for (let at = page.indexOf(link); at >= 0; at = page.indexOf(link, at + link.length)) {
    const rest = page.slice(at + link.length);
    const file = rest.slice(0, rest.search(/[#)]/));
    if (!parts.includes(file)) parts.push(file);
  }
  return [page, ...parts.map((p) => readFileSync(path.join(API, name, p), "utf8"))].join("\n");
}

/** A block too long for a page, kept as a file of `docs/api/examples/ui-catalog/` that the page links. */
export function readCatalogBlock<T>(name: string): T {
  return JSON.parse(
    readFileSync(path.join(API, "examples", "ui-catalog", `${name}.json`), "utf8"),
  ) as T;
}
