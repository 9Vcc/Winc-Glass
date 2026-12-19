// Release notes live in release/notes/<locale>.md, with one `## <version> · <date>` section per
// version. Both GitHub and the CNB updater repository serve these files as-is.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { root } from "./version.mjs";

const NOTES_DIR = join(root, "release", "notes");
const FILES = { en: "en.md", "zh-cn": "zh-cn.md" };

export function releaseNotesPath(locale = "en") {
  const file = FILES[locale];
  if (!file) throw new Error(`unknown release notes locale: ${locale}`);
  return join(NOTES_DIR, file);
}

export function releaseNotesSource(locale = "en") {
  return readFileSync(releaseNotesPath(locale), "utf8");
}

/** The section for `version` (heading included), or an error when the version is missing. */
export function releaseNotesSection(version, locale = "en") {
  const lines = releaseNotesSource(locale).replace(/\r\n/g, "\n").split("\n");
  const heading = `## ${version}`;
  let start = -1;
  for (let i = 0; i < lines.length; i++) {
    if (!lines[i].startsWith("## ")) continue;
    if (start !== -1) return `${lines.slice(start, i).join("\n").trim()}\n`;
    if (lines[i] === heading || /^[\s]/.test(lines[i].slice(heading.length))) start = i;
  }
  if (start === -1) throw new Error(`${locale}: release notes have no ${heading} section`);
  return `${lines.slice(start).join("\n").trim()}\n`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const args = process.argv.slice(2);
    const value = (flag) => args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined;
    const version = value("--version");
    const locale = value("--locale") ?? "en";
    if (!version) throw new Error("missing --version");
    process.stdout.write(releaseNotesSection(version, locale));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
