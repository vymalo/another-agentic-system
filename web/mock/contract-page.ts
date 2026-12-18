import { existsSync, readFileSync } from "node:fs";
import path from "node:path";

const API = path.resolve(import.meta.dirname, "../../docs/api");

const NAMED = new Set([
  "vectors",
  "whole-answers",
  "invalid-questions",
  "copies",
  "restarts",
  "checklists",
]);

/** An index page, then the pages it links in its folder, in the order of the links. A `parts-N.md` page is an index too. */
function expandIndex(index: string, sub: string, seen: Set<string>): string[] {
  seen.add(index);
  const out = [index];
  for (const m of readFileSync(index, "utf8").matchAll(/\]\(((?!https?:)[^)#\s]+\.md)\)/g)) {
    const next = path.resolve(path.dirname(index), m[1] ?? "");
    if (path.dirname(next) !== sub || seen.has(next)) continue;
    if (/^parts-\d+\.md$/.test(path.basename(next))) out.push(...expandIndex(next, sub, seen));
    else {
      seen.add(next);
      out.push(next);
    }
  }
  return out;
}

/**
 * `docs/api/<name>.md` and every page of the folder `docs/api/<name>/`, in the order the pages link them: the contract as
 * one text. A JSON block too long for a page is a file of `docs/api/examples/`; it is put back where the page links it,
 * as the fence it was. A test that reads a contract page reads this.
 */
export function readContract(name: string): string {
  const dir = path.join(API, name);
  const seen = new Set<string>();
  const parent = path.join(API, `${name}.md`);
  const keys: string[] = [];
  for (const m of readFileSync(parent, "utf8").matchAll(
    new RegExp(`\\]\\(${name}/([^/#)]+)`, "g"),
  )) {
    const key = (m[1] ?? "").replace(/\.md$/, "");
    if (!keys.includes(key)) keys.push(key);
  }
  const files = [parent];
  for (const key of keys) {
    const index = path.join(dir, `${key}.md`);
    if (existsSync(index)) files.push(...expandIndex(index, path.join(dir, key), seen));
  }
  return files
    .map((f) => readFileSync(f, "utf8"))
    .join("\n")
    .replace(/The JSON is in \[`([^`]+)\.json`\]\(([^)]+)\)\./g, (_m, id: string, rel: string) => {
      const body = readFileSync(
        path.join(API, "examples", rel.split("/examples/")[1] ?? ""),
        "utf8",
      );
      return `\`\`\`json${NAMED.has(id) ? ` ${id}` : ""}\n${body}\`\`\``;
    });
}

/** A block too long for a page, kept as a file of `docs/api/examples/ui-catalog/` that the page links. */
export function readCatalogBlock<T>(name: string): T {
  return JSON.parse(
    readFileSync(path.join(API, "examples", "ui-catalog", `${name}.json`), "utf8"),
  ) as T;
}
