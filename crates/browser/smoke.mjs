// The browser package's smoke test (NXS-398): loads the web package wasm-bindgen generated for
// `--target web`, opens a member database in memory, and reads its invitation, the spaces it
// holds (none yet; NXS-522), with the origin's parts in their type (NXS-553), and the board of a space it does not hold yet, and its account's
// identity, and refuses a wait for pairing for an identity that is no identity (NXS-535). It gives
// the recovery code of the account it created, until the code is confirmed (NXS-572). A sync
// of every space, without `spaceId` (NXS-551), reports its wait as a sync of one space does.
// `exists` is there and rejects outside a worker (NXS-586). `syncState` and `reconnect` (NXS-667)
// read the sync and connect again. It signs the account for a session,
// and finds and creates the repository space of a session's project (NXS-607). Node
// stands in for the worker: the in-memory open needs no OPFS and no relay. Usage: node crates/browser/smoke.mjs <package dir>
import { readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import assert from "node:assert/strict";

const dir = resolve(process.argv[2] ?? "target/browser-pkg");
const pkg = await import(pathToFileURL(join(dir, "nexus_flow_browser.js")).href);
await pkg.default({ module_or_path: await readFile(join(dir, "nexus_flow_browser_bg.wasm")) });

const engine = await pkg.openInMemory();
// What a page reads of the sync (NXS-667): the connection, the member's own changes the relay has
// not confirmed, and the SDK's sync error. Before the first sync the database is paused, and a
// reconnect connects nothing: the first sync connects.
assert.deepEqual(await engine.syncState(), { connection: "paused", unconfirmed: 0, error: null });
assert.equal(await engine.reconnect(), undefined, "a reconnect before the first sync resolves");
assert.equal((await engine.syncState()).connection, "paused", "and connects nothing");
const { invitation, fingerprint } = engine.invitation();
assert.ok(invitation.length > 0, "an invitation");
assert.equal(fingerprint.split(/\s+/).length, 12, `twelve blocks: ${fingerprint}`);

assert.deepEqual(await engine.spaces(), [], "a fresh engine holds no space");
// Each space `spaces()` lists carries its repository's origin as host, org and repo, each a string
// or null (NXS-553): a database in memory holds no space to list, so the package's types say it.
const types = await readFile(join(dir, "nexus_flow_browser.d.ts"), "utf8");
const held = types.match(/export interface HeldSpace \{([\s\S]*?)\n\}/)?.[1] ?? "";
for (const part of ["host", "org", "repo"]) {
  assert.match(held, new RegExp(`\\b${part}: string \\| null;`), `HeldSpace has ${part}`);
}

// The account, signed for a session (NXS-607): the vector of tests/session_account.rs, computed
// apart from the package, comes out of the web package too, and a key that is none is refused.
const KEY = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
const signed = await pkg.signSessionAccount(KEY, {
  identity: "ab".repeat(32),
  member: "cd".repeat(32),
  code: "WDJB-MJHT",
});
assert.deepEqual(signed, {
  id: "6tm4oZJUZtouIeF1wTxFlQ",
  sig: "WNQ2pTsiLwb46MGZlge2fvo2OfjaF4PCHAsSs4xCzsI",
});
const unsignedCode = await pkg.signSessionAccount(KEY, { identity: "ab".repeat(32), member: "cd".repeat(32), code: null });
assert.equal(unsignedCode.sig, "FakqkwnERffBmLA16TLyisAwtx-3R-EqgIeOZ1ACMZM", "an absent code is signed empty");
const noKey = await pkg
  .signSessionAccount("AAECAw", { identity: "ab".repeat(32), member: "cd".repeat(32), code: null })
  .then(() => null, (e) => e);
assert.equal(noKey?.kind, "invalid", `a key that is none: ${JSON.stringify(noKey)}`);

// The repository space of a session's project (NXS-607): a link's repository that does not hold is
// refused before anything is read or created; the engine, a device of its own account, creates the
// space and then finds it as its own. A second engine in memory, so the first holds no space.
const projects = await pkg.openInMemory();
const badOrigin = await projects
  .findRepositorySpaces({ host: "localhost", org: "org", repo: "repo" })
  .then(() => null, (e) => e);
assert.equal(badOrigin?.kind, "origin-invalid", `a loopback host: ${JSON.stringify(badOrigin)}`);
const project = await projects.createRepositorySpace({ host: "github.com", org: "Smoke", repo: "Project" });
assert.equal(project.kind, "repository");
assert.deepEqual([project.host, project.org, project.repo], ["github.com", "Smoke", "Project"]);
const found = await projects.findRepositorySpaces({ host: "github.com", org: "smoke", repo: "project" });
assert.deepEqual(found, { own: [{ ...project, tickets: 0, lastChange: null }], others: [] }, "found by the origin's key as its own, with its tickets");
// The owner's board (NXS-651; RFC 0014, "The browser package"): a repository space is no default
// coordination and has no board, no repository records and no goals; a priority outside 0 to 4 is
// refused before it is written; and the package's types carry the RFC's interfaces.
assert.equal(project.isDefault, false, "a repository space is no default coordination");
assert.deepEqual(await projects.board(project.spaceId), [], "a repository space has no board");
assert.deepEqual(await projects.board(project.spaceId, { all: true, held: true }), []);
assert.equal(await projects.boardEntry(project.spaceId, "zz.1"), null);
assert.deepEqual(await projects.boardForTicket(project.spaceId, "app", "NXS-1"), []);
assert.deepEqual(await projects.repositories(project.spaceId), []);
assert.deepEqual(await projects.goals(project.spaceId), []);
assert.equal(await projects.goal(project.spaceId, "zz.1"), null);
const badPriority = await projects.boardPriority(project.spaceId, "zz.1", 7).then(() => null, (e) => e);
assert.equal(badPriority?.kind, "priority-invalid", `priority 7: ${JSON.stringify(badPriority)}`);
assert.equal(badPriority?.code, "priority_invalid", "RFC 0014's code, verbatim");
const badSpace = await projects.board("not-a-space").then(() => null, (e) => e);
assert.equal(badSpace?.kind, "invalid", `a malformed space id: ${JSON.stringify(badSpace)}`);
assert.ok(!badSpace.message.includes("spaceId"), `the parameter is space: ${badSpace.message}`);
const notCoordination = await projects.boardDone(project.spaceId, "ka.1").then(() => null, (e) => e);
assert.equal(notCoordination?.kind, "entry-not-found", `boardDone on a repository space: ${JSON.stringify(notCoordination)}`);
assert.equal(notCoordination?.code, "entry_not_found");
for (const name of ["BoardEntry", "BoardFilter", "Repository", "Goal"]) {
  assert.match(types, new RegExp(`export interface ${name} \\{`), `the types have ${name}`);
}
assert.match(types, /targetDate: string \| null;/, "a goal has its target date");
assert.match(types, /board\(space: string, filter\?: BoardFilter\): Promise<BoardEntry\[\]>/, "board's filter is optional");
assert.match(types, /repositories\(space: string\): Promise<Repository\[\]>/, "repositories answers Repository[]");
assert.match(held, /\bisDefault: boolean;/, "HeldSpace has isDefault");
// The requests between repositories (NXS-676; RFC 0009): a repository space holds none, a write
// there is not-found, a filter the package does not know is invalid, and the types carry the
// interfaces and the two decisions that need a reason.
assert.deepEqual(await projects.requests(project.spaceId, "app"), [], "a repository space has no requests");
assert.deepEqual(await projects.requests(project.spaceId, "app", { all: true, status: ["done"] }), []);
assert.equal(await projects.request(project.spaceId, "app", "zz.1"), null);
const requestElsewhere = await projects.requestAccept(project.spaceId, "app", "zz.1").then(() => null, (e) => e);
assert.equal(requestElsewhere?.kind, "not-found", `requestAccept on a repository space: ${JSON.stringify(requestElsewhere)}`);
const badDirection = await projects.requests(project.spaceId, "app", { direction: "sideways" }).then(() => null, (e) => e);
assert.equal(badDirection?.kind, "invalid", `direction sideways: ${JSON.stringify(badDirection)}`);
for (const name of ["Request", "RequestDetail", "RequestFilter", "ThreadEntry", "RequestTicket"]) {
  assert.match(types, new RegExp(`export interface ${name} `), `the types have ${name}`);
}
assert.match(types, /memberKind: "device" \| "agent" \| "subAgent" \| null;/, "a Person has its member kind");
assert.match(types, /requests\(space: string, repository: string, filter\?: RequestFilter\): Promise<Request\[\]>/);
assert.match(types, /requestDecline\(space: string, repository: string, request: string, reason: string\): Promise<RequestDetail>/, "decline needs a reason");
assert.match(types, /requestReopen\(space: string, repository: string, request: string, reason: string\): Promise<RequestDetail>/, "reopen needs a reason");
assert.match(types, /requestAccept\(space: string, repository: string, request: string, comment\?: string \| null\): Promise<RequestDetail>/);

// The relay options take an admission function (NXS-607); anything else in its place is refused.
const noAdmission = await projects
  .sync({ relayUrl: "ws://127.0.0.1:9", relayToken: async () => "t", admission: "not a function" })
  .then(() => null, (e) => e);
assert.equal(noAdmission?.kind, "other", "an admission that is no function is refused");
assert.match(noAdmission?.message ?? "", /admission/, "the refusal names the admission");
await projects.close();

assert.equal(typeof pkg.openForPairing, "function", "the package opens a database for pairing");
// `exists(name)` (NXS-586) looks at OPFS, which only a Dedicated Worker reaches: outside one it
// rejects with `{ kind, message }` like an open, and creates nothing. persistent.mjs looks in a
// real browser.
assert.equal(typeof pkg.exists, "function", "the package looks at a name before an open");
const noWorker = await pkg.exists("nxs-smoke").then(() => null, (e) => e);
assert.equal(noWorker?.kind, "other", `no worker, no OPFS: ${JSON.stringify(noWorker)}`);
const badName = await pkg.exists("Not A Name").then(() => null, (e) => e);
assert.equal(badName?.kind, "other", `a name the SDK does not take: ${JSON.stringify(badName)}`);
assert.match(await engine.identity(), /^[0-9a-f]{64}$/, "an engine in memory has an account");
const noIdentity = await engine
  .waitForPairing({ identity: "not hex", relayUrl: "ws://127.0.0.1:9", relayToken: async () => "t" })
  .then(() => null, (e) => e);
assert.equal(noIdentity?.kind, "invalid", `no identity: ${JSON.stringify(noIdentity)}`);

// The two-words path and the pairing of another device (NXS-535): a request for no identity and
// an invitation that is none are refused before anything reaches the relay, and an engine of an
// account follows its mailbox, where nothing waits yet.
const relay = { relayUrl: "ws://127.0.0.1:9", relayToken: async () => "t" };
const noRequest = await engine
  .requestPairing({ identity: "not hex", ...relay })
  .then(() => null, (e) => e);
assert.equal(noRequest?.kind, "invalid", `a request for no identity: ${JSON.stringify(noRequest)}`);
const noInvitation = await engine
  .pairThroughRelay({ invitation: "no invitation", ...relay })
  .then(() => null, (e) => e);
assert.equal(noInvitation?.kind, "invalid", `no invitation: ${JSON.stringify(noInvitation)}`);
const requests = await engine.pairingRequests(relay);
assert.deepEqual(await requests.open(), [], "no request waits");
requests.close();
const closedRequests = await requests.open().then(() => null, (e) => e);
assert.equal(closedRequests?.kind, "other", "closed requests list nothing");

// The recovery code of the account the database created (NXS-572): twelve words and two
// positions, kept until two matching words confirm it. The words are the ones the engine drew.
const code = await engine.recoveryCode();
assert.equal(code?.words.length, 12, "the account's code has twelve words");
const [first, second] = code.challenge;
assert.ok(1 <= first && first < second && second <= 12, `two positions: ${code.challenge}`);
const wrong = code.words.find((w) => w !== code.words[first - 1]);
const wrongWord = await code.confirm([wrong, code.words[second - 1]]).then(() => null, (e) => e);
assert.equal(wrongWord?.kind, "invalid", `a wrong word: ${wrongWord?.kind}`);
assert.notEqual(await engine.recoveryCode(), null, "a wrong word keeps the code");
await code.confirm([code.words[first - 1], code.words[second - 1]]);
assert.equal(await engine.recoveryCode(), null, "a confirmed code is forgotten");

const board = await engine.tickets("00112233445566778899aabbccddeeff");
assert.deepEqual(board, { projects: [], unassigned: [] }, "nothing before a sync");

// The factory's reads (NXS-641) answer from what the database holds: nothing before a sync.
const space = "00112233445566778899aabbccddeeff";
assert.deepEqual(await engine.factoryParts(space), [], "no factory before a sync");
assert.equal(await engine.factoryPart(space, "config"), null, "no part before a sync");
assert.equal(await engine.factoryPart(space, "config", "0123456789abcdef"), null);
assert.deepEqual(await engine.factoryHistory(space, "config"), []);
assert.deepEqual(await engine.factoryProposals(space), []);
assert.deepEqual(await engine.factoryProposals(space, "open"), []);
assert.equal(await engine.factoryProposal(space, "ka.1"), null);
assert.deepEqual(await engine.goals(space), [], "no goals before a sync");
assert.equal(await engine.goal(space, "ka.1"), null);
assert.deepEqual(await engine.decisions(space), [], "no decisions before a sync");
assert.deepEqual(await engine.decisions(space, { current: true, topic: "factory" }), []);
assert.equal(await engine.decision(space, "2026-12-28-a-decision"), null);
const badFilter = await engine.decisions(space, { current: "yes" }).then(() => null, (e) => e);
assert.equal(badFilter?.kind, "invalid", `a filter that is none: ${badFilter?.kind}`);
// The factory's writes (NXS-641) refuse what nxs refuses, and write nothing into a space the
// database does not hold.
const badEdit = await engine.factoryEdit(space, "nonsense", "# A\n", "Why.").then(() => null, (e) => e);
assert.equal(badEdit?.kind, "invalid", `an edit of no part: ${badEdit?.kind}`);
const noWhy = await engine.factoryEdit(space, "config", "# A\n", " ").then(() => null, (e) => e);
assert.equal(noWhy?.kind, "invalid", `an edit without a reason: ${noWhy?.kind}`);
// A base version (NXS-693) is a string; one that is none is refused before anything is read.
const badBase = await engine
  .factoryEdit(space, "config", "# A\n", "Why.", { baseVersion: 7 })
  .then(() => null, (e) => e);
assert.equal(badBase?.kind, "invalid", `a base version that is no string: ${badBase?.kind}`);
const withBase = await engine
  .factoryEdit(space, "nonsense", "# A\n", "Why.", { baseVersion: "0123456789abcdef" })
  .then(() => null, (e) => e);
assert.equal(withBase?.kind, "invalid", `an edit of no part, with a base: ${withBase?.kind}`);
const unheld = await engine.factoryAccept(space, "ka.1").then(() => null, (e) => e);
assert.ok(unheld?.kind, "an accept in a space the database does not hold is refused");
const declineUnheld = await engine.factoryDecline(space, "ka.1", "No.").then(() => null, (e) => e);
assert.ok(declineUnheld?.kind, "a decline in a space the database does not hold is refused");
// The install (NXS-636) writes nothing into a space the database does not hold.
const installUnheld = await engine.factoryInstall(space).then(() => null, (e) => e);
assert.ok(installUnheld?.kind, "an install in a space the database does not hold is refused");
const badTarget = await engine.factoryPart(space, "nonsense").then(() => null, (e) => e);
assert.equal(badTarget?.kind, "invalid", `a target that names no part: ${badTarget?.kind}`);
const badStatus = await engine.factoryProposals(space, "maybe").then(() => null, (e) => e);
assert.equal(badStatus?.kind, "invalid", `a status that is none: ${badStatus?.kind}`);

let calls = 0;
const unsubscribe = engine.onChange(() => calls++);
assert.equal(typeof unsubscribe, "function");
unsubscribe();

const refused = await engine.tickets("not a space id").then(
  () => null,
  (e) => e,
);
assert.equal(refused?.kind, "invalid", "a malformed space id, in every call (NXS-651)");

// A sync that cannot reach its relay reports what it waits on after each turn (NXS-509), and a
// close ends it.
const statuses = [];
const waiting = engine
  .sync({
    spaceId: "00112233445566778899aabbccddeeff",
    relayUrl: "ws://127.0.0.1:9",
    relayToken: async () => "t",
    onStatus: (status) => statuses.push(status),
  })
  .then(() => null, (e) => e);
while (statuses.length === 0) await new Promise((r) => setTimeout(r, 50));
assert.deepEqual(Object.keys(statuses[0]).sort(), [
  "behind", "connection", "error", "errorTurns", "held", "initialSyncComplete", "lastError",
  "spaceId", "unconfirmed",
]);
assert.equal(statuses[0].spaceId, "00112233445566778899aabbccddeeff");
assert.equal(statuses[0].held, false, "nothing held without a relay");
// A reconnect while a sync waits drops the attempt and connects again; the sync keeps waiting.
const turns = statuses.length;
await engine.reconnect();
while (statuses.length === turns) await new Promise((r) => setTimeout(r, 50));
assert.notEqual((await engine.syncState()).connection, "paused", "connecting again after a reconnect");
assert.deepEqual(await engine.spaces(), [], "a space not held yet is not listed");

// A sync of every space the database holds (NXS-551): without a relay it waits to connect, with
// no space to name yet, while the boards of any two spaces still read.
const everyStatus = [];
const waitingForAll = engine
  .sync({
    relayUrl: "ws://127.0.0.1:9",
    relayToken: async () => "t",
    onStatus: (status) => everyStatus.push(status),
  })
  .then(() => null, (e) => e);
while (everyStatus.length === 0) await new Promise((r) => setTimeout(r, 50));
assert.equal(everyStatus[0].spaceId, null, "no space to name while it waits to connect");
assert.equal(everyStatus[0].connection === "connected", false, "no relay, no connection");
for (const spaceId of ["00112233445566778899aabbccddeeff", "ffeeddccbbaa99887766554433221100"]) {
  assert.deepEqual(await engine.tickets(spaceId), { projects: [], unassigned: [] }, "any space reads");
}

await engine.close();
assert.equal((await waiting)?.kind, "other", "a close ends a waiting sync");
assert.equal((await waitingForAll)?.kind, "other", "a close ends a waiting sync of every space");
const closed = await engine
  .sync({ spaceId: "00112233445566778899aabbccddeeff", relayUrl: "ws://127.0.0.1:9", relayToken: async () => "t" })
  .then(() => null, (e) => e);
assert.equal(closed?.kind, "other", "a closed engine rejects");
const reconnectClosed = await engine.reconnect().then(() => null, (e) => e);
assert.equal(reconnectClosed?.kind, "other", "a closed engine does not reconnect");
const stateClosed = await engine.syncState().then(() => null, (e) => e);
assert.equal(stateClosed?.kind, "other", "a closed engine has no sync state");
const spacesClosed = await engine.spaces().then(() => null, (e) => e);
assert.equal(spacesClosed?.kind, "other", "a closed engine lists no spaces");
const identityClosed = await engine.identity().then(() => null, (e) => e);
assert.equal(identityClosed?.kind, "other", "a closed engine has no identity");
// The code the page still holds keeps the database open no longer than close(): it reads empty
// then, and node exits.
assert.deepEqual(code.words, [], "a code reads empty after close()");
const confirmClosed = await code.confirm(["a", "b"]).then(() => null, (e) => e);
assert.equal(confirmClosed?.kind, "other", "a code confirms nothing after close()");
console.log("browser package smoke test: ok");
