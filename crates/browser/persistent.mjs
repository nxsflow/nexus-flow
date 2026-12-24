// The browser package's persistent open in a real browser (NXS-522): serves the web package
// wasm-bindgen generated for `--target web`, starts headless Chrome, and drives Dedicated Workers
// on the origin's OPFS through the DevTools protocol. A worker opens the database `name`; a second
// worker, as a second tab would, is refused while the first holds it; once the first closed and
// ended, as at a reload, a new worker opens the same name and gets the same member and spaces; a
// name the SDK does not take is refused, and another name is another member. A database opened for
// pairing (NXS-535) has an invitation and no account identity yet; after a reload openPersistent
// reopens it as the same member, still waiting, and openForPairing deletes it and makes a new
// member, also without an account identity (NXS-608);
// a wait for an identity that is no identity is refused before anything reaches a relay, and it
// follows no account's requests before it is paired. `exists(name)` (NXS-586) answers null under a
// name never opened, creating no database there and no IndexedDB database under the name, and
// gives the storage back so that another worker opens; "account" for a database openPersistent
// made, "waiting" for one openForPairing made, also while this worker holds that database open,
// whose engine still reads and writes afterwards; and is refused while another tab holds the
// storage. `discardPairing` (NXS-607) deletes a database still waiting to be paired and refuses an
// account's.
// Usage: node crates/browser/persistent.mjs <package dir>   (CHROME names the browser binary)
import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import assert from "node:assert/strict";

const dir = resolve(process.argv[2] ?? "target/browser-pkg");
const chrome = process.env.CHROME ?? "google-chrome";

// The worker: one engine at a time, driven by messages; a rejection comes back as `error`.
const WORKER = `
import init, * as pkg from "/pkg/nexus_flow_browser.js";
const ready = init({ module_or_path: "/pkg/nexus_flow_browser_bg.wasm" });
let engine = null;
onmessage = async ({ data }) => {
  try {
    await ready;
    let ok = null;
    if (data.op === "open") {
      engine = await pkg.openPersistent(data.name);
      ok = engine.invitation();
    } else if (data.op === "pairing") {
      engine = await pkg.openForPairing(data.name);
      ok = { invitation: engine.invitation().invitation, identity: await engine.identity() };
    } else if (data.op === "wait") {
      ok = await engine.waitForPairing({
        identity: data.identity, relayUrl: "ws://127.0.0.1:9", relayToken: async () => "t",
      });
    } else if (data.op === "requests") {
      ok = await engine.pairingRequests({ relayUrl: "ws://127.0.0.1:9", relayToken: async () => "t" });
    } else if (data.op === "exists") {
      ok = await pkg.exists(data.name);
    } else if (data.op === "existsHere") {
      const kind = await pkg.exists(data.name);
      ok = { kind, identity: await engine.identity(), invitation: engine.invitation().invitation };
    } else if (data.op === "confirm") {
      const code = await engine.recoveryCode();
      const [first, second] = code.challenge;
      await code.confirm([code.words[first - 1], code.words[second - 1]]);
      ok = await engine.recoveryCode();
    } else if (data.op === "idb") {
      ok = (await indexedDB.databases()).map((d) => d.name);
    } else if (data.op === "spaces") {
      ok = await engine.spaces();
    } else if (data.op === "discard") {
      await pkg.discardPairing(engine);
      engine = null;
    } else if (data.op === "close") {
      await engine.close();
      engine = null;
    }
    postMessage({ ok });
  } catch (e) {
    postMessage({ error: e instanceof Error ? { kind: "thrown", message: String(e) } : e });
  }
};
`;

// The page: what the test asks of the workers, in order.
const SCENARIO = `(async () => {
  const worker = () => {
    const w = new Worker("/worker.mjs", { type: "module" });
    const call = (msg) => new Promise((r) => { w.onmessage = (e) => r(e.data); w.postMessage(msg); });
    return { call, end: () => w.terminate() };
  };
  const out = {};
  const look = worker();
  out.freshExists = await look.call({ op: "exists", name: "nxs-reload" });
  out.freshAgain = await look.call({ op: "exists", name: "nxs-reload" });
  out.freshIdb = await look.call({ op: "idb" });
  out.invalidExists = await look.call({ op: "exists", name: "Not A Name" });
  const first = worker();
  out.first = await first.call({ op: "open", name: "nxs-reload" });
  out.firstSpaces = await first.call({ op: "spaces" });
  out.firstHere = await first.call({ op: "existsHere", name: "nxs-reload" });
  out.firstSpacesAfter = await first.call({ op: "spaces" });
  out.firstConfirm = await first.call({ op: "confirm" });
  const tab = worker();
  out.secondTab = await tab.call({ op: "open", name: "nxs-reload" });
  out.secondTabExists = await tab.call({ op: "exists", name: "nxs-reload" });
  tab.end();
  out.firstClose = await first.call({ op: "close" });
  first.end();
  const reload = worker();
  out.reload = await reload.call({ op: "open", name: "nxs-reload" });
  out.reloadSpaces = await reload.call({ op: "spaces" });
  out.reloadClose = await reload.call({ op: "close" });
  reload.end();
  out.accountExists = await look.call({ op: "exists", name: "nxs-reload" });
  const bad = worker();
  out.invalid = await bad.call({ op: "open", name: "Not A Name" });
  bad.end();
  const other = worker();
  out.other = await other.call({ op: "open", name: "nxs-other" });
  await other.call({ op: "close" });
  other.end();
  const pairing = worker();
  out.pairing = await pairing.call({ op: "pairing", name: "nxs-pairing" });
  out.pairingWait = await pairing.call({ op: "wait", identity: "not hex" });
  out.pairingRequests = await pairing.call({ op: "requests" });
  out.pairingHere = await pairing.call({ op: "existsHere", name: "nxs-pairing" });
  await pairing.call({ op: "close" });
  pairing.end();
  const pairingKept = worker();
  out.pairingKept = await pairingKept.call({ op: "open", name: "nxs-pairing" });
  await pairingKept.call({ op: "close" });
  pairingKept.end();
  const pairingReload = worker();
  out.pairingReload = await pairingReload.call({ op: "pairing", name: "nxs-pairing" });
  await pairingReload.call({ op: "close" });
  pairingReload.end();
  out.waitingExists = await look.call({ op: "exists", name: "nxs-pairing" });
  const discard = worker();
  out.discardOpened = await discard.call({ op: "pairing", name: "nxs-discard" });
  out.discard = await discard.call({ op: "discard" });
  discard.end();
  out.discardedExists = await look.call({ op: "exists", name: "nxs-discard" });
  const keep = worker();
  await keep.call({ op: "open", name: "nxs-reload" });
  out.discardAccount = await keep.call({ op: "discard" });
  out.discardAccountSpaces = await keep.call({ op: "spaces" });
  await keep.call({ op: "close" });
  keep.end();
  out.keptExists = await look.call({ op: "exists", name: "nxs-reload" });
  look.end();
  return out;
})()`;

const TYPES = { ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm" };
const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://x").pathname;
  try {
    let body;
    let type = "text/html";
    if (path === "/worker.mjs") [body, type] = [WORKER, TYPES[".mjs"]];
    else if (path.startsWith("/pkg/") && !path.includes("..")) {
      body = await readFile(join(dir, path.slice(5)));
      type = TYPES[extname(path)] ?? "application/octet-stream";
    } else body = "<!doctype html><title>persistent</title>";
    res.writeHead(200, { "content-type": type }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const origin = `http://127.0.0.1:${server.address().port}`;

const profile = await mkdtemp(join(tmpdir(), "nxs-browser-"));
const browser = spawn(chrome, [
  "--headless=new", "--no-sandbox", "--no-first-run", "--no-default-browser-check",
  "--disable-background-networking", "--disable-component-update",
  "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });

let result;
try {
  const ws = await new Promise((r, fail) => {
    let text = "";
    browser.stderr.on("data", (chunk) => {
      text += chunk;
      const found = text.match(/DevTools listening on (ws:\/\/\S+)/);
      if (found) r(found[1]);
    });
    browser.on("exit", (code) => fail(new Error(`the browser ended (${code}): ${text}`)));
  });
  const port = new URL(ws).port;
  const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = pages.find((t) => t.type === "page");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => socket.addEventListener("open", r, { once: true }));
  let next = 0;
  const waiting = new Map();
  socket.addEventListener("message", (e) => {
    const msg = JSON.parse(e.data);
    if (waiting.has(msg.id)) waiting.get(msg.id)(msg), waiting.delete(msg.id);
  });
  const send = (method, params = {}) =>
    new Promise((r) => {
      const id = ++next;
      waiting.set(id, r);
      socket.send(JSON.stringify({ id, method, params }));
    });
  await send("Page.navigate", { url: `${origin}/` });
  await new Promise((r) => setTimeout(r, 500));
  const answer = await send("Runtime.evaluate", {
    expression: SCENARIO, awaitPromise: true, returnByValue: true,
  });
  if (answer.result?.exceptionDetails) throw new Error(JSON.stringify(answer.result.exceptionDetails));
  result = answer.result.result.value;
  socket.close();
} finally {
  const ended = new Promise((r) => browser.once("exit", r));
  browser.kill();
  await ended;
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}

const {
  first, firstSpaces, secondTab, firstClose, reload, reloadSpaces, reloadClose, invalid, other,
  pairing, pairingWait, pairingRequests, pairingKept, pairingReload,
  freshExists, freshAgain, freshIdb, invalidExists, secondTabExists, accountExists, waitingExists,
  firstHere, firstSpacesAfter, firstConfirm, pairingHere,
  discardOpened, discard, discardedExists, discardAccount, discardAccountSpaces, keptExists,
} = result;
// discardPairing (NXS-607): a database still waiting to be paired is closed and deleted, so nothing
// is left under its name; an account's database is never deleted, and its engine stays open.
assert.ok(discardOpened.ok?.invitation, `a database to discard: ${JSON.stringify(discardOpened)}`);
assert.deepEqual(discard, { ok: null }, `discarded: ${JSON.stringify(discard)}`);
assert.deepEqual(discardedExists, { ok: null }, `nothing left under its name: ${JSON.stringify(discardedExists)}`);
assert.equal(discardAccount.error?.kind, "not-allowed", `an account is kept: ${JSON.stringify(discardAccount)}`);
assert.ok(Array.isArray(discardAccountSpaces.ok), `its engine stays open: ${JSON.stringify(discardAccountSpaces)}`);
assert.deepEqual(keptExists, { ok: "account" }, `the account is still there: ${JSON.stringify(keptExists)}`);
assert.equal(firstHere.ok?.kind, "account", `a look at the account this worker holds open: ${JSON.stringify(firstHere)}`);
assert.match(firstHere.ok.identity, /^[0-9a-f]{64}$/, "the open engine still reads its account");
assert.equal(firstHere.ok.invitation, first.ok.invitation, "the same member");
assert.deepEqual(firstSpacesAfter, firstSpaces, "the open engine still lists its spaces");
assert.deepEqual(firstConfirm, { ok: null }, `and still writes: it confirms its recovery code: ${JSON.stringify(firstConfirm)}`);
assert.equal(pairingHere.ok?.kind, "waiting", `a look at the pairing database this worker holds open: ${JSON.stringify(pairingHere)}`);
assert.equal(pairingHere.ok.identity, null, "the open engine still waits to be paired");
assert.deepEqual(freshExists, { ok: null }, `nothing under a name never opened: ${JSON.stringify(freshExists)}`);
assert.deepEqual(freshAgain, { ok: null }, "the look created no database");
assert.ok(Array.isArray(freshIdb.ok), `IndexedDB lists its databases: ${JSON.stringify(freshIdb)}`);
assert.ok(!freshIdb.ok.includes("nxs-reload"), `the look created no keys: ${JSON.stringify(freshIdb)}`);
assert.equal(invalidExists.error?.kind, "other", `a name the SDK does not take: ${JSON.stringify(invalidExists)}`);
assert.equal(
  secondTabExists.error?.kind, "storage-failed",
  `a look while another tab holds the storage: ${JSON.stringify(secondTabExists)}`,
);
assert.deepEqual(accountExists, { ok: "account" }, `openPersistent made an account: ${JSON.stringify(accountExists)}`);
assert.deepEqual(waitingExists, { ok: "waiting" }, `openForPairing made a waiting one: ${JSON.stringify(waitingExists)}`);
assert.ok(first.ok, `the first open: ${JSON.stringify(first)}`);
assert.equal(first.ok.fingerprint.split(/\s+/).length, 12, "a fingerprint of twelve blocks");
assert.deepEqual(firstSpaces, { ok: [] }, "a new database holds no space yet");
assert.equal(secondTab.error?.kind, "storage-failed", `a second tab is refused: ${JSON.stringify(secondTab)}`);
assert.deepEqual(firstClose, { ok: null });
assert.ok(reload.ok, `the open after the reload: ${JSON.stringify(reload)}`);
assert.equal(reload.ok.fingerprint, first.ok.fingerprint, "the same account after a reload");
assert.equal(reload.ok.invitation, first.ok.invitation, "the same member after a reload");
assert.deepEqual(reloadSpaces, firstSpaces, "the same spaces after a reload");
assert.deepEqual(reloadClose, { ok: null });
assert.equal(invalid.error?.kind, "other", `a name the SDK does not take: ${JSON.stringify(invalid)}`);
assert.ok(other.ok, `another name: ${JSON.stringify(other)}`);
assert.notEqual(other.ok.fingerprint, first.ok.fingerprint, "another name is another member");
assert.ok(pairing.ok?.invitation, `a database opened for pairing: ${JSON.stringify(pairing)}`);
assert.equal(pairing.ok.identity, null, "no account before it is paired");
assert.equal(pairingWait.error?.kind, "invalid", `no identity: ${JSON.stringify(pairingWait)}`);
assert.equal(pairingRequests.error?.kind, "not-allowed", `no account: ${JSON.stringify(pairingRequests)}`);
assert.equal(
  pairingKept.ok?.invitation, pairing.ok.invitation,
  `openPersistent reopens the waiting database as the same member: ${JSON.stringify(pairingKept)}`,
);
assert.ok(pairingReload.ok?.invitation, `openForPairing after a reload: ${JSON.stringify(pairingReload)}`);
assert.notEqual(
  pairingReload.ok.invitation, pairing.ok.invitation,
  "openForPairing replaces a database left waiting with a new member",
);
assert.equal(pairingReload.ok.identity, null, "the new member waits to be paired");
console.log("browser package persistent test: ok");
