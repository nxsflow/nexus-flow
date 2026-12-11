// The website changelog, from the curated release notes in `release-notes/` (NXS-359, NXS-435):
//
//   release-notes/index.json   {"releases": [{version, stage, tag, date}]}, one entry per published
//                              beta (`X.Y.Z-beta.N`, stage `beta`) and stable (`X.Y.Z`, `release`)
//   release-notes/X.Y.Z.md     the notes of a version, shared by its betas and its stable
//
// An alpha is never published there, and never in the changelog. The beta ring lists every beta
// and stable (a beta follows every release before it); the stable ring lists the stables. Each
// entry's items are its notes' *New in this version* lines (`added`) and *Fixed bugs* lines
// (`fixed`), in the content contract's changelog-entry shape ({version, date?, items:[{type, text}]}).
// The notes are English only, so every locale carries the same text.

import fs from "node:fs";
import path from "node:path";

/** The directory of the release notes, relative to the repository root. */
export const RELEASE_NOTES_DIR = ["release-notes"];

const STAGES = { beta: "beta", release: "stable" };
const SECTIONS = { "## New in this version": "added", "## Fixed bugs": "fixed" };
const PLACEHOLDERS = new Set(["None.", "None known."]);

/**
 * Read the index and each entry's notes file. Fails closed on a missing or malformed index, so a
 * broken source stops the publish instead of emptying the changelog.
 * @param {string} dir  the `release-notes/` directory
 * @returns {{version:string, ring:"beta"|"stable"|null, date:string, notes:string|null}[]}
 */
export function loadReleases(dir) {
  const indexPath = path.join(dir, "index.json");
  let index;
  try {
    index = JSON.parse(fs.readFileSync(indexPath, "utf8"));
  } catch (e) {
    throw new Error(`cannot read ${indexPath}: ${e.message}`);
  }
  if (!index || !Array.isArray(index.releases)) {
    throw new Error(`${indexPath} has no releases list`);
  }
  return index.releases.map((r) => {
    if (!r || typeof r.version !== "string" || typeof r.stage !== "string" || typeof r.date !== "string") {
      throw new Error(`${indexPath}: entry ${JSON.stringify(r)} needs a version, a stage and a date`);
    }
    const notesPath = path.join(dir, `${r.version.split("-")[0]}.md`);
    return {
      version: r.version,
      ring: STAGES[r.stage] ?? null,
      date: r.date,
      notes: fs.existsSync(notesPath) ? fs.readFileSync(notesPath, "utf8") : null,
    };
  });
}

/** Every entry of a ring, newest first. */
export function changelogEntries(releases, { channel = "stable" } = {}) {
  const rings = { beta: ["beta", "stable"], stable: ["stable"] }[channel] ?? [];
  return releases
    .filter((r) => rings.includes(r.ring))
    .sort((a, b) => compareVersions(b.version, a.version))
    .map((r) => ({ version: r.version, date: r.date, items: items(r.notes) }));
}

/** The newest `limit` entries of a ring. */
export function recentEntries(releases, { channel = "stable", limit = 5 } = {}) {
  return changelogEntries(releases, { channel }).slice(0, Math.max(0, limit));
}

/** The `- ` lines of the sections the changelog lists; a line's continuation joins it. */
function items(notes) {
  if (!notes) return [];
  const out = [];
  let type = null;
  let open = null; // the item a continuation line still belongs to
  for (const line of notes.split("\n")) {
    if (line.startsWith("## ")) {
      type = SECTIONS[line.trim()] ?? null;
      open = null;
    } else if (type && line.startsWith("- ")) {
      open = { type, text: line.slice(2).trim() };
      out.push(open);
    } else if (open && /^\s+\S/.test(line)) {
      open.text += ` ${line.trim()}`;
    } else {
      open = null;
    }
  }
  return out.filter((it) => !PLACEHOLDERS.has(it.text));
}

/** SemVer order of `X.Y.Z` and `X.Y.Z-beta.N`: a beta sorts before its stable. */
function compareVersions(a, b) {
  const parse = (v) => {
    const [core, pre] = v.split("-");
    const nums = core.split(".").map(Number);
    const beta = pre ? Number(pre.split(".").at(-1)) : Infinity;
    return [...nums, beta];
  };
  const pa = parse(a);
  const pb = parse(b);
  for (let i = 0; i < pa.length; i++) {
    if (pa[i] !== pb[i]) return pa[i] < pb[i] ? -1 : 1;
  }
  return 0;
}
