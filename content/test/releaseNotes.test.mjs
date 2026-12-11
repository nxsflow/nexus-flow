import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import url from "node:url";
import {
  changelogEntries,
  loadReleases,
  recentEntries,
  RELEASE_NOTES_DIR,
  V1_ARCHIVE,
} from "../lib/releaseNotes.mjs";

const here = path.dirname(url.fileURLToPath(import.meta.url));
const repoRoot = path.join(here, "..", "..");

/** A `release-notes/` directory with the given index entries, `X.Y.Z.md` files and v1 archive. */
function fixture(releases, notes = {}, archive = { channels: { beta: [], stable: [] } }) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "release-notes-"));
  fs.writeFileSync(path.join(dir, "index.json"), JSON.stringify({ releases }, null, 2));
  fs.writeFileSync(path.join(dir, V1_ARCHIVE), JSON.stringify(archive, null, 2));
  for (const [version, text] of Object.entries(notes)) {
    fs.writeFileSync(path.join(dir, `${version}.md`), text);
  }
  return dir;
}

const entry = (version, date) => ({
  version,
  stage: version.includes("-beta.") ? "beta" : "release",
  tag: `v${version}`,
  date,
});

const NOTES_0_700 = `## New in this version

- Tickets carry goals.
- Decisions live in the store,
  with an index.

## Tickets carry goals

A section the changelog does not list.

## Fixed bugs

- Sync no longer stalls.

## Known issues

- None known.
`;

const RELEASES = [
  entry("0.700.0-beta.1", "2027-01-11"),
  entry("0.700.0-beta.2", "2027-01-18"),
  entry("0.700.0", "2027-01-25"),
  entry("0.701.0-beta.1", "2027-02-01"),
];

test("the beta ring holds every beta and stable of release-notes/, newest first", () => {
  const releases = loadReleases(fixture(RELEASES, { "0.700.0": NOTES_0_700 }));
  assert.deepEqual(
    changelogEntries(releases, { channel: "beta" }).map((e) => e.version),
    ["0.701.0-beta.1", "0.700.0", "0.700.0-beta.2", "0.700.0-beta.1"],
  );
});

test("the stable ring holds the stables alone", () => {
  const releases = loadReleases(fixture(RELEASES, { "0.700.0": NOTES_0_700 }));
  assert.deepEqual(
    changelogEntries(releases, { channel: "stable" }).map((e) => [e.version, e.date]),
    [["0.700.0", "2027-01-25"]],
  );
});

test("an alpha is never in the changelog, on any ring", () => {
  const releases = loadReleases(
    fixture([...RELEASES, { version: "0.702.0-alpha.1", stage: "alpha", tag: "v0.702.0-alpha.1", date: "2027-02-02" }]),
  );
  for (const channel of ["beta", "stable", "alpha"]) {
    for (const e of changelogEntries(releases, { channel })) {
      assert.ok(!e.version.includes("alpha"), `${channel} carries ${e.version}`);
    }
  }
  assert.deepEqual(changelogEntries(releases, { channel: "alpha" }), []);
});

test("an entry's items are its notes' new features and fixed bugs, one per line", () => {
  const releases = loadReleases(fixture(RELEASES, { "0.700.0": NOTES_0_700 }));
  const [stable] = changelogEntries(releases, { channel: "stable" });
  assert.deepEqual(stable.items, [
    { type: "added", text: "Tickets carry goals." },
    { type: "added", text: "Decisions live in the store, with an index." },
    { type: "fixed", text: "Sync no longer stalls." },
  ]);
  // A beta of the version reads the same file.
  const beta = changelogEntries(releases, { channel: "beta" }).find((e) => e.version === "0.700.0-beta.2");
  assert.deepEqual(beta.items, stable.items);
});

test("a placeholder line is no item, and a release without its notes file keeps its entry", () => {
  const empty = "## New in this version\n\n- None.\n\n## Fixed bugs\n\n- None.\n\n## Known issues\n\n- None known.\n";
  const releases = loadReleases(fixture(RELEASES, { "0.700.0": empty }));
  const entries = changelogEntries(releases, { channel: "beta" });
  assert.deepEqual(entries.find((e) => e.version === "0.700.0").items, []);
  // 0.701.0 has no file (yet): the release is still listed, with no items.
  assert.deepEqual(entries[0], { version: "0.701.0-beta.1", date: "2027-02-01", items: [] });
});

test("recentEntries caps the ring at the limit", () => {
  const releases = loadReleases(fixture(RELEASES));
  assert.deepEqual(
    recentEntries(releases, { channel: "beta", limit: 2 }).map((e) => e.version),
    ["0.701.0-beta.1", "0.700.0"],
  );
  assert.deepEqual(recentEntries([], { channel: "stable" }), []);
});

test("a malformed index fails the assembly instead of publishing an empty changelog", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "release-notes-"));
  fs.writeFileSync(path.join(dir, V1_ARCHIVE), JSON.stringify({ channels: { beta: [], stable: [] } }));
  assert.throws(() => loadReleases(dir), /index\.json/);
  fs.writeFileSync(path.join(dir, "index.json"), "{}");
  assert.throws(() => loadReleases(dir), /releases/);
  fs.writeFileSync(path.join(dir, "index.json"), JSON.stringify({ releases: [{ version: "1.0.0" }] }));
  assert.throws(() => loadReleases(dir), /1\.0\.0/);
});

test("the changelog holds every release in the repository's release-notes/", () => {
  // NXS-435: the website changelog is assembled from release-notes/ (NXS-359, NXS-360). Every
  // beta and stable the index lists is in the beta ring, and every stable in the stable ring.
  const dir = path.join(repoRoot, ...RELEASE_NOTES_DIR);
  const { releases: index } = JSON.parse(fs.readFileSync(path.join(dir, "index.json"), "utf8"));
  const releases = loadReleases(dir);
  const ring = (channel) => changelogEntries(releases, { channel }).map((e) => e.version);
  for (const r of index) {
    assert.ok(ring("beta").includes(r.version), `${r.version} is missing from the beta changelog`);
    if (r.stage === "release") {
      assert.ok(ring("stable").includes(r.version), `${r.version} is missing from the stable changelog`);
    }
  }
});

test("assemble.mjs publishes the newest releases of release-notes/, per ring", () => {
  // The assembled content.json, not only the library: assemble.mjs must read release-notes/, and
  // never the repository-root release-notes.json that nothing writes since NXS-357.
  const releases = loadReleases(path.join(repoRoot, ...RELEASE_NOTES_DIR));
  for (const channel of ["stable", "beta"]) {
    const out = fs.mkdtempSync(path.join(os.tmpdir(), "assemble-"));
    execFileSync(process.execPath, [path.join(here, "..", "assemble.mjs"), "--out", out, "--channel", channel], {
      stdio: "pipe",
    });
    const content = JSON.parse(fs.readFileSync(path.join(out, "content.json"), "utf8"));
    for (const locale of Object.keys(content.content)) {
      let expected = recentEntries(releases, { channel, limit: 5, locale });
      if (expected.length === 0) expected = recentEntries(releases, { channel: "beta", limit: 5, locale });
      const section = content.content[locale].sections.find((s) => s.type === "changelog");
      assert.deepEqual(section.entries, expected, `${channel}/${locale}`);
    }
  }
});

test("no website or release publish step reads the repository-root release-notes.json", () => {
  // Nothing writes it since NXS-357; a step that still read or uploaded it would publish a
  // changelog frozen at 0.225.0 (NXS-435).
  const readers = [
    "content/assemble.mjs",
    "content/lib/content.mjs",
    "content/lib/releaseNotes.mjs",
    "content/data/story.mjs",
    ".github/scripts/publish-release.sh",
    ".github/workflows/publish-content.yml",
    ".github/workflows/content-ci.yml",
  ];
  for (const file of readers) {
    const text = fs.readFileSync(path.join(repoRoot, file), "utf8");
    assert.ok(!/(?<![\w/-])release-notes\.json/.test(text), `${file} still names release-notes.json`);
  }
});

const V1 = {
  channels: {
    beta: [
      { version: "0.225.0", date: "2026-12-07", items: [{ type: "fixed", en: "v1 fix", de: "v1-Fix" }] },
      { version: "0.224.0", date: "2026-12-01", items: [{ type: "added", en: "v1 beta" }] },
    ],
    stable: [
      { version: "0.225.0", date: "2026-12-07", items: [{ type: "fixed", en: "v1 fix", de: "v1-Fix" }] },
      { version: "0.205.0", date: "2026-11-01", items: [] },
    ],
  },
};

test("v1's frozen history follows v2's releases, ring by ring as v1 published it", () => {
  const releases = loadReleases(fixture(RELEASES, { "0.700.0": NOTES_0_700 }, V1));
  assert.deepEqual(
    changelogEntries(releases, { channel: "stable" }).map((e) => e.version),
    ["0.700.0", "0.225.0", "0.205.0"],
  );
  assert.deepEqual(
    changelogEntries(releases, { channel: "beta" }).map((e) => e.version),
    ["0.701.0-beta.1", "0.700.0", "0.700.0-beta.2", "0.700.0-beta.1", "0.225.0", "0.224.0"],
  );
});

test("v1's entries are localized, falling back to English", () => {
  const releases = loadReleases(fixture([], {}, V1));
  const de = changelogEntries(releases, { channel: "beta", locale: "de" });
  assert.deepEqual(de[0], { version: "0.225.0", date: "2026-12-07", items: [{ type: "fixed", text: "v1-Fix" }] });
  assert.deepEqual(de[1].items, [{ type: "added", text: "v1 beta" }]);
  assert.equal(changelogEntries(releases, { channel: "beta", locale: "en" })[0].items[0].text, "v1 fix");
});

test("a missing v1 archive fails the assembly instead of dropping the history", () => {
  const dir = fixture([]);
  fs.rmSync(path.join(dir, V1_ARCHIVE));
  assert.throws(() => loadReleases(dir), new RegExp(V1_ARCHIVE.replace(".", "\\.")));
});

test("the assembled stable changelog keeps v1's 0.225.0", () => {
  // The website must not lose v1's history when it switches to release-notes/ (NXS-435).
  const out = fs.mkdtempSync(path.join(os.tmpdir(), "assemble-"));
  execFileSync(process.execPath, [path.join(here, "..", "assemble.mjs"), "--out", out, "--channel", "stable"], {
    stdio: "pipe",
  });
  const content = JSON.parse(fs.readFileSync(path.join(out, "content.json"), "utf8"));
  for (const locale of Object.keys(content.content)) {
    const section = content.content[locale].sections.find((s) => s.type === "changelog");
    assert.ok(
      section.entries.some((e) => e.version === "0.225.0" && e.items.length > 0),
      `0.225.0 is missing from the ${locale} stable changelog`,
    );
  }
});
