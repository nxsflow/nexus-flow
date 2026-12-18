// The browser package's hand-off to nxs in a real browser (NXS-564; RFC 0012, "The browser
// joins", "The request to the loopback"): serves the web package wasm-bindgen generated for
// `--target web`, starts headless Chrome, and drives a Dedicated Worker through the DevTools
// protocol. Fake loopbacks on 127.0.0.1 play nxs's `/pair`: they check the signed body as nxs
// does, `Origin` and `Host`, and answer with CORS for the page's origin, or without it.
//
// - From a page on the loopback itself, `handOver` POSTs the database's invitation, signed under
//   the run's mac, as `text/plain;charset=UTF-8` with no cookie, and resolves with the answer:
//   200, or 502 when the pairing failed. A mac that is no key is refused before anything is sent.
//   An answer without CORS, or a port nobody listens on, rejects with `loopback-blocked`.
// - From a page the browser takes for a public site (`--ip-address-space-overrides`), the request
//   needs the `loopback-network` permission: denied, `handOver` rejects with `loopback-blocked`
//   before anything is sent; granted, it hands over.
// Usage: node crates/browser/handover.mjs <package dir>   (CHROME names the browser binary)
import { spawn } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import assert from "node:assert/strict";

const dir = resolve(process.argv[2] ?? "target/browser-pkg");
const chrome = process.env.CHROME ?? "google-chrome";

// Generated for this run only.
const mac = randomBytes(32).toString("base64url");
const state = randomBytes(16).toString("base64url");

const WORKER = `
import init, * as pkg from "/pkg/nexus_flow_browser.js";
const ready = init({ module_or_path: "/pkg/nexus_flow_browser_bg.wasm" });
let engine = null;
onmessage = async ({ data }) => {
  try {
    await ready;
    let ok = null;
    if (data.op === "open") {
      engine = await pkg.openForPairing(data.name);
      ok = engine.invitation().invitation;
    } else if (data.op === "handOver") {
      ok = await engine.handOver({ port: data.port, state: data.state, mac: data.mac });
    } else if (data.op === "close") {
      await engine.close();
    }
    postMessage({ ok });
  } catch (e) {
    postMessage({ error: e instanceof Error ? { kind: "thrown", message: String(e) } : e });
  }
};
`;

const scenario = (ports, name, gated = false) => `(async () => {
  const w = new Worker("/worker.mjs", { type: "module" });
  const call = (msg) => new Promise((r) => { w.onmessage = (e) => r(e.data); w.postMessage(msg); });
  const out = {};
  const hand = (port, key = ${JSON.stringify(mac)}) =>
    call({ op: "handOver", port, state: ${JSON.stringify(state)}, mac: key });
  out.invitation = await call({ op: "open", name: ${JSON.stringify(name)} });
  out.paired = await hand(${ports.ok});
  out.noKey = await hand(${ports.ok}, "AAECAw");
  out.failed = await hand(${ports.failed});
  out.noCors = await hand(${ports.noCors});
  out.closed = await hand(${ports.closed});
  if (${gated}) {
    const status = await navigator.permissions.query({ name: "loopback-network" });
    out.permission = status.state;
    out.direct = await fetch("http://127.0.0.1:${ports.failed}/pair", {
      method: "POST", body: "x", credentials: "omit", targetAddressSpace: "loopback",
    }).then((r) => r.status, (e) => String(e));
  }
  await call({ op: "close" });
  w.terminate();
  return out;
})()`;

/// A fake loopback: nxs's `/pair` as RFC 0012 has it, answering `status`, with CORS for `origin`
/// when `cors`. It records each request it got.
async function loopback(status, cors, origin) {
  const got = [];
  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      const port = server.address().port;
      const [signed, sig] = body.split("&sig=");
      const expected = createHmac("sha256", Buffer.from(mac, "base64url"))
        .update(`nexus-flow-connect-v1\n${signed}`)
        .digest("base64url");
      const values = new URLSearchParams(signed ?? "");
      got.push({
        method: req.method,
        path: req.url,
        host: req.headers.host,
        origin: req.headers.origin,
        type: req.headers["content-type"],
        cookie: req.headers.cookie ?? null,
        signed: sig === expected,
        form: [...values.keys()],
        state: values.get("state"),
        invitation: values.get("invitation"),
      });
      const headers = cors() ? { "access-control-allow-origin": origin(), vary: "Origin" } : {};
      if (req.method === "OPTIONS") {
        res.writeHead(204, {
          ...headers,
          "access-control-allow-methods": "POST",
          "access-control-allow-headers": "Content-Type",
        }).end();
        return;
      }
      const ok =
        req.method === "POST" && req.url === "/pair" && req.headers.host === `127.0.0.1:${port}` &&
        req.headers.origin === origin() && sig === expected;
      res.writeHead(ok ? status : 400, { ...headers, "content-type": "text/plain" })
        .end(ok ? `answered ${status}` : "refused");
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { server, got, port: server.address().port };
}

const TYPES = { ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm" };
const site = createServer(async (req, res) => {
  const path = new URL(req.url, "http://x").pathname;
  try {
    let body;
    let type = "text/html";
    if (path === "/worker.mjs") [body, type] = [WORKER, TYPES[".mjs"]];
    else if (path.startsWith("/pkg/") && !path.includes("..")) {
      body = await readFile(join(dir, path.slice(5)));
      type = TYPES[extname(path)] ?? "application/octet-stream";
    } else body = "<!doctype html><title>handover</title>";
    res.writeHead(200, { "content-type": type, "set-cookie": "session=page; SameSite=None; Secure" })
      .end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((r) => site.listen(0, "127.0.0.1", r));
const page = `http://127.0.0.1:${site.address().port}`;

/// Runs `expression` in a page of `page` in a fresh headless Chrome started with `flags`, after
/// `before` sent its DevTools commands; gives the expression's value.
async function inChrome(flags, expression, before = async () => {}) {
  const profile = await mkdtemp(join(tmpdir(), "nxs-browser-"));
  const browser = spawn(chrome, [
    "--headless=new", "--no-sandbox", "--no-first-run", "--no-default-browser-check",
    "--disable-background-networking", "--disable-component-update",
    "--remote-debugging-port=0", `--user-data-dir=${profile}`, ...flags, "about:blank",
  ], { stdio: ["ignore", "ignore", "pipe"] });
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
    const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
    const connect = async (url) => {
      const socket = new WebSocket(url);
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
      return { socket, send };
    };
    const whole = await connect(version.webSocketDebuggerUrl);
    await before(whole.send);
    const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const tab = await connect(pages.find((t) => t.type === "page").webSocketDebuggerUrl);
    await tab.send("Page.navigate", { url: `${page}/` });
    await new Promise((r) => setTimeout(r, 500));
    const answer = await tab.send("Runtime.evaluate", {
      expression, awaitPromise: true, returnByValue: true,
    });
    if (answer.result?.exceptionDetails) {
      throw new Error(JSON.stringify(answer.result.exceptionDetails));
    }
    tab.socket.close();
    whole.socket.close();
    return { value: answer.result.result.value, product: version.Browser };
  } finally {
    const ended = new Promise((r) => browser.once("exit", r));
    browser.kill();
    await ended;
    await rm(profile, { recursive: true, force: true, maxRetries: 5 });
  }
}

const loopbacks = async () => {
  const ok = await loopback(200, () => true, () => page);
  const failed = await loopback(502, () => true, () => page);
  const noCors = await loopback(200, () => false, () => page);
  const closed = await loopback(200, () => true, () => page);
  closed.server.close();
  return { ok, failed, noCors, closed };
};
const portsOf = (l) => ({ ok: l.ok.port, failed: l.failed.port, noCors: l.noCors.port, closed: l.closed.port });
const end = (l) => Object.values(l).forEach((x) => x.server.close());

try {
  // From a page on the loopback itself: no permission is involved.
  const local = await loopbacks();
  const { value: out, product } = await inChrome([], scenario(portsOf(local), "nxs-handover"));
  end(local);
  assert.ok(out.invitation.ok, `the open: ${JSON.stringify(out.invitation)}`);
  assert.deepEqual(out.paired, { ok: { status: 200, text: "answered 200" } }, JSON.stringify(out.paired));
  assert.equal(local.ok.got.length, 1, `one request, no preflight: ${JSON.stringify(local.ok.got)}`);
  const [sent] = local.ok.got;
  assert.equal(sent.method, "POST");
  assert.equal(sent.path, "/pair");
  assert.equal(sent.host, `127.0.0.1:${local.ok.port}`);
  assert.equal(sent.origin, page, "the worker sends the page's origin");
  assert.equal(sent.type, "text/plain;charset=UTF-8");
  assert.equal(sent.cookie, null, "no cookie");
  assert.ok(sent.signed, "the body is signed under the run's mac");
  assert.deepEqual(sent.form, ["v", "dir", "state", "invitation"]);
  assert.equal(sent.state, state);
  assert.equal(sent.invitation, out.invitation.ok, "the database's own invitation");
  assert.equal(out.noKey.error?.kind, "invalid", JSON.stringify(out.noKey));
  assert.deepEqual(out.failed, { ok: { status: 502, text: "answered 502" } }, JSON.stringify(out.failed));
  assert.equal(out.noCors.error?.kind, "loopback-blocked", JSON.stringify(out.noCors));
  assert.equal(out.noCors.error.message.includes(mac), false, "the mac is in no message");
  assert.equal(out.closed.error?.kind, "loopback-blocked", JSON.stringify(out.closed));

  // From a page the browser takes for a public site: the permission decides.
  const publicPage = [`--ip-address-space-overrides=127.0.0.1:${site.address().port}=public`];
  const setting = (value) => (send) =>
    send("Browser.setPermission", { permission: { name: "loopback-network" }, setting: value, origin: page })
      .then((r) => assert.ok(!r.error, `set the permission ${value}: ${JSON.stringify(r.error)}`));

  const denied = await loopbacks();
  const { value: refused } = await inChrome(publicPage, scenario(portsOf(denied), "nxs-denied", true), setting("denied"));
  end(denied);
  assert.equal(refused.paired.error?.kind, "loopback-blocked", JSON.stringify(refused.paired));
  assert.equal(refused.permission, "denied", "the browser knows loopback-network");
  assert.match(String(refused.direct), /TypeError/, `Chrome itself blocks the request: ${refused.direct}`);
  assert.equal(denied.ok.got.length, 0, "nothing is sent while the permission is denied");
  assert.equal(denied.failed.got.length, 0, "nothing reaches the loopback past the denied permission");

  const granted = await loopbacks();
  const { value: allowed } = await inChrome(publicPage, scenario(portsOf(granted), "nxs-granted", true), setting("granted"));
  end(granted);
  assert.equal(allowed.permission, "granted");
  assert.deepEqual(allowed.paired, { ok: { status: 200, text: "answered 200" } }, JSON.stringify(allowed.paired));

  console.log(`browser package hand-off test: ok (${product})`);
} finally {
  site.close();
}
