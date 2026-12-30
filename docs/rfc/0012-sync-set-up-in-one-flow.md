# RFC 0012: Sync set up in one flow

Status: Decided (2026-12-16)

This RFC designs how a person sets up sync for a workspace in one guided flow: `nxs sync` offers the endpoint, opens manufakt.io's sign-in page, and ends with the local instance paired with the person's manufakt.io account and its repository space found or created and syncing, with no command beyond `nxs sync` and no text copied between screens. It also designs how an agent session in a cloud container starts a project on one page of manufakt.io (G6, criterion 7). It extends RFC 0001 ("Sync", "Pairing through the relay") and changes RFC 0011 (agent sessions) only where a session starts a project (see "A cloud session starts a project"). It follows `factory/GENESIS.md`, principle 1 (the person confirms what acts for them) and principle 7 (every guarantee names its limits), and serves goal G4, which the owner made the most important goal on 2026-12-16. Once it is decided, coding tickets can build the flow in `nxs` and in the browser package, and manufakt.io (MAN-90) can build its side against the contract in "What manufakt.io builds".

## What it solves

Setting up sync through manufakt.io takes five steps today, across two screens, with text copied between them:

1. `nxs sign-in [--stage staging]` opens the broker in the system browser (PKCE, a loopback redirect to `127.0.0.1`), keeps the refresh token in the key store, asks the backend `relayApi.accountIdentity`, and reports `account`: `created`, `kept`, `same` or `pair`. On `pair` it pairs nothing: it tells the person to run `nxs device join`, whose way through the relay is designed in RFC 0001 ("Pairing through the relay") but not built yet (NXS-386). Today `nxs device join` needs `--request` or `--answer`.
2. The person signs in to app.staging.manufakt.io in their browser, a second sign-in.
3. manufakt.io's page `/pair` opens a browser database with a fresh identity (`openPersistent`) and shows its invitation and fingerprint, as the browser package's `engine.invitation()` gives them.
4. The person copies both into `nxs member add <invitation> --role app --fingerprint <fingerprint>` on their device, which adds the browser to the repository space as a device of another account.
5. `nxs sync` pushes the membership to the relay, and the person clicks "Koppeln" on the page, which syncs the space into the browser (`engine.sync`).

The owner decided on 2026-12-15 that this must become one guided flow (NXS-510), and on 2026-12-16 made it goal G4. The owner's nine steps:

1. `nxs init` sets up the workspace.
2. `nxs sync` sets up sync when none is set up yet.
3. A menu asks for the endpoint: staging.manufakt.io (alpha and beta builds), manufakt.io (stable builds), or "your own URL", which is not supported yet, and the menu says so plainly.
4. For manufakt.io: "Press Enter to open the browser, or copy this URL". A terminal with no browser works too: the URL is printed and the flow waits.
5. manufakt.io shows which account the CLI would pair with, or offers to sign in with another account.
6. If the account has no NoCentralDB account or spaces yet, this sign-in creates them.
7. If this browser is already paired with the account, manufakt.io starts the pairing with the CLI right away, with no further click.
8. The callback to the CLI also carries what the CLI needs to pair with the account.
9. Pairing is complete and sync is set up. Consents (privacy policy, terms) are collected inside this flow, never as a hidden precondition.

What the person and the agents need from this design:

- **One command, one tab, one click.** `nxs sync` in a terminal, one sign-in on manufakt.io's page, one screen there with one confirmation, all in one tab, and nothing copied. `nxs init` is no longer a step of the flow (decided by the owner, 2026-12-23, NXS-603; see "The space, found or created").
- **One account.** `nxs` and the browser end as devices of the person's one NoCentralDB account, as RFC 0001 already designs ("Using manufakt.io's relay"), so NoCentralDB's pairing adds each to the other's spaces and no `nxs member add` is needed.
- **No weaker pairing.** The flow pairs a device only where RFC 0001 already does: after a scan, or after two typed words (NoCentralDB's owner decision NOC-607). The flow's local browser hand-off takes the place of the camera.
- **No one in the middle reaches the content.** No party between the person's devices, manufakt.io's backend, its relay and the broker included, gains access to a space's content during the sign-in or the pairing (see "Security goal and threat model").
- **Access that outlasts a working day.** A pm session that runs for weeks and is compacted again and again keeps its access without a new device code every 12 hours (see "Long-running sessions").
- **Endpoints the build is made for.** An alpha or beta build offers staging, a stable build offers prod.

Out of scope:

- **How agent sessions sign in and pair, beyond starting a project.** pm and its role sessions keep RFC 0011's device code and pairing request, and read their default stage from `nexus-flow.toml` (see "Where the choice is stored"). How long their sign-in lasts is in scope (see "Long-running sessions"), and so is a cloud session that starts a project on none of the person's computers, which pairs on one page of manufakt.io (see "A cloud session starts a project").
- **Short-lived access for role sessions that pm grants and renews through ad-hoc spaces.** That is goal G5, set by the owner on 2026-12-16 and not prioritised.
- **A relay of the team's own with a sign-in of its own.** That is a Q2 ticket. The menu's "Your own URL" takes a relay without a token, as `nxs sync --relay <url>` does (see "Which endpoints a build offers").
- **How manufakt.io signs a person in, shows accounts and stores consents.** That is manufakt.io's, in MAN-90. This RFC names what `nxs` needs from it.
- **Building it.** NXS-510 delivers this RFC and the tickets cut from it on both sides.

## The design

### The flow, in order

For a person who runs `nxs sync` in a terminal, in a checkout of the project, on a device whose sync is not set up:

1. **`nxs sync` notices that nothing is set up.** The device has no relay of its own (`nxs sync --relay`) and no sign-in to manufakt.io (`[manufaktio]` in `device.toml`). In a terminal, it starts the setup instead of failing with `validation`.
2. **The menu.** It shows the endpoints in a menu driven by the arrow keys (see "Which endpoints a build offers"). The stage `nexus-flow.toml` names is selected, or else the first one the build offers. A single offered endpoint still shows the menu, so the person sees where their data goes.
3. **The hand-off.** `nxs` listens on a loopback port and opens the connect URL (see "The connect URL") in the system browser at once. It prints one line saying so, and that `c` shows the link for a browser elsewhere (see "Without a browser on this machine"). Meanwhile it reads a connect code from the terminal.
4. **manufakt.io's page.** It keeps the fragment in the tab's `sessionStorage` and signs the person in (through central-infra's signup when they are not yet a member of manufakt.io). Then it shows one screen: the account of the broker's session, which `nxs` will get, the question "Connect nxs on `<host>`?", the button, and "Sign in with another account" beside it. The consents the account still lacks are on the same screen. When the person has no NoCentralDB account yet, the click first creates it in this browser (see "When the browser creates the account"). Then the page takes the person through the broker's authorization for `nxs` (see "Leg 1: the sign-in").
5. **The callback.** The broker redirects to `nxs`'s loopback with the authorization code. `nxs` exchanges it with its PKCE verifier, asks the backend for the account's identity, settles the account as RFC 0001 has it (`created`, `kept`, `same` or `pair`), and answers the browser with what the pairing needs (see "Leg 2: the pairing").
6. **The pairing.** Whichever of the two is a device of the person's account pairs the other through the relay, as RFC 0001's scan does: the waiting side calls `Account::wait_for_pairing`, the other `Account::pair_through_relay` with the waiting side's invitation. Nothing more is clicked, and the page stays in its one tab. When `nxs` joins, the page sends the browser to the loopback and back. When the browser joins, the page hands its invitation to the loopback in the background (see "Leg 2: the pairing"). A person new to manufakt.io always takes the first way, since the browser created their account.
7. **The space.** `nxs` records the stage, then finds the project's space in the account: the one `nexus-flow.toml` names, or else the one whose origin is the checkout's. It joins that space, or creates it and writes `nexus-flow.toml` when the account holds none (see "The space, found or created"). A copy that `nxs init` made earlier moves into the account, or merges into the account's space of the same origin, as before.
8. **The first sync.** `nxs` syncs as `nxs sync` does and prints what it set up. The browser shows the spaces it was paired into.

From then on, `nxs sync` syncs as RFC 0001 describes, and the setup does not run again until the person signs out.

### Which endpoints a build offers

The menu has three entries, in this order:

| Entry | Offered by | Stage |
| --- | --- | --- |
| staging.manufakt.io | alpha and beta builds | `staging` |
| manufakt.io | stable builds | `prod` |
| Your own URL | every build | |

Every entry is shown on every build. Up and down move the selection, Enter takes it, and Esc ends the setup as Ctrl-C does: nothing is written and no JSON is printed. An entry the build does not offer is greyed. Enter on it keeps the menu open and says why: for prod, "manufakt.io comes with stable builds. This build syncs through staging." *Not taken:* a numbered list read line by line, as the first version had it, which makes the person type a digit and Enter.

**Your own URL.** The person may host a relay of their own, so the choice of target stays in the menu (decided by the owner, 2026-12-23, NXS-603). Enter on "Your own URL" asks for the relay's URL on the next line and goes on as `nxs sync --relay <url>` does: a relay without a token, no sign-in, no leg 1 or leg 2, and the device's own account, as RFC 0001 has it for a relay of the team's own. Then the setup finds or creates the space as "The space, found or created" says, among the spaces the device's own account holds. A relay with a sign-in of its own stays a Q2 ticket.

The menu needs a terminal that `nxs` reads key by key: stdin and stdout are terminals. Without one, `nxs` shows no menu, and `nxs sync --stage <stage>` is the way in (see "The output").

A build's ring comes from its own version, as `nxs self-update` already reads it (`self_update::version`): a version with `-alpha.N` or `-beta.N` is the alpha or beta ring, a version without a pre-release is stable. A build from source carries the workspace version without a pre-release, so the version alone would count it as stable. The release workflows therefore set a mark at build time, and a build without that mark, one built from source, offers both stages. Every released build keeps to its ring (decided by the owner (NXS-531, 2026-12-16)).

`nxs sync --stage <stage>` skips the menu and takes the stage directly, for tests and for a person who knows it. On a released build, a stage outside the build's ring is refused with `validation`, which names the stages the build offers. `nxs sign-in --stage` follows the same rule. The default of `--stage` on `nxs sign-in` changes from `prod` to the build's ring: `staging` on an alpha or beta build, `prod` on a stable one. *Not taken:* offering every stage on every build, which lets a stable build reach a staging relay whose data manufakt.io may reset; hiding the endpoints a build does not offer, which leaves a person on a beta wondering where prod went.

### Where the choice is stored

The choice is the machine's, as RFC 0001 has it ("One relay per member database"): the device syncs every space of its one database through one relay, so two repositories on one device cannot sync through two stages. The stage stays where `nxs sign-in` writes it today, `[manufaktio] stage` in `device.toml`. A second repository on a device that is already set up finds sync set up, and `nxs sync` syncs it without a menu.

The team's choice goes into the committed `nexus-flow.toml`, as a stage name and never a URL:

```toml
[sync]
stage = "staging"    # optional; the manufakt.io stage this repository's members sign in to
```

The menu preselects only a stage: a relay URL of the team's own never goes into the file, as RFC 0001 has it, so "Your own URL" is never preselected, and the setup writes no stage when the person took it. The setup writes it when `nexus-flow.toml` names no stage yet, and never overwrites one (GENESIS.md: never overwrite a team's configuration). It is read in three places: the menu preselects it; `nxs sync` refuses with `conflict` when the device is signed in to another stage, naming both, since a device database syncs through one relay; and a session's `nxs sign-in --device` takes it as its default stage, so pm need not be told the stage. A stage is not a secret and names no private host, which is why RFC 0001 kept relay URLs out of this file and why a stage name may go in (decided by the owner (NXS-531, 2026-12-16)). *Not taken:* the stage only in `device.toml`, which leaves a second machine's menu without a default and a session guessing its stage.

A device signed in to one stage that should sync through another signs out first (`nxs sign-out`), which moves every repository on the device; the setup does not do this on its own.

### The connect URL

The setup opens, or prints for copying, a URL of manufakt.io's connect page:

```
https://app.<stage>.manufakt.io/connect#v=1&state=<state>&challenge=<code_challenge>&port=<port>&mac=<key>&client=nxs&version=<version>&host=<host>&own=<own>
```

(`https://app.manufakt.io/connect#…` for prod.) Everything after `#` is the fragment, which the browser never sends to a server, so none of it reaches manufakt.io's servers, a proxy or a log. The page reads it as soon as it loads, keeps it in the tab's `sessionStorage` for the length of the run, and removes it from the address bar and the tab's history at once (`history.replaceState`), because a person who is not signed in leaves `/connect` for the broker's sign-in and comes back without it. The page clears `sessionStorage` when the run ends, succeeded or not:

- `v`: the version of this hand-off, `1`. A page that does not know it says so and stops.
- `state`: 32 random bytes, base64url, which the broker echoes to the loopback and which ties the page's later steps to this run.
- `challenge`: the PKCE code challenge (S256) of a verifier that stays in `nxs`'s memory.
- `port`: the loopback port `nxs` listens on. The URL printed for copying leaves it out (see "Without a browser on this machine").
- `mac`: 32 random bytes, base64url, a key that never leaves the fragment, this tab's `sessionStorage` for the length of the run, and the `nxs` process. Every message between the page and the loopback carries an HMAC-SHA256 under it (see "Leg 2: the pairing"), so a process that only sees the loopback traffic cannot write a message either side takes.
- `client`, `version`, `host`: what the page shows the person, `nxs`, its version and the machine's host name, as `nxs sign-in --device` builds `session_name` (RFC 0011). They are shown as `nxs` sent them and prove nothing.
- `own`: what the device's own account holds. `fresh` when the device holds no database yet, or when every space of its account is fresh (see "When the device already holds an account"), so `nxs` can join an account the browser creates and move its spaces there. `kept` when a space holds more, so the account the device holds becomes the person's. The page creates an account only on `fresh` (see "When the browser creates the account"). Like `client`, it proves nothing. A wrong value costs the run and no key: `nxs` checks the spaces again before it moves them, and stops with `conflict` when one is not fresh.

The page needs nothing else from `nxs` before the person confirms. `sessionStorage` belongs to the one tab and to manufakt.io's origin: no other tab, no other site and no server reads it, and a tab that is closed takes it along. What runs in that tab under manufakt.io's origin reads it, as it reads the fragment.

### Leg 1: the sign-in

The page signs the person in to manufakt.io as it signs in its own browsers. Then it shows one screen: the account, "Connect nxs on `<host>`?", the button, "Sign in with another account" beside it, and the consents the account still lacks. There is no separate step to choose the account. Consents are part of this screen and never a precondition the person meets later as an error. *Not taken:* an account step before the confirmation, as the first version had it, which costs a click and shows nothing the one screen does not. Three requirements on this step:

- **The account shown is the one `nxs` gets.** The web app's own sign-in and `nxs`'s authorization as `manufaktio-desktop` are two authorizations at the broker, and the broker issues `nxs`'s code for whoever its session holds. So the page shows the account of the broker's session, and switching the account on `/connect` switches the broker's session (central-infra's CEN-95), never only the web app's. Otherwise `nxs` could end up in another account than the page showed.
- **A person who is not yet a member signs up inside the flow.** The broker grants `manufaktio-desktop` the scope `app:api` only to a member of manufakt.io (`manufaktio:member`), which central-infra's signup sets (`/signup/release`). Without it, leg 1 ends in the broker's refusal. So `/connect` sends a person who is not yet a member through the signup and comes back to the run.
- **Who collects the consents.** central-infra's signup collects the privacy policy and the terms today, and the broker's consent screen collects the consent to `offline_access`, which `nxs` needs for its refresh token (RFC 0001: without `prompt=consent` the broker grants no `offline_access`). Both are steps of the flow; manufakt.io shows nothing the person must have accepted elsewhere first.

After the confirmation, the page sends the browser to the broker's authorization endpoint with `nxs`'s values: `client_id=manufaktio-desktop`, `redirect_uri=http://127.0.0.1:<port>/callback`, `code_challenge` and `code_challenge_method=S256` from the fragment, `state` from the fragment, the scopes and `resource` RFC 0001 names, and `prompt=consent`. The broker already holds the person's session, so it shows at most its consent and redirects to the loopback with `code` and `state`. These are the values `nxs sign-in` sends today; only who opens the authorization URL changes, so the broker's client `manufaktio-desktop` needs no change for this leg.

`nxs` takes the callback only when its `state` is the run's, exchanges the code at the token endpoint with its verifier, keeps the refresh token in the key store, and asks `relayApi.accountIdentity`, as `nxs sign-in` does. The callback carries only `code` and `state`, as OAuth defines them. A code read off the loopback by anyone else is worth nothing without the verifier, which never left the process.

Then `nxs` settles the account as RFC 0001 has it ("Using manufakt.io's relay"):

- **Unknown** (`{known: false}`), which means the page created no account (see "When the browser creates the account"): the account the device holds becomes the person's (`kept`), or `nxs` creates one (`created`). `nxs` then asks `relayApi.admission` for its identity at once, rather than at the first sync, so the backend records the identity before the page checks it in leg 2.
- **Known, and the device's own:** `same`.
- **Known, and another:** `pair`. The device joins the person's account (see "When the device already holds an account" for a device that holds one of its own).
- **Not readable:** nothing is created or recorded, as today; the setup ends with `io` and says to run `nxs sync` again.

### When the browser creates the account

A person new to manufakt.io has no NoCentralDB account yet: `relayApi.accountIdentity` answers the page `{known: false}`. When the connect URL says `own=fresh`, the page creates the account in the browser before it sends the browser to the broker. On the person's click on the one screen, it:

1. opens the browser's device database (`openPersistent`), which creates the account and nothing else: no repository space and no coordination space. NoCentralDB creates the account's account space later, when the database first pairs another device (NXS-579);
2. records the account's identity with manufakt.io's backend, as every first device does (`relayApi.admission`), and syncs once, so the relay serves the account's pairing mailbox (NXS-536);
3. goes on to the broker as above.

The browser is then the account's first device. After the callback, the backend names that account, which `nxs` does not hold, so `nxs` settles on `pair` and joins it (`join=nxs`). That way needs no second tab and no further click in any browser, because the page holds no wait while it navigates and sends no request to the loopback (see "Leg 2: the pairing"). A repository space that `nxs init` created earlier moves into the account when `nxs` joins (see "When the device already holds an account"); without one, `nxs` joins with its first database and then creates the space in the account (see "The space, found or created").

The page creates no account when the connect URL says `own=kept`, and none when it cannot open a persistent database (`storage-unavailable`, as in a private window). Then the account `nxs` holds becomes the person's (`kept`, `created`), and the browser joins (`join=browser`).

The account's recovery code is shown by manufakt.io after the run, as for an account manufakt.io creates today, and not on the one screen. By then the account has a second device, `nxs`. *Not taken:* the code on the one screen, which adds a step before anything is set up.

*Not taken:* the account `nxs` holds becoming the person's whenever it holds one, as the first version had it. Then the browser joins on every first machine, and its invitation has to reach `nxs` while its wait runs.

### Leg 2: the pairing

The loopback does not answer the callback with a page of its own. It answers with a redirect (303) back to the connect page, carrying in the fragment what the page needs for the pairing, and an HMAC over it under `mac`:

```
https://app.<stage>.manufakt.io/connect#v=1&dir=to-page&state=<state>&step=pair&identity=<account identity>&join=<who>&invitation=<invitation>&sig=<hmac>
```

`identity` is the person's account identity, 64 lowercase hex digits, the one the backend now knows. The page checks it against its own `relayApi.accountIdentity` before it pairs anything, and stops when they differ. `join` says which side joins:

| `nxs` settled | The browser is a device of the account | `join` | Who waits | Who pairs |
| --- | --- | --- | --- | --- |
| `created`, `kept` | no | `browser` | the browser | `nxs` |
| `same` | no | `browser` | the browser | `nxs` |
| `same` | yes | `none` | nobody | nobody |
| `pair` | yes | `nxs` | `nxs` | the browser |
| `pair` | no | `both` | `nxs`, then the browser | another device, then `nxs` |

`nxs` does not know whether the browser is a device of the account; it sends `join=nxs` or `join=browser` from its own side, and the page turns `browser` into `none` when it already is one, and `nxs` into `both` when it is not. After the browser created the account, `nxs` settles on `pair` with a browser that is a device: `join=nxs`.

**The browser joins** (`join=browser`). The page opens a database for pairing in the browser, reads its invitation, and starts waiting for an answer from the account (`wait_for_pairing(identity)`). The wait lives only in the page: the SDK holds its handle in memory, and a second wait on the same database is refused until the first lapses. So the page never navigates away while it waits. Once the wait runs, the page hands its invitation to the loopback in the background, with no click and no new tab. It sends `POST http://127.0.0.1:<port>/pair` with `fetch`, `credentials: "omit"` and `targetAddressSpace: "loopback"`. The body is the signed message `v=1&dir=to-nxs&state=<state>&invitation=<browser invitation>&sig=<hmac>`, sent as `text/plain;charset=UTF-8` (see "The request to the loopback"). `nxs` takes it only with the run's `state` and an HMAC that holds, pairs the invitation through the relay (`pair_through_relay`), and writes the browser's `spaceMember` records with its own role in every space the browser was added to (NXS-275). NoCentralDB adds the browser as admin wherever `nxs`'s device is admin, the repository space and the coordination space included. The loopback answers the request once the pairing ended: 200 when it paired, 400 when it refused the message, 502 when the pairing failed. The page learns that the pairing completed from its wait, and then shows the spaces. The answer only lets the page stop early and point to the terminal when `nxs` refused or failed.

**The fallback: a new tab.** When the request fails, because the browser blocked it or the person denied the browser's permission, the page falls back to a hand-off in a new tab. It shows one button, "Hand over to nxs". Its click handler opens `http://127.0.0.1:<port>/pair?<the same signed message>` in a new tab (`window.open` with `noopener`), synchronously, with nothing awaited before it, since a browser opens a tab only in the click's own handler. When the browser blocks that too, the page shows the same URL as a link to click. The loopback takes the message from the query as it takes it from the body. It answers in the new tab with a small page of its own, "Handed over to nxs. You can close this tab.", and never with `/connect`, which would open the browser's database a second time. The fallback stays, as the owner decided on 2026-12-17 (see "Decisions").

*Not taken:* a wait that survives a reload or a navigation, which would let the page hand over by a navigation in its own tab in every browser. It does not exist, and NoCentralDB says it needs a new key on the device and an owner decision there (2026-12-17). NoCentralDB's alternative, a page that replaces its wait after it comes back, does not serve this flow: `nxs` pairs the invitation it was handed and seals its answer to that wait, so a new wait never receives it.

**`nxs` joins** (`join=nxs`). `invitation` is the invitation of `nxs`'s new database, opened for pairing. The page, a device of the account, first sends the browser to `http://127.0.0.1:<port>/pair?v=1&dir=to-nxs&state=<state>&account=<identity>&sig=<hmac>`, with the identity of the account its own database holds. `nxs` takes the account to join from that message, not from the backend: it goes on only when the page's identity and the backend's agree, and otherwise stops with `conflict` and pairs nothing. It then waits for an answer from that account (`wait_for_pairing(identity)`) and redirects the browser to the page with `#v=1&dir=to-page&state=<state>&step=go&sig=<hmac>`, and the page, which held no wait and lost nothing by navigating, opens its database again and pairs the invitation through the relay (`pair_through_relay`) with no further click (the owner's step 7): the person confirmed once, in leg 1. So the account `nxs` joins is the one a device of the person already holds, and the answer is taken only from that account. NoCentralDB adds `nxs`'s device as admin wherever the browser is admin, and `nxs` writes its own role records there, copying the role another device of the account holds in each space, as RFC 0001 has it for a device an app paired by scan (NXS-451).

**Neither is a device yet** (`join=both`). Neither side can pair the other. `nxs` asks the account as RFC 0001's "Signing in on a new machine" does without a scan: it posts a request to the account's pairing mailbox and shows the request's fingerprint and its 32 words, the line "Your account already has devices. On one of them, run nxs member requests and type the two words it asks for.", and when the request lapses; `nxs member requests` or manufakt.io's requests page on another device answers it with two typed words. A QR code in the terminal for a phone app of the account to scan comes beside the words once such an app exists (NXS-386); until then the words are the only way (decided by pm, NXS-573). The page says "Confirm this computer on one of your devices", opens its own database for pairing, waits, and hands its invitation to the loopback in the background as for `join=browser`, with the same fallback. `nxs` keeps that request open until its own pairing completes, then pairs the browser as above, and only then answers it. When its own request lapses, is declined, or the person stops it with Ctrl-C, `nxs` answers the page with 502, pairs the browser into nothing, and ends with the pairing's code (`pairing_expired`, `pairing_declined`); a relay that holds no pairing mailbox for the account ends it with `not_found`. This is the case the owner's step 7 does not cover.

**The request to the loopback.** The page's origin, `https://app.<stage>.manufakt.io`, is public and secure. `http://127.0.0.1:<port>` is another origin, on the loopback. Three sets of rules apply to the page's `fetch` (sources as of 2026-12-17, listed below):

- **Mixed content.** `127.0.0.0/8` is a potentially trustworthy origin [1], so Chrome and Firefox do not treat an `http://127.0.0.1` request from an `https` page as mixed content [2, 3]. The page uses the IP literal and never `localhost`, so the browser knows the target is the loopback before any name lookup [4]. WebKit does not treat the loopback as trustworthy yet: its bugs 171934 and 218980 are open [5, 6]. So Safari blocks the request as mixed content, as far as the sources show [7]. Safari 26.4 knows `targetAddressSpace: "loopback"` [8], but no source says that this lifts the block. NXS-564 tests it.
- **CORS.** A `POST` with `Content-Type: text/plain` and no other header is a simple request, which the browser sends without a preflight [9]. The loopback answers it with `Access-Control-Allow-Origin` set to the stage's origin exactly, and `Vary: Origin`. Without that header the page cannot read the answer. Should a browser send a preflight (`OPTIONS /pair`), the loopback answers 204 with the same origin, `Access-Control-Allow-Methods: POST` and `Access-Control-Allow-Headers: Content-Type`. It sends no `Access-Control-Allow-Credentials`, and the page sends no cookie. A simple request reaches the loopback before CORS is checked, so the loopback relies on the HMAC, never on a request's arrival.
- **Local network access.** Chrome dropped Private Network Access and its preflight header `Access-Control-Allow-Private-Network` [10, 11]. Since Chrome 142, a public page's request to the loopback waits for the person's permission: a prompt of the browser's own, granted once per site. A denied request fails with a `TypeError` [4, 11, 12]. Since Chrome 145 the permission is `loopback-network`, which the site settings show as "Apps on device" [13]. Arc and Edge follow Chromium. Firefox has the same kind of prompt, for "apps and services on your device", for every user from Firefox 151 [14]. Neither browser gates a top-level navigation or `window.open` [15]. So leg 1's redirect, the same-tab navigation of `join=nxs` and the fallback's tab need no permission. Where the browser knows the permission, the page reads it first (`navigator.permissions.query({name: "loopback-network"})`). When it is denied, the page takes the fallback at once and says where the person can allow it again.

So in Chrome and Firefox, `join=browser` takes the browser's own prompt, once per site, in place of the page's second tab. In Safari it takes the fallback, as far as the sources show. The owner chose this on 2026-12-17 (see "Decisions").

Sources: [1] W3C Secure Contexts, "Is origin potentially trustworthy?", https://w3c.github.io/webappsec-secure-contexts/; [2] MDN, Mixed content, https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Mixed_content; [3] Mozilla bug 903966, https://bugzilla.mozilla.org/show_bug.cgi?id=903966; [4] Chrome, "Local network access", https://developer.chrome.com/blog/local-network-access; [5] WebKit bug 171934, https://bugs.webkit.org/show_bug.cgi?id=171934; [6] WebKit bug 218980, https://bugs.webkit.org/show_bug.cgi?id=218980; [7] Apple Developer Forums thread 727831, https://developer.apple.com/forums/thread/727831; [8] WebKit, "WebKit features for Safari 26.4", https://webkit.org/blog/17862/webkit-features-for-safari-26-4/; [9] WHATWG Fetch, "CORS-safelisted request-header", https://fetch.spec.whatwg.org/#cors-safelisted-request-header; [10] WICG Local Network Access, https://wicg.github.io/local-network-access/; [11] Chrome, the local network access guide, https://developer.chrome.com/docs/modern-web-guidance/guides/security/local-network-access; [12] Chrome Enterprise release notes, https://chromeenterprise.google/intl/en_us/resources/release-notes/?ver=156; [13] blink-dev, Intent to Ship of the split permissions, https://www.mail-archive.com/blink-dev@chromium.org/msg15532.html; [14] Firefox 151 release notes, https://www.firefox.com/en-US/firefox/151.0/releasenotes/; [15] blink-dev, main-frame navigations out of scope, https://www.mail-archive.com/blink-dev@chromium.org/msg14550.html.

**Why the invitations travel through the browser and the loopback.** An invitation is not secret, but which invitation a device pairs is what NOC-607 protects: without a scan, a device cannot tell the person's request from one posted by someone who knows the account's identity, the relay's operator included. Here an invitation passes only between the `nxs` process and the browser on the same machine, through a navigation, a fragment, or a request from the page the person opened, none of which reaches a server, and never through manufakt.io's backend or the relay. That is what a camera does in the scan. The answer that comes back through the relay is sealed to the new device's keys (`pair_through_relay`), and the certificate in it names the new device's member key, so an answer read on the way pairs no other device. *Not taken:* passing the invitations through manufakt.io's backend, keyed by the run, which would let the operator choose the invitation a device pairs; a pairing request in the account's mailbox accepted without typed words, which NOC-607 rules out.

**What binds the run.** Each step of leg 2 is accepted only with the run's `state` and an HMAC under `mac`, a key that exists only in the URL `nxs` handed the browser, in that tab's `sessionStorage` for the length of the run, and in `nxs`'s memory. The page never sends `mac` anywhere, and the loopback never receives it. The request the page sends the loopback carries only the message the page signed, and no cookie. The loopback checks it as it checks a navigation: the HMAC first, before it reads any value, and 400 with nothing changed when it does not hold. It also refuses, with 400, a request whose `Host` is not `127.0.0.1:<port>`, and a `POST` whose `Origin` is not the stage's. The fallback's tab is opened with `noopener`, so nothing passes between it and the page.

**What the fetch changes.** Before, the loopback answered navigations only: the browser's own requests, whose answers no page read. Now it also answers a request that a page makes, and that page reads the answer. Three things follow, and none gives anyone in the middle a key, an invitation they could swap, or a pairing:

- **Any site can send a request to the loopback, as it could navigate there before.** Without `mac` it cannot write a message the loopback takes. CORS lets only the stage's origin read an answer, and the answer holds nothing secret: a status and a line of text. A site whose name resolves to `127.0.0.1` fails the `Host` check.
- **The page reads an answer that is not signed.** It uses the answer only to stop waiting early. Whether the browser was paired it learns from its wait, whose answer comes from the account, sealed to the browser's keys. A process that answered in the loopback's place could only make the page give up, which it could do before by not answering.
- **The invitation stays on the machine.** The request goes from the tab to `127.0.0.1`, as the navigation did, and never through a server, a proxy or the relay. A process that sees the loopback sees a public invitation it cannot replace, since the message is signed. The loopback keeps listening until the run ends, as `nxs sign-in` does for a callback whose state is not its own.

**The signed messages.** Leg 2 has four messages, each signed the same way:

| Message | Direction | Carried in | Parameters, in this order |
| --- | --- | --- | --- |
| The answer to the callback | loopback to page | the fragment of the 303 to `/connect` | `v`, `dir=to-page`, `state`, `step=pair`, `identity`, `join`, `invitation` (only with `join=nxs`), `sig` |
| The browser's invitation | page to loopback | the body of a `POST` to `/pair`, or the query of `/pair` in the fallback's tab | `v`, `dir=to-nxs`, `state`, `invitation`, `sig` |
| The page's account | page to loopback | the query of `/pair` | `v`, `dir=to-nxs`, `state`, `account`, `sig` |
| Go | loopback to page | the fragment of the 303 to `/connect` | `v`, `dir=to-page`, `state`, `step=go`, `sig` |

- **The key** is the 32 bytes that `mac` in the connect URL's fragment gives, base64url-decoded.
- **The form.** Every message carries `v=1` as its first parameter and `dir` as its second, `to-page` for a fragment the loopback sends to the page and `to-nxs` for a body or a query the page sends to the loopback; the other parameters follow in the order the table lists them, and `sig` is always last. Each value is percent-encoded as a URL requires before the message is signed, so the text signed is the text sent.
- **The signed input** is the ASCII text `nexus-flow-connect-v1` and a line feed (`"nexus-flow-connect-v1\n"`), followed by the exact UTF-8 text of the fragment, the query string or the body up to, and not including, `&sig=`.
- **The signature** is `sig`: HMAC-SHA256 under the key over the signed input, base64url without padding.
- **The receiver** recomputes the HMAC over the text it received, before it decodes any value, and compares it with `sig` in constant time. It refuses a message whose `sig` does not hold, whose `v` is not `1`, whose `dir` is not the one it receives, or whose `state` is not the run's. The loopback answers a refused message with 400, the page shows that the run cannot go on; a refusal changes nothing on either side.

The connect URL itself is not signed: it is how the key reaches the page. The broker's redirect to `/callback` is OAuth's, with `code` and `state` only, and is checked by its `state` and the PKCE verifier (see "Leg 1: the sign-in").

### Without a browser on this machine

When the browser runs on another machine, as on a server reached by SSH, the loopback is out of reach. The person presses `c` and copies the link that `nxs` shows; `nxs` shows it on its own when it could not open a browser. That URL carries no `port`, and the page then runs the same two legs without the loopback:

- **Leg 1, pasted back.** The broker redirects to manufakt.io's page `https://app.<stage>.manufakt.io/connect/code` instead of the loopback (a second redirect URI of `manufaktio-desktop`, which central-infra registers), with the code in the fragment (`response_mode=fragment`). The page shows "Paste this code into the terminal" with the code and the run's state, as one string: `nxs1.<state>.<code>`, with `state` and `code` as the broker returned them. `state` is base64url and holds no dot, so `nxs` splits the string at its first two dots and takes everything after the second as the code. `nxs`, which reads the terminal while it waits, takes it only when the prefix is `nxs1` and the state is its own, and exchanges the code with its verifier as above. A code pasted into another terminal is worth nothing without that terminal's verifier.
- **Leg 2, with two typed words.** No local channel carries an invitation, so the pairing falls back to RFC 0001's way without a camera. When `nxs` joins, it posts a request to the account's mailbox, shows its 32 words, and the person accepts it on the page by typing the two words it asks for. When the browser joins, the page posts the request and shows its words, and `nxs` asks for the two words in the same terminal, as `nxs member requests` does. `join=both` works as above, with the words in place of the scan.

**What the flow in one tab changes on this path.** Only the screen the person confirms on, and who holds a new account:

- **The link.** `nxs` shows it on `c`, or on its own when it could not open a browser, in place of "Press Enter to open the browser, or copy this URL". Its form is the same: no `port`, and now `own`.
- **The page.** The one screen of "Leg 1: the sign-in" (the account, the confirmation, another account beside it, the consents), then the broker and `/connect/code` as before. The pasted string `nxs1.<state>.<code>` is unchanged (NXS-537).
- **A person new to manufakt.io.** On `own=fresh` the page creates the account in the browser, as on the same machine ("When the browser creates the account"). `nxs` then joins it with two typed words: `nxs` posts the request and shows its words, and the person types on the page the two words it asks for. Before, the account `nxs` held became the person's, and the page posted the request. The repository space then moves into the account ("When the device already holds an account").
- **Nothing else.** No request to the loopback, no fallback tab and no prompt of the browser. The typed words stay, since no local channel carries an invitation (NOC-607). `nxs sync --stage` without a terminal fails here with `terminal_required`, since the code is pasted into the terminal.

`nxs` opens the URL with `port`; the link it shows has none. A person who copies the URL into a browser on the same machine therefore takes this path too, which costs a paste and two words but works. *Not taken:* the device authorization grant for `manufaktio-desktop`, which central-infra offers only to `nexus-flow-agent` (RFC 0001, "Signing in to manufakt.io"); it would replace the paste with a code the person types on the broker's page, and still need the words for the pairing. The path without a browser on the machine is part of G4 (decided by the owner (NXS-531, 2026-12-16)). *Not taken:* leaving it to a ticket after G4, as manufakt.io preferred for the date, which would leave a terminal without a local browser, and a browser that cannot reach the loopback, with no way through the flow.

### When the device already holds an account

A device opens its database, which creates an account on its first open, before the setup only when something made it earlier: `nxs init` (island mode, or a build before NXS-603), or another repository on the same machine. A device whose database does not exist yet opens none until leg 1 has settled the account: on `pair` it opens its first database for pairing and joins, and on an account the backend does not know it creates one (`created`), so it never leaves an empty database behind (see "The space, found or created"). A device that holds a database holds an account by the time the setup asks the backend. When the backend knows another account for the person (`pair`), RFC 0001 refuses to sync that account into manufakt.io's relay and leaves it behind only with `--leave-account` (NXS-402), and manufakt.io's relay never admits a space whose creator is another identity of the person (409 `RelayAdmissionOtherIdentity`).

It happens where `nxs init` ran before the setup, on a person's second machine and on the first one once the browser created the account (see "When the browser creates the account"), and where another repository of the machine made the database. It must not end in a refusal. So the repository space moves into the person's account when `nxs` joins it, when nobody else has seen the space (NXS-538):

- A space of the device's own account is **fresh** when the device is its only member, none of its changes has been confirmed by any relay, and it holds only what `nxs init` wrote: its kind marker, the owner's role record, the repository's origin (see "The repository's origin in the space"), and the copies `nxs init` writes (the factory's install and GENESIS's copy, RFC 0004). For now, "every space of the device's account" below is cut down to exactly one: the device's account holds only the repository space whose `nexus-flow.toml` `nxs` runs in, since that is the one file it can rewrite; any other space makes the account `kept` (decided by pm, NXS-538).
- When every space of the device's account is fresh, the setup pairs into the person's account in a new database `device-<n>/` beside the old one (as `--leave-account` does). It creates each repository space again under the person's account, in the same way `nxs init` does, and writes the new space id into `nexus-flow.toml` in place of the old one. NoCentralDB adds the account's other devices, the browser included, to the new space as admins, as it does for every space a device of the account creates (NOC-979, in the pinned `nocentraldb` 0.6.0-beta.3). `nxs` writes their `spaceMember` records with its own role (NXS-275). The terminal says "Space `<name>` moved into your account" and that `nexus-flow.toml` is to be committed. The old database stays on the device, untouched, as NXS-402 has it. Only a space the device's account holds is created again: an account that holds no space counts as fresh, so that it may join, but has nothing to move, and a `nexus-flow.toml` that names a space the device never held, as where `nxs init` ran in a clone of the project, keeps its id (NXS-670).
- `nxs` tells the page in the connect URL whether its spaces are fresh (`own`), so a browser creates an account only where the move will succeed. When any space is not fresh and the person's account exists all the same, the setup stops before leg 2 with `conflict`, says which spaces would stay behind and how many changes they hold, and names `nxs sync --leave-account`, which runs the setup and pairs beside them as `nxs device join --leave-account` does. Nothing leaves the person's sight without their choice (NXS-402). A copy whose origin may match a space of the account pairs first and is merged into that space instead, and the terminal reports what it copied (see "When a second copy of the project merges"); a fresh space whose origin matches one is not created again.

A `nexus-flow.toml` that is already committed with the old id must be committed again. The re-homed id differs, so a teammate who pulls the old one first meets a space they cannot reach; that is why only a space the device alone has seen is re-homed (decided by the owner (NXS-531, 2026-12-16)). *Not taken:* `nxs init` running the sync setup before it creates the space, which changes the owner's order and puts the network into `nxs init`; refusing with `conflict` as RFC 0001 does today, which ends the one flow on every second machine.

### The space, found or created

`nxs init` folds into `nxs sync` (decided by the owner, 2026-12-23, NXS-603). Before it is paired, `nxs` cannot know whether the project already has a space in the person's account. Once paired, it is a device of the account and can look: by the space `nexus-flow.toml` names, and else by the repository's origin (see "The repository's origin in the space"). So the person runs `nxs sync` alone, and `nxs` joins the project's space or creates it.

**When it runs.** At the end of the setup, after leg 2, or after "Your own URL" took a relay of the team's own. One exception: when the device already holds the person's account (`created`, `kept` or `same`) and the checkout's `nexus-flow.toml` names no space, the step runs before leg 2. The new account holds nothing yet from which the relay could serve the browser's wait, so the browser would never be paired. The device is already in the account, so it finds or creates the same space, and the browser joins it as admin when it pairs. The person sees "Created the space …" before "Your browser is a device of your account" (decided by the owner, 2026-12-23, NXS-612). And on every later `nxs sync` in a checkout whose `nexus-flow.toml` names no space, such as a second repository on a machine whose sync is set up: that sync runs no setup and goes straight to this step.

**Which space.** In this order:

1. **The space `nexus-flow.toml` names**, when the device holds it. This is a checkout of a project that already syncs, and nothing changes.
2. **When the file names none**, the account's spaces are synced until they count as caught up, as "The order of the setup" has it (2 seconds with no new space, until NoCentralDB signals a complete list, NOC-1023). The candidates are the repository spaces whose origin has the checkout's key, that the person's account created, and where the device's role record reads `owner` or `developer`: the same rule as the merge's candidates ("Which space it merges into"). With one, `nxs` joins it. With two or more, it shows the merge's menu and joins the one the person takes; without a terminal it stops with `terminal_required`. With none, it creates the space.

A space of the checkout's origin that another account created, a teammate's that the person's account is a member of, is not a candidate. `nxs` then creates nothing and stops with `conflict`: it names the space, and says that a checkout of a shared project gets `nexus-flow.toml` from the teammate who committed it. A file that names a space the device does not hold is handled as before: the merge that stopped carries on, or the setup's other rules apply. Once the device is in the person's account, paired or holding it, the account's spaces are synced until they count as caught up; when the account holds the named space, the device syncs it. When it does not, `nxs` stops with `conflict`, keeps the space id `nexus-flow.toml` names, says that this account does not hold the project's space, and names the ways on: signing in with the account that holds it, or asking for the space to be shared with the person's account (NXS-670).

**Joining.** `nxs` writes `nexus-flow.toml` naming the space, with `[sync] stage` and `[sync] account` as the setup writes them (NXS-588), and says to commit it. What `nxs init` would have written comes from the space: the kind marker and the origin are there, the device's role record was written when it was paired (NXS-451, NXS-552), and GENESIS reaches `factory/GENESIS.md` through the copy every sync runs (RFC 0004). The files `nxs init` writes outside the space, the factory's install (RFC 0006) and the `nxs prime` line in `AGENTS.md` and `@AGENTS.md` in `CLAUDE.md`, are written by the same steps as `nxs init` runs them, which leave a file that already holds them as it is.

**Creating.** `nxs` creates the repository space as `nxs init` does today, but at once in the person's account, so it is never re-homed: the kind marker, the origin of the checkout, the device's `owner` role record and the records of the account's other devices (NXS-552), GENESIS's create, the factory's install and the two lines. Then it writes `nexus-flow.toml` as above. A checkout without an origin gets a space without one: nothing can find it by origin, so a second computer reaches it only through the committed `nexus-flow.toml`, and the terminal says so on the line that reports the space.

**What the terminal shows.** One line, after "This machine is a device of your account": `✓ Joined your account's space <org>/<repo>`, or `✓ Created the space <org>/<repo> in your account`, each followed by `nexus-flow.toml names it: commit it`. A space without an origin is shown by the first eight characters of its id.

**Why it is as safe as `nxs init` was.** Joining adds no member and no key: the device is already in the space, as NoCentralDB adds an account's devices to every space a device of the account created (NOC-979). The origin only narrows the candidates to spaces the person's own account created and the device may write, as for the merge. Creating writes what `nxs init` wrote, under the account the device already joined.

**What becomes of `nxs init`.** It is no longer a step of the flow. It stays, unchanged, for island mode and for a person who wants the space before any network: it creates the space in the device's own account, as RFC 0001 has it, and a later setup moves or merges that copy as "When the device already holds an account" and "When a second copy of the project merges" have it. Commands that need a repository space in a checkout whose `nexus-flow.toml` names none say to run `nxs sync`, or `nxs init` to work without a relay. Island mode is otherwise unchanged: `nxs sync` without a terminal and without `--stage` still fails with `validation`. It stays as a command (decided by the owner, 2026-12-23, see "Decisions").

*Not taken:* `nxs sync` creating the space before it pairs, as `nxs init` did, which brings back the re-home and the merge on every second machine; looking the space up through manufakt.io's backend before pairing, which would let the backend choose the space a device works in.

### The repository's origin in the space

A project has one space per account, and the space records the git origin of its repository (NXS-553, goal G6). Two readers need it. manufakt.io names a board `<org>/<repo>` from it, so a space needs no name of its own for the board (the owner, 2026-12-17). And a second computer on which `nxs init` already ran finds the account's existing space of the same project by it when it pairs, so the two copies merge (G6, criterion 5; NXS-554). The origin is a label: holding it, or writing a false one, grants nothing, and nothing decides access by it. The merge only looks it up among the spaces the account already holds.

**Which remote.** The remote named `origin`, as `git remote get-url origin` resolves it in the repository's root, git's `url.<base>.insteadOf` rewrites included: the remote `git clone` names, and the one `nxs space create-coordination` already reads for a repository's name (RFC 0009). A repository with several remotes records `origin` alone, and one without a remote of that name records no origin. *Not taken:* the only remote when there is no `origin` (a guess that changes the day a second remote is added); `upstream` before `origin` (in a fork's checkout, `origin` is the fork, but a project's devices then disagree on which remote counts, and the first device decides anyway, see "Who writes it").

**The parts.** The URL is cut into three parts, each a string, and only the parts are stored, never the URL: an https URL can carry a token as its user (`https://user:token@host/…`), and the space would sync it to every member.

| Part | What it holds |
| --- | --- |
| `host` | The host, in lower case, without a scheme, user or port |
| `org` | Every path segment but the last, joined by `/`: `nxsflow` on GitHub, `group/subgroup` for a GitLab subgroup |
| `repo` | The last path segment, without a trailing `.git` |

The cut, in order:

1. Drop the scheme (`https://`, `http://`, `ssh://`, `git://`, `git+ssh://`), and the user and password, which is everything up to an `@` before the first `/`.
2. With a scheme, a `:` before the first `/` starts a port, which is dropped (`ssh://git@host:2222/org/repo`). Without a scheme, the URL is in git's scp form (`[user@]host:path`), which has no port: the first `:` ends the host, whatever digits follow (`host:1234/repo` is the org `1234`).
3. Drop trailing `/`, then one trailing `.git`, from the path.
4. Lower-case the host. `org` and `repo` keep their case as written, so the board shows `NxsFlow/Nexus-Flow` where the remote says so.
5. The path must have at least two segments, and no segment may be empty, `.` or `..`. Otherwise, and for a URL without a host, such as a local path or `file://`, there is no origin.

**When two origins are the same.** Two origins are the same repository when their key is equal: `<host>/<org>/<repo>`, all in lower case. So the ssh form, the https form with and without `.git`, a trailing `/`, a port, a user and the case of host or path all compare equal:

| Remote | host | org | repo | Key |
| --- | --- | --- | --- | --- |
| `git@github.com:nxsflow/nexus-flow.git` | `github.com` | `nxsflow` | `nexus-flow` | `github.com/nxsflow/nexus-flow` |
| `https://github.com/nxsflow/nexus-flow` | `github.com` | `nxsflow` | `nexus-flow` | the same |
| `https://GitHub.com/NxsFlow/Nexus-Flow.git/` | `github.com` | `NxsFlow` | `Nexus-Flow` | the same |
| `ssh://git@github.com:22/nxsflow/nexus-flow.git` | `github.com` | `nxsflow` | `nexus-flow` | the same |
| `git@gitlab.com:group/sub/project.git` | `gitlab.com` | `group/sub` | `project` | `gitlab.com/group/sub/project` |
| `/srv/git/project.git`, `file:///srv/git/project.git` | | | | no origin |

The path is compared without case because GitHub, GitLab and Bitbucket find a repository whatever the case of its owner and name. The key is computed by every reader from the parts and is not stored. Hosts that write one repository in two different paths are not recognised as one: Azure DevOps (`dev.azure.com/org/project/_git/repo` and `ssh.dev.azure.com:v3/org/project/repo`), and an ssh host alias from `~/.ssh/config` (`git@github-work:org/repo`, whose host is `github-work`). *Not taken:* rules per forge, which grow with every forge and still miss a self-hosted one; keeping the path's case in the key, which would split one GitHub repository into two projects by how it was cloned.

**Where it is stored.** In a collection of the frame, `spaceOrigin`, in the repository space only; the storage crate refuses it in any other space with `not_a_repository_space` (RFC 0001, "The model"):

| Field | Type | Meaning |
| --- | --- | --- |
| `host` | `nc.string()` | As above |
| `org` | `nc.string()` | As above |
| `repo` | `nc.string()` | As above |
| `author` | `nc.string()` | The member id of the member that wrote it: RFC 0001's author stop-gap |
| `createdAt` | `nc.string()` | When it was written, in UTC |

One index, `spaceOrigin.byCreatedAt` (`createdAt`, then the object id, `scope: "space"`), finds it. A space's origin is the object created first, ties broken by the smaller object id, as for GENESIS's copy (RFC 0004): two devices whose first writes crossed leave two objects, and only the first is read. An object with a part that is empty or missing reads as no origin. *Not taken:* fields on the kind marker, which is written once when the space is created, so an existing space could never get them; the repository's record in the coordination space (RFC 0009), which a repository without a group does not have; `nexus-flow.toml`, which manufakt.io cannot read.

**Who writes it.** The storage crate writes it, and refuses every write of `spaceOrigin` through `Opened::write`, as for the kind marker. Only a device of the person's account writes it, at these points:

- `nxs init` writes it when it creates the repository space, `nxs sync` when it creates the space in the person's account ("The space, found or created"), and either when it re-creates the space under the person's account during the setup ("When the device already holds an account").
- The browser writes it when it creates the repository space for a cloud session that starts a project, from the repository name the person confirmed on the page ("A cloud session starts a project"). It is a device of the person's account with the `owner` role there, and it has no checkout: the name comes from the session's link.
- `nxs sync` on a device writes it into a repository space that holds none yet, so an existing space receives it on the device's next sync, as GENESIS's copy does. A space created before this change gets it that way; nothing else is needed.

It is written once and never changed: a space that holds an origin keeps it, whatever the checkout's remote says later, and no other member writes it. pm and role sessions do not write it: their checkout's `origin` can name a proxy of their environment rather than the forge. A session that starts a project names its origin in its link, and the browser writes it only once the person has seen the name and confirmed it. manufakt.io and the browser have no checkout. When the checkout has no origin, nothing is written, and a later sync tries again. *Not taken:* every device's sync correcting the record to its own checkout's origin, which lets a checkout whose `origin` is a fork rename the project for every device (for a moved repository, see "Decisions"); a write at the engine's open, which would make every read write.

`nxs init` and `nxs sync` print nothing new for it.

**What `spaces()` hands out.** Each space `spaces()` lists carries `host`, `org` and `repo`, the parts as stored, case kept. For a space without an origin, every other kind of space included, all three are `null`, never an empty string. manufakt.io shows `<org>/<repo>`, and compares two spaces by the key above.

```ts
interface HeldSpace {
  spaceId: string;
  relayUrl: string | null;
  kind: "repository" | "coordination" | "ad-hoc" | null;
  name: string | null;
  /** The repository's host, lower case, such as "github.com"; null without an origin. */
  host: string | null;
  /** Every path segment but the last, such as "nxsflow" or "group/subgroup"; null without an origin. */
  org: string | null;
  /** The repository's name, without ".git"; null without an origin. */
  repo: string | null;
  /** Tickets the database holds in this space, archived ones included, deleted ones not. Filled by findRepositorySpaces. */
  tickets?: number;
  /** ISO time of the newest ticket change the database holds after the page's sync, or null; a change to only a decision or a note does not move it. Filled by findRepositorySpaces. */
  lastChange?: string | null;
}
```

On the seam, `Engine::origin()` gives the repository space's origin as the three parts, or `None`, and `ListedSpace` carries the same for each space.

### When a second copy of the project merges

A project has one space per account (see "The repository's origin in the space"). A person who opens the project on a second computer and runs `nxs init` there before that computer is in their account gets a second space: `nxs init` found no `nexus-flow.toml` naming a space, because the first computer had not pushed it yet or the person started from another clone, and created one in the device's own account. Once tickets were made there, the space is no longer fresh, and "When the device already holds an account" stops with `conflict`. This section turns that case into a merge: the copy's tickets, notes and decisions are added to the account's existing space, and the copy works in that space from then on (G6, criterion 5; NXS-554).

**When it runs.** In the setup of `nxs sync`, on a device whose own account holds the repository space that `nexus-flow.toml` names, when the backend knows another account for the person (`pair`). That is the second computer, once it pairs with an account that already holds a space of the same origin. The merge needs every condition below; when one fails, the setup does what it does today:

- **The copy is the device's alone.** The device's own account holds exactly that one space, the one `nexus-flow.toml` names, as NXS-538 cuts "every space of the device's account" down to one, and the device is the space's only member (`SpaceStatus.only_member`). The space may have synced through a relay of the device's own (`nxs sync --relay`): nobody else is a member, so nobody else can have written to it. It holds no `migrationRun`: a move from v1 writes into one space, and RFC 0008's catch-up finds its records there.
- **The copy has an origin.** The origin its `spaceOrigin` record gives, or, when it holds none, the origin of the checkout's `origin` remote, cut as "The parts" has it. A copy without either is not merged: a fresh one moves into the account as a new space, as today, and one that holds more stops with `conflict`, as today.
- **The account holds a space of that origin that the device may write.** See "Which space it merges into".

The fresh copy is the same case with nothing to copy. When a fresh space's origin matches a space of the account, the setup no longer creates the space again under the person's account: `nexus-flow.toml` names the existing space, and nothing else changes. Otherwise one project would end with two spaces in one account, which G6 rules out.

**The order of the setup.** The setup cannot see the account's spaces before the device is in the account. So for a copy that may merge, it no longer stops before leg 2. It pairs into the person's account in a new database `device-<n>/` beside the old one, as it does for a fresh space ("When the device already holds an account"), syncs until the account's spaces are caught up, and only then looks for the space to merge into. When there is none, it stops with `conflict`, as today, and names the spaces that stay behind. The device is then paired, the old database is untouched, and `nexus-flow.toml` still names the old space, so the person loses nothing and keeps the choice NXS-402 gives them.

NoCentralDB does not yet tell a member that its list of spaces is complete, so for now the spaces count as caught up when every space the device holds is caught up and no new space has been listed for 2 seconds (decided by the owner, 2026-12-22, see "Decisions"). A space of the account that is listed only after that is handled in one of two ways. A copy with content stops with `conflict` as above. Each later `nxs sync` syncs the account's spaces again before it looks for the space to merge into, so it merges once the space is there. A fresh copy moves into the account as a new space, as "When the device already holds an account" has it, and a checkout with no space yet creates one ("The space, found or created"): nothing is lost, but the project then has two spaces in the account. This rule gives way to NoCentralDB's signal that a member's list of spaces is complete (NOC-1023), once there is one.

**Which space it merges into.** The candidates are the repository spaces the device holds once paired that meet all of these:

- Their origin has the same key as the copy's: `<host>/<org>/<repo>` in lower case.
- Their creator is the person's account. A space another account created, a teammate's, is not a candidate in this step (see "Decisions").
- The device's role record there reads `owner` or `developer`, the roles that create tickets. The device holds the role the account's other devices hold, which `nxs` copies at pairing (NXS-451), so the merge reaches no space the account could not already write.

With one candidate, the setup merges into it. With two or more, which happens where an earlier move created a second space before origins existed, it shows them in a menu driven by the arrow keys, as the endpoint menu is, each line `<org>/<repo>`, the space id's first eight characters, its number of tickets and its last change, and merges into the one the person takes. Esc ends the setup, as in the endpoint menu, with nothing moved. Without a terminal it stops with `terminal_required`. With none, see "The order of the setup".

*Not taken:* the space that the upstream branch's `nexus-flow.toml` names, which `nxs` would have to fetch, and which names nothing when the first computer never pushed it; merging into every candidate, which copies the tickets twice.

**What the person sees.** The merge runs without a question and reports what it copied afterwards (decided by the owner, 2026-12-23, NXS-603: "Rückfrage entfällt"). The terminal shows each step on one line, as "The output" has it:

```
✓ Signed in as <account>
✓ This machine is a device of your account
⠋ Merging this copy into <org>/<repo> (31 of 55)
✓ This copy merged into <org>/<repo>: 12 tickets, 3 decisions, 40 notes
  2 ticket keys are also used there; both tickets keep them.
  The copy stays on this machine as it was.
  nexus-flow.toml names the account's space: commit it
✓ In sync with wss://sync.staging.manufakt.io
```

The counts are what the merge copied (see "What moves"), and the JSON's `setup.merged` carries the same. The line on shared keys is shown only when some are shared. Without a terminal the merge runs the same way, since nothing is asked: `nxs sync --stage <stage>` merges and prints the JSON. Ctrl-C during the merge stops it as a crash would, and the next `nxs sync` carries it on (see "Nothing is lost if it stops"). The menu for two or more candidates stays, since it is a choice and not a confirmation; without a terminal it stops with `terminal_required`, and the next `nxs sync` in a terminal goes on from there. A fresh copy has nothing to copy: it shows `✓ This copy uses your account's space <org>/<repo>`.

**Why the merge is as safe without the question.** The question guarded nobody in the middle: the merge pairs nothing, adds no member and writes through the device's own member. What it decided was whether the person's own tickets go into the person's own space, which is what G6's criterion 5 asks for. Three things keep that within the person's reach: the candidates are spaces the person's own account created and the device may write ("Which space it merges into"); the copy stays on the device untouched ("What becomes of the copy"), so nothing of it is lost; and the lines and the JSON name the space and what was copied, so the person sees what happened.

**What the browser shows.** Nothing new. The connect page and leg 2 are unchanged, and `own` stays `kept` for a copy that holds more than `nxs init` wrote. The merged tickets reach the board `<org>/<repo>` once `nxs` syncs, as any change of another device does. The old space was never in the person's account, so no device of the account lists it, and `spaces()` never hands it out. manufakt.io builds nothing for the merge.

**What moves.** The merge copies the copy's objects into the account's space, through the device's own member there, as new objects:

| From the copy | Into the account's space |
| --- | --- |
| `ticketsTicket`, `ticketsNote`, `ticketsWork`, `ticketsReference` | Copied, every field as written but the ids below |
| `decisionsDecision` with its `decisionsTopic`, `decisionsSubject`, `decisionsSupersession` | Copied, except a decision whose `handle` the space already holds: a handle is the decision file's name, so it is the same decision, and the space keeps its own |
| `statusNote`, `statusItem`, `statusGoal` | Copied |
| `spaceKind`, `spaceOrigin`, `spaceMember` | Not copied: the space has its own, and the device's record there is written at pairing |
| `genesisText` | Not copied: the space has its own copy, and the first one is the one read (RFC 0004) |
| Deleted objects | Not copied |

- **Object ids.** NoCentralDB gives every copied object a new id. The merge keeps a map from each old id to the new one and writes every link of a copied object through it: `parent`, `dependsOn`, `contributesTo`, `mentions`, `replacedBy`, each note's, work link's and reference's `ticket`, and the links of decisions and daily notes. A link to an object that was not copied, because it was deleted or because its decision was already there, points to the space's own decision of that handle, or is left out. References into another space (`ticketsReference`, `request`, `elsewhere`) are copied as written: they name an object of another space, which the merge does not touch.
- **Keys.** A ticket keeps its key as written. Branch names and commit titles carry it already, and "on main" is derived from them (RFC 0002, "Ticket ids", NEX-24), so no key is renumbered. The device's record in the account's space takes the copy's tag when no current member there holds it, so the device goes on minting after its own keys. When a current member holds it, the device keeps the free tag it got at pairing. A copied key can then be the same as a key of the space, and so can one whose tag an earlier member of the space held. Such a key is two tickets with one key, which RFC 0002 already resolves: `nxs` shows both with the first characters of their object ids (`ka.42~3f9a`), and an argument naming only the key fails with `ambiguous_key`. The lines that report the merge count every copied key the space already holds. *Not taken:* renumbering the copied tickets, which breaks every branch and commit that names them; a prefix per copy, which the owner ruled out for keys (NEX-54).
- **Authors.** `createdBy`, `updatedBy`, `author` and an assignee `member:<id>` that name the device's old member are written with its new member id. It is the same device and the same person, and RFC 0002's `creator_mismatch` compares `createdBy` with the signer of the create, which is the new member. `createdAt`, `updatedAt`, `closedAt` and every other time stay as written.
- **History.** What moves is the state of each object, every note included, since notes are objects. The copy's NoCentralDB history, who signed which change before the merge, stays in the old database. `nxs ticket history` shows a merged ticket's history from its copy, then a line "merged from space `<old id>` on `<date>`" that its merge record gives (see below), as it shows a moved ticket's migration records (RFC 0008).

**What becomes of the copy.** The old database stays on the device, untouched, as NXS-402 has it for every account a device leaves behind. Nothing writes its space again: `nexus-flow.toml` names the account's space, and the device opens its new database. Nothing deletes it in this step. It is where a merge that stopped carries on from, and the only copy of the old history. A command that deletes a database a device left behind, after the person confirms, is a later ticket. *Not taken:* deleting the old database once the merge completed, which would lose the old history before the person could look at it; marking the old space as merged, which would write into a space the merge promises to leave untouched.

**Nothing is lost if it stops.** The merge is resumable, as RFC 0008's replay is:

- It is recorded in two new collections of the frame, in the repository space only:

  | Collection | Field | Type | Holds |
  | --- | --- | --- | --- |
  | `spaceMerge` | `from` | `nc.string()` | The copy's space id |
  | | `member` | `nc.string()` | The device's member id in this space |
  | | `startedAt`, `endedAt` | `nc.string()` | RFC 3339 |
  | | `state` | `nc.oneOf(["copying", "linking", "complete"])` | Where it is |
  | | `objects` | `nc.int()` | How many objects it copies |
  | `spaceMergeRecord` | `merge` | `nc.link("spaceMerge")` | The merge that wrote it |
  | | `collection` | `nc.string()` | The copied object's collection |
  | | `source` | `nc.string()` | The object's id in the copy |
  | | `target` | `nc.string()` | The new object's id, as text, since a link names one collection |

  Indexes, each `scope: "space"`: `spaceMerge.byFrom` (**`from`**, `startedAt`); `spaceMergeRecord.bySource` (**`merge`**, `source`), which rebuilds the map; `spaceMergeRecord.byTarget` (**`target`**), which `nxs ticket history` reads. The storage crate writes both and refuses them through `Opened::write`, as it does `spaceOrigin`, and refuses every write to an existing `spaceMergeRecord`.
- The first change creates the `spaceMerge` in `copying` and sets the device's tag as above. Then each object is one change, which creates the object without its links and writes its `spaceMergeRecord`, so no reader sees an object without its record. Tickets go first in key order, then notes, work links, references, decisions and daily notes. Once every object is copied, one change sets `linking`. Then each object with links is one change that writes them through the map. A set of links merges add-wins and a single link is set to the same value again, so this pass can run again from its start. One last change sets `complete` and `endedAt`. Only then does `nxs` write `nexus-flow.toml`.
- A merge that stopped, from Ctrl-C, a crash or a lost terminal, leaves `nexus-flow.toml` naming the old space, which the device's current database does not hold. The next `nxs sync` finds the `spaceMerge` of that space through `byFrom` and carries it on before it syncs anything: it rebuilds the map from `bySource`, copies what has no record yet, and runs the link pass again. Until then, every other command that opens the repository stops with `conflict` and says to run `nxs sync`.
- `nxs` runs no sync from the merge's first change until it is `complete`, so another device never sees half of it; the sync before the merge only brought the account's spaces in. A stop only delays the copy. The old database is never written, so every object a stop left uncopied is still there.

*Not taken:* one change for the whole merge, which is atomic but makes a large copy one change of unbounded size, and leaves nothing behind after a crash to say what happened; copying through a member of its own, as the move from v1 does through a migration member, which RFC 0008 needs because the v1 ops have authors who are not members, while every object here was written by this device.

**Safety.** The merge keeps G4's safety, and adds no way into a space:

- **No new member and no new key.** The device joins the account through leg 2, unchanged: one confirmation on the page, and the invitation passed only on the machine, or two typed words. The merge pairs nothing, adds no member, and writes through the device's own member, with the role the account already holds there. A space the account cannot write is never a candidate, and NoCentralDB refuses a change from a member that may not write.
- **The origin chooses nothing it may not.** The origin is a label, which anyone who can write a space can set. It only narrows the candidates, which are spaces the person's own account created and the device may write, and the terminal names the one it merged into. A teammate who writes a false origin into their own space cannot draw a copy into it, since another account's space is not a candidate.
- **Who sees the copy afterwards.** The copy's tickets become readable to every member of the account's space: the person's devices, and the sessions and agents the person added there. The terminal names the space, and the copy never leaves the person's account.
- **No one in the middle.** The merge sends nothing to manufakt.io's backend or the broker. The relay receives the account space's changes encrypted, as for any write.

**How it is proven on staging.** Mode 2 of `tests/manual/sync-another-device.sh`, `--mode merge`, runs it with the same release, run folder, direnv and summary as mode 1:

1. It clones the project, whose `nexus-flow.toml` names a space the account already syncs, keeps that file's space id, and moves the file aside, so that `nxs init` creates the copy as on a computer that started before the push.
2. It runs `nxs init` in the clone, checks that `nexus-flow.toml` now names another space, and creates two tickets in it, the second depending on the first, with a note on the first. It keeps both keys.
3. It runs `nxs sync` and tells the person their part: the menu, a browser that is already a device of the account (`join=nxs`), and the lines that report the merge, which name `<org>/<repo>` and two tickets and one note.
4. It checks that `nexus-flow.toml` names the kept space id again, which is what the JSON's `setup.merged` would show as `into`, and that `git diff` shows no other space. It does not read the JSON: asking `nxs sync` for JSON makes the terminal non-interactive, so the menu would not appear (decided by the owner, 2026-12-22, see "Decisions"). It checks that both keys resolve, that the dependency and the note survived, and that `nxs ticket next` lists the space's own tickets too.
5. It runs `nxs sync` again and checks that it prints no `setup` and that the number of tickets with the two titles is still one each, so the merge ran once.
6. It creates a ticket and syncs, as mode 1 does, and asks the person whether the first device shows both merged tickets and the new one after its `nxs sync`.

A merge that stops half way is proven in CI rather than by hand: the build's tests stop the merge after each kind of change, against an in-process relay as the setup's golden test does (NXS-466), and check that the next `nxs sync` completes it with no object copied twice.

### A cloud session starts a project

A Claude Code cloud session, with no browser, starts a project that is on none of the person's computers and couples it with the relay (G6, criterion 7, decided by the owner on 2026-12-23, NXS-603). The session stays an agent member, pm. The browser through which the person accepts becomes a device of their account, also when the account is created in that browser ("Der Browser, über den die Kopplung stattfindet, wird zum Gerät, auch dann, wenn das Konto frisch erzeugt wurde."). The browser creates the repository space, because a session creates no repository space (RFC 0011, "Out of scope"). The same page is how any pm session on manufakt.io's relay joins the person's account: criterion 7 is the case where the project has no space yet.

**The flow, in order.**

1. **The session prepares.** In its checkout, `nxs session start --role pm --pairing` opens its member database as an agent waiting to be paired (RFC 0011). The checkout needs an origin (see "Errors" below).
2. **It asks.** `nxs session request-pairing`, run in the background, asks for a device code when the session holds no sign-in yet (RFC 0011, "Signing in with a device code"), at the stage `--stage` names, else the one `nexus-flow.toml` names, else `prod`, and prints a first line with the link the person opens, `pair_url` (see "The session's link"). The session shows the link in its conversation with the person.
3. **The person opens the link** in a browser, on `https://app.<stage>.manufakt.io/connect/session`. The page signs them in, through central-infra's signup when they are not yet a member of manufakt.io, as `/connect` does.
4. **The browser becomes a device.** When the backend knows no account for the person, the page creates it in this browser on the person's click in step 5, as "When the browser creates the account" has it; this browser is the account's first device. When the account exists and this browser is not yet one of its devices, it asks to be paired by itself (see "A browser that is not yet a device asks by itself"), and the person types two words on one of their devices. A browser that is a device goes on at once.
5. **One page.** The page shows the session's code, its name, the repository (`<org>/<repo>` on `<host>`, and whether the account already holds a space of it), the role, the consents the account still lacks, and one button, "Let this session in". The click confirms the device code at the broker, with no separate broker page, and the page signs its account's identity for the session (see "The account, signed for the session").
6. **The request.** The session receives its sign-in, reads the signed identity, checks it, and posts its pairing request to that account's mailbox. The page finds the request by the session's member id from the link and challenges it. The session shows the two words at the positions the page drew, and the person types them on the page.
7. **The space and the session.** On the right words, the page creates the repository space, or takes the account's existing space of that origin, writes the origin into a space it creates, and accepts the request with that space: the session joins as an agent with the role `pm` (see "Who writes what").
8. **The person's other devices** get their role in a space the browser created, since the device that creates a space writes the records of the account's other devices (NXS-552).
9. **The session's `nxs sync`** finds the space and writes `nexus-flow.toml` (see "What the session's `nxs sync` does").

So the person acts at most these times: the sign-in, when the browser holds none; the consents, once per account; the one click; and the two typed words. A browser that is not yet a device of an existing account adds its own two words on another device, once.

**The session's link.** `nxs session request-pairing` prints it in its first line, and the session shows it only in its own conversation with the person, as it shows a device code (RFC 0011, "Showing the code"): never in a ticket, a decision, a status note or a log.

```
https://app.<stage>.manufakt.io/connect/session#v=1&code=<user_code>&member=<member id>&host=<host>&org=<org>&repo=<repo>[&space=<space id>]&role=pm&session=<session name>&key=<key>
```

Everything after `#` is the fragment, which the browser sends to no server. The page keeps it in the tab's `sessionStorage` for the run and removes it from the address bar and the tab's history, as `/connect` does:

- `v`: the version of this link, `1`.
- `code`: the device code's `user_code`, for the page to show and confirm. A session that holds a sign-in already leaves it out, and the page then confirms nothing at the broker.
- `member`: the member id of the session's database waiting to be paired, by which the page picks the session's request among the open ones (`IncomingPairing.memberId`, which NoCentralDB already has in 0.6).
- `host`, `org`, `repo`: the checkout's origin, cut as "The parts" has it, each percent-encoded.
- `space`: only when the checkout's `nexus-flow.toml` names a space; its id.
- `role`: `pm`, the one role in which an agent joins the person's account (RFC 0001, "Members"); role sessions are pm's sub-agents and pair into nothing. The page refuses any other role.
- `session`: the session name the device code request sent (RFC 0011), which the page shows as the session sent it.
- `invitation`: only on the invitation way, while NoCentralDB's NOC-1004 is missing: the session's invitation, percent-encoded (see "If NOC-1004 is late: the invitation way").
- `key`: 32 random bytes, base64url, which `nxs session request-pairing` draws and keeps in its memory only. The page uses it to sign the account's identity for the session, and sends it nowhere.

**How the browser checks the repository it shows.** The name reaches the page only in the link, from the session's conversation, never through a server, so neither manufakt.io's backend nor the relay can change it. The page cuts it again by "The parts" and refuses a link whose parts do not hold, and one whose host is `localhost` or a loopback address, which names a proxy of the session's environment and not a forge; a private address stays allowed, since a team's own forge can have one. It compares the key with the origins of the spaces the account holds and shows either "New project" or "Your project `<org>/<repo>`" with its number of tickets and its last change. It cannot check that the session's checkout really has that origin: it shows the name as the session sent it, as `/connect` shows `host`. That is enough, because the name only chooses which space of the person's own account the session joins, or which space the browser creates, and the person sees it before the two words. A space another account created is never chosen by it (see "Errors" below).

**The account, signed for the session.** The session must join the person's account and no other (NXS-575). RFC 0011 takes the account from `[sync] account` in the committed `nexus-flow.toml` and has the person check it afterwards with three words in `nxs account confirm-session`. A project on none of the person's computers has no such file. So the page tells the session which account to join, in a form only it can write:

- After the click, and once the browser is a device of the account, the page computes `sig`, HMAC-SHA256 under `key` over the text `nexus-flow-session-v1`, a line feed, and `identity=<account identity>&member=<member>&code=<user_code>`, where an absent `code` is written empty, and sends `identity` and `sig` to manufakt.io's backend under `id`, the first 16 bytes of HMAC-SHA256 under `key` over `nexus-flow-session-id-v1`. Both `sig` (all 32 bytes) and `id` are base64url without padding, as every `sig` of the connect messages.
- The backend keeps it for 15 minutes, for the person who sent it, and gives it only to a bearer of the same person who asks with that `id`.
- `nxs session request-pairing`, once signed in, asks the backend for it with its bearer until the device code or the request ends: Blocks RPC `sessionAccountApi.take({ id })`, on the same transport as `relayApi.token()`, which answers `{ identity, sig }` or 404 while nothing is stored. It recomputes `sig` over the text it received, compares in constant time, and ignores an answer that does not hold. It then takes that identity, and no other, for `request_pairing`. When `nexus-flow.toml` names an account, the two must be the same, or it ends with `forbidden` and posts nothing. The backend's own `relayApi.accountIdentity` chooses nothing.

The SDK checks the account's mailbox record against that identity and seals the request to it, and only a device of that account can answer it (RFC 0011, "pm asks"). So the session joins the account a device of the person signed for it. That is why the three words of `nxs account confirm-session` go on this path (decided by the owner, 2026-12-23, NXS-603: "accepting in the person's own browser can only pair into the person's account"): they checked afterwards that the session joined the account the person's device holds; here the session takes the account from that device before it posts anything. The backend carries the signed identity but cannot write one without `key`, which it never sees, and the relay never sees it either. A backend that withholds it only makes the session wait until `timeout`. *Not taken:* the identity from the backend, which NXS-575 rules out; the three words after the page, which check what the signed identity already fixed; the identity in 0.7's challenge, which carries only positions.

**Who writes what.**

| Who | Writes |
| --- | --- |
| The browser | The account, when it creates it in step 4. In a space it creates: the kind marker, the origin from the link, its own `owner` role record and the records of the account's other devices (NXS-552). In the space it takes or creates: the session's role record, `pm`, with `added` and `session_name` (RFC 0011). pm's ad-hoc space, when the repository has none yet, with the session as reader and its role record there, as `nxs member add --role pm` does on a device (RFC 0011, "One ad-hoc space per role"). |
| NoCentralDB, on the accept | The session's member in the spaces the page names: admin of the repository space, reader of pm's ad-hoc space. |
| The session | GENESIS from git, since pm is the one writer of it (RFC 0004); in its checkout, the factory's install, the two lines and `nexus-flow.toml`. Never the origin, as "Who writes it" has it. |
| manufakt.io's backend | The signed identity, for 15 minutes. Nothing else. |

The browser may add the session to an existing space of the account because NoCentralDB made it an admin there, as it does for every device of the account in every space a device of the account created (NOC-979).

**What the session's `nxs sync` does.** Once `nxs session request-pairing` printed `paired`, the session runs `nxs sync`. It holds exactly the repository space the page added it to, and takes it when its origin has the checkout's key, or its id is the one `nexus-flow.toml` names. It writes `nexus-flow.toml` naming the space, with `[sync] stage` and `[sync] account`, the account it joined, into a file that names none of them, and never over another value: a file that names another space or account stops it with `conflict`, as NXS-588 has it. It then runs the steps `nxs init` would: the factory's install and the two lines in its checkout, and GENESIS, which pm writes into the space from `factory/GENESIS.md`, or from the template `nxs genesis create` writes when the checkout has none (RFC 0004). Then it syncs. It prints `nxs sync`'s JSON with `setup.space` (see "The output"). nexus-flow never commits: pm commits the files as its work does, through a pull request.

**Errors.**

| Case | What happens |
| --- | --- |
| The checkout has no origin, or its host is `localhost` or a loopback address | `nxs session request-pairing` ends with `validation` before it prints a link, and says that a project started from a session needs a remote named `origin` on a forge. |
| The account holds a space of that origin that another account created, a teammate's | The page refuses before the click: it confirms no code, signs no account, creates nothing, and names the project as `<org>/<repo>` and why it stops. No request exists yet that it could decline, and no call names the account that created the space, so the session ends with `timeout` when its device code lapses (decided by the owner, 2026-12-23, see "Decisions": nothing is created). |
| The account holds its own space of that origin | The page takes it and shows "Your project". With two or more, from moves before origins existed, it lists them, each as `<org>/<repo>` with its number of tickets and its last change and never by its id, and the person takes one before typing the words. |
| `nexus-flow.toml` names a space | The page takes that space when the account created it; otherwise it creates nothing, says the account does not hold this project's space, and declines the request. |
| `nexus-flow.toml` names another account than the page signed | `nxs session request-pairing` ends with `forbidden` and posts nothing. |
| No signed identity arrives before the device code or the request ends | `timeout`. |
| Wrong words, three times | NoCentralDB declines the request; the session ends with `pairing_declined`. |
| The person leaves the page | The request lapses after 10 minutes: `pairing_expired`. |

**Why it stays as safe as RFC 0011's way.**

- **The sign-in needs the person's act.** The device code is confirmed only by the click on a page that names the session and shows its code, as the broker's page did; the same click takes the consents the account still lacks. What goes is the separate tab of the broker's page.
- **The pairing needs two typed words.** The session's request travels through the relay, so the person types two words, as NOC-607 requires. A local channel would let them go; the session's conversation is not one.
- **The session joins only the person's account,** the one a device of the person signed for it under a key that never reaches a server (see above). This takes the place of `[sync] account` and the three words of `nxs account confirm-session` on this path.
- **The request is picked by the link.** The page takes the request whose member id the link names, and the words check that it is the session's: a request posted by anyone else fails them.
- **Nothing secret travels.** `key` lives in the fragment, the tab's `sessionStorage` and the session's memory; the signed identity names an account, which the backend already knows; the request and the answer are sealed as RFC 0011 has them.
- **The link is as private as the code.** Whoever holds it and is signed in as the person could sign their account for the session; the session shows it only in its own conversation, as it shows the code, and the backend gives the signed identity only to the person who sent it.

`nxs member requests` and `nxs member add --role pm` are not needed on this path: the page finds the request by the link and takes the words, and the accept adds the session to the spaces the page names, which meets R18 (RFC 0011); see "Roles: nexus-flow's and NoCentralDB's" below. What becomes of those commands is in "What becomes of `nxs init`, `nxs sign-in` and `nxs member add`".

**Roles: nexus-flow's and NoCentralDB's.** A session joins with two kinds of role. NoCentralDB's role decides what its member may do in a space: `reader`, `writer` or `admin`. NoCentralDB keeps no role record of its own beyond that. nexus-flow's role, `pm`, is the `spaceMember` record in the space (RFC 0001, "The role record"), and it stays there: the browser writes it, as the member that adds the session. For `pm` the two map as RFC 0001 and RFC 0011 have it for `nxs member add --role pm`:

| Space | NoCentralDB role | nexus-flow role record |
| --- | --- | --- |
| The repository space | `admin` | `pm`, with `added` and `session_name` |
| pm's ad-hoc space | `reader` | `pm` |

The page names both spaces, each with its NoCentralDB role, in the accept: `accept(answers, { spaces: [{ space, role }] })` in TypeScript, `accept_agent` or `pair_agent` in Rust (NoCentralDB RFC 0010, 0019, 0009). A space without a role would be `writer`, so the page always names it. Every space named must be one the browser administers, which a device of the account is in every space a device of the account created (NOC-979); NoCentralDB refuses a device's pairing that names spaces, and sends one `agentAdded` notice per space. The browser writes the role records only after the accept resolved, since the session's member is in the space only then.

**What it needs from NoCentralDB 0.7.** As checked against NoCentralDB's main, v0.7.0-alpha.15, on 2026-12-23:

- `IncomingPairing.memberId`, to pick the request: already in 0.6.
- `challenge()` and `PairingRequest.challenged`, for the two words at positions the page draws: in their alphas since v0.7.0-alpha.7. This flow breaks against 0.6: the incoming request no longer has fingerprint words, and the requester reads `request.challenged`. So every path that types words, `nxs member requests` and `nxs session request-pairing` included, moves with the pin at once (NXS-578).
- Adding an agent into spaces at the accept, as above: specified in their RFCs but not built yet; NoCentralDB builds it in NOC-1004, started on 2026-12-23. Their 0.7.0-beta.1 is aimed at 2026-12-27, after NOC-1004, and not confirmed.

Until nexus-flow's pin moves to that beta, which the owner approves, the page cannot take the words, criterion 7 cannot be shown, and pm sessions pair as RFC 0011 has it. **If NOC-1004 is late: the invitation way.** The request with typed words cannot carry the session into a space without NOC-1004: `IncomingPairing` gives the accepting device only `kind`, `memberId`, `postedAt`, `until`, `challenge()`, `accept(answers)` and `decline()`, and `space.members.add` needs the session's invitation, which the request does not hand over. So until NOC-1004 ships, the page pairs the session by its invitation instead, as RFC 0001's scan does, if NOC-1004 is not in a beta nexus-flow can pin by 2026-12-28 (decided by the owner, 2026-12-23, see "Decisions"):

- `nxs session request-pairing` puts the session's invitation (`db.account.invitation()`, `ncdb-invite-1:…`) into the link's fragment as `invitation=`, prints the invitation's fingerprint as digits in its first line, and waits for an answer from the account the page signed for it (`wait_for_pairing(identity)`) instead of posting a request. It posts nothing to the mailbox.
- The page reads the invitation from the fragment (`nc.invitation(text)`), shows its fingerprint as digits beside the code, the repository and the role, and on the click "Let this session in" pairs it (`db.account.pairThroughRelay({ kind: "agent", invitation })`), adds it to each space of the table (`space.members.add(invitation, { role })`) and writes the role records. A link too long for the session's conversation is shortened to one without `invitation`, and the page then offers a field to paste it, which `nxs session request-pairing` prints on a line of its own.
- **What it costs the person:** in place of typing two words, they compare the fingerprint the page shows with the one in the session's conversation before they click; where the link was shortened, they also paste the invitation. The click, the sign-in and the consents are as on the words path.
- **Whether it stays as safe:** against everyone in the middle, yes. NOC-607 asks for typed words because a request in the mailbox can come from anyone who knows the account's identity, the relay's operator included. Here no request is posted: the invitation reaches the page only in the link or the paste, from the session's conversation, never through manufakt.io's backend or the relay, as RFC 0001's copied and scanned invitations do. The relay cannot choose the device that is paired, and the answer is sealed to the session's keys. The comparison checks that the link or paste arrived unchanged. What the words also covered, a request from someone else picked by mistake, cannot happen, since no request is picked. The session's conversation already carries `key`, so trusting it with the invitation adds no new party.

With NOC-1004 both ways take one step on NoCentralDB's side, `accept(answers, { spaces })` and `pairThroughRelay({ kind, invitation, spaces })`, and the page goes back to the words.

### A browser that is not yet a device asks by itself

A person signed in to manufakt.io in a browser that is not yet a device of their account, another browser (G6, criterion 2) or the browser on which they open a session's link, chose "Pair this device" before the browser asked. Now the browser asks by itself (decided by the owner, 2026-12-23, NXS-603). Once signed in, when the backend knows an account for the person and the browser holds no device database of it, the page opens a database for pairing under a name of its own (`openForPairing`), posts its request to the account's mailbox (`engine.requestPairing(identity)`), and shows "Confirm this browser on one of your devices" with the two words the request is challenged for, and when it lapses. The person accepts on one of their devices with the two words: `nxs member requests`, or manufakt.io's requests page on a browser that is a device. The page:

- posts one request per tab at a time, and withdraws it on `pagehide`;
- does not post again in that tab after a request lapsed or was declined, until the person asks with "Ask again";
- posts nothing in a window that cannot keep a database (`storage-unavailable`), and says the browser cannot become a device there;
- posts nothing on `/connect` during a run, whose leg 2 pairs the browser as "Leg 2: the pairing" has it.

**Why it stays as safe as the click.** A request grants nothing: it holds the browser's public invitation, sealed to the account's mailbox key, and a device of the account pairs it only after the person typed the two words, which only this browser shows (NOC-607). The click before the request kept nobody out, since anyone who knows the account's identity can post a request. What changes is that a browser the person signs in on only to look posts a request they will not accept: it lapses after 10 minutes, and their devices list it as open until then.

### When the sign-in lapses

`nxs sync` that fails with `sign_in_required` in a terminal opens the browser to sign in again, with `c` to show the link, and runs leg 1 only, for the stage `device.toml` names, without the menu and without leg 2: the device is already paired. Without a terminal it fails as today, and its message says to run `nxs sync` in a terminal. RFC 0011's sessions are not changed: a session's sign-in lapses into `sign_in_required` and pm signs in again with a device code.

### What becomes of `nxs init`, `nxs sign-in` and `nxs member add`

- **`nxs sync`** runs the setup. It is the command the person runs; the setup is how it gets what it needs.
- **`nxs sign-in`** stays, as the setup's first leg on its own: the browser sign-in for the stage given or preselected, the account settled, and on `pair` the pairing as RFC 0001's "Signing in on a new machine" has it, with the QR code and the words. It opens the connect page instead of the broker, so the person meets one page either way. `nxs sign-in --device` and its siblings stay as RFC 0011 has them. `nxs sign-in` stays a verb (decided by the owner (NXS-531, 2026-12-16)). *Not taken:* folding it into `nxs sync` as an alias, which changes an output contract scripts read; removing it and moving `nxs sign-in --device` to `nxs session sign-in`, which renames RFC 0011's surface.
- **`nxs member add <invitation> --role app --fingerprint <fingerprint>`** is no longer how a browser reaches a space: the browser is a device of the person's account and lands in their spaces by pairing. `nxs member add` stays for another developer's device and for pm (RFC 0001, "Adding another developer's device"; R18). The role `app` stays for an app that joins as a member of its own.
- **`nxs init`** is no longer a step of the flow, and stays for island mode and for a space before any network (see "The space, found or created"; decided by the owner, 2026-12-23). In a checkout whose `nexus-flow.toml` names a space the device does not hold, it creates nothing and says that this device does not hold the space yet and that `nxs sync` gets it (NXS-670).
- **`nxs member requests`** stays: it answers a new device's request (`join=both`, the path without a browser on the machine, a browser that asks by itself), and a pm session's request on RFC 0011's way, where the person accepts in a terminal (the owner's decision of 2026-12-12, NXS-442). A pm session that pairs on manufakt.io's page needs it no more.
- **`nxs account confirm-session`** stays for RFC 0011's way, where the session takes its account from `[sync] account`. After the page, the session joined the account the page signed for it, and nothing is left to confirm.
- **`nxs member add <invitation> --role pm`** stays for island mode and a relay without a mailbox, where pm's invitation is copied (RFC 0001, "Starting pm"). On manufakt.io's page the accept adds pm to its spaces (NoCentralDB 0.7). On RFC 0011's way it goes too, once `nxs member requests` accepts with `spaces` on 0.7.
- **manufakt.io's page `/pair`**, with the invitation and the fingerprint to copy, and its "Koppeln" button go once the flow works on staging, not before. The browser package keeps `engine.invitation()` for the pairing database's invitation; how manufakt.io retires `/pair` is MAN-90's.

### The output

The menu needs a terminal that `nxs` reads key by key. Without one, `nxs sync` on a device with nothing set up and no `--stage` fails with `validation`, as RFC 0001 has it for island mode. Its message says to run `nxs sync` in a terminal, to pass `--stage <stage>`, or to run `nxs sync --relay <url>` for a relay without sign-in. `nxs sync --stage <stage>` without a terminal runs the setup: it opens the browser and waits on the loopback, which needs no key pressed. It fails with `terminal_required` only where it needs the terminal: when it cannot open a browser, so the person would paste a code, and for the typed words of leg 2 (see "Without a browser on this machine"). *Not taken:* refusing `--stage` without a terminal, as the first version had it, which leaves an IDE's console or a pipe with no way in.

**One line per step.** The terminal shows each step of the setup on one line: a check mark once it is done, a spinner while it waits, and nothing that reads like an error when nothing failed. For a person new to manufakt.io:

```
✓ Sync through manufakt.io staging
→ Opened app.staging.manufakt.io in your browser
  No browser here? Press c for the link.
⠋ Waiting for you in the browser (Ctrl-C cancels)
✓ Signed in as <account>
✓ This machine is a device of your account
✓ Created the space <org>/<repo> in your account
  nexus-flow.toml names it: commit it
✓ In sync with wss://sync.staging.manufakt.io
```

`<account>` is the name the sign-in gives for the person. A line that does not apply, such as the move of a space, is left out; a copy that `nxs init` made earlier shows "Space `<name>` moved into your account" in place of the created space. The connect URL is shown only on `c`, or when no browser could be opened. Without a terminal, the lines come without the spinner, each once its step ends.

The menu, the URL, the QR code and the words go to the terminal; when stdout is not a terminal they go to stderr, as RFC 0001 has it for `nxs device join`. Once the first sync ended, stdout carries one JSON object, `nxs sync`'s with a `setup` object added:

```json
{
  "member": "<member id>",
  "relay": "wss://sync.staging.manufakt.io/",
  "sign_in": "signed_in",
  "setup": {
    "stage": "staging",
    "account": "kept",
    "account_identity": "<64 lowercase hex digits>",
    "joined": "browser",
    "way": "browser",
    "rehomed": [],
    "merged": [],
    "space": {"id": "<space id>", "how": "created"},
    "stage_written": true
  }
}
```

- `account`: as `nxs sign-in` prints it, `created`, `kept`, `same` or `pair`.
- `joined`: who was paired, `browser`, `nxs`, `both` or `none`.
- `way`: how leg 2 paired, `browser` for the local hand-off, `scan` or `words`.
- `rehomed`: the spaces created again under the person's account, each `{old, new}`; empty when none.
- `merged`: the copies merged into a space the account already held, each `{old, into, tickets, decisions, notes, shared_keys}`, with the counts copied and the number of copied keys the space already held; all four are 0 for a fresh copy. Empty when none (see "When a second copy of the project merges").
- `space`: the repository space the checkout works in from now on, `{id, how}`, with `how` one of `named` (the one `nexus-flow.toml` named), `found` (the account's space of the checkout's origin), `created`, `moved` (a copy re-homed, as in `rehomed`) or `merged` (as in `merged`); see "The space, found or created".
- `stage_written`: whether the setup wrote `[sync] stage` into `nexus-flow.toml`.

The other fields are `nxs sync`'s, with their meaning unchanged. A later `nxs sync` prints no `setup`, except where it found or created the space of a checkout whose `nexus-flow.toml` named none: then `setup` holds `space` alone. A pm session's `nxs sync` after the page prints the same. The fields are a public surface the owner decides with this RFC.

**Errors.** Beside `nxs sync`'s and `nxs sign-in`'s own: `validation` for a stage outside the build's ring; `conflict` for a device signed in to another stage than `nexus-flow.toml` names, for spaces that would stay behind, when the page's account and the backend's differ, and for a checkout whose origin matches only a teammate's space; `terminal_required` also for two or more spaces of the checkout's origin without a terminal; `terminal_required` as above; `timeout` when the person did not come back within 10 minutes, the life of a pairing wait at the relay; `pairing_expired`, `pairing_declined` and `forbidden` as RFC 0001's pairing through the relay has them. A setup that fails after leg 1 keeps the sign-in, as RFC 0001 has it for a lapsed pairing, and `nxs sync` runs leg 2 again in a terminal.

### Security goal and threat model

**The goal.** No party in the middle gains access to a space's content during the sign-in or the pairing: not the network, not a proxy, not central-infra's broker, not manufakt.io's backend, not its relay, and not another process on the person's machine that sees the loopback. The owner made this part of G4 on 2026-12-16 (NXS-529). The person's devices and the agents paired into their account are the endpoints; everything between them is the middle.

**What protects the content.** A space's content is encrypted under its space key, which NoCentralDB seals to the member keys of the space's members, and the relay stores and forwards only what it cannot read (NoCentralDB RFC 0001, RFC 0007). A member key never leaves its device's key store, or its session's key file (RFC 0001, "Members"). So whoever is not a member of a space cannot read it, whatever they hold of the sign-in. The flow's job is that nobody in the middle can make themselves a member: that only the devices the person meant are paired, and that a device pairs only into the person's own account.

**What each of them holds, and what it gives.**

| What | Who sees it on the way | What it gives | Why it gives no content |
| --- | --- | --- | --- |
| The connect URL's fragment (`state`, `challenge`, `port`, `mac`) | the `nxs` process and the browser tab, where it stays in the tab's `sessionStorage` for the length of the run; never a server, since a fragment is not sent | the run's binding | none of it is a key of a space or an account |
| The authorization code | the broker, the loopback, the browser's history | the person's sign-in, once exchanged | only with the PKCE verifier, which stays in `nxs`'s memory |
| The refresh token and the access token | the broker and `nxs`; the access token also the backend | relay tokens and admissions | a relay token lets a connection in, an admission lets a space be created; neither makes anyone a member of a space |
| The relay token | the backend, the relay | a connection to the relay | the relay serves only what a member key may read, and only encrypted |
| An invitation | the `nxs` process and the browser on one machine, through the loopback | which device is paired | it holds only public keys; it is the choice of device that is protected, by passing it only locally (see "Leg 2: the pairing") |
| The leg 2 messages (`identity`, `join`, `invitation`, `account`) | the browser tab and the loopback | the course of the pairing | each carries an HMAC under `mac`, which only the `nxs` process and the tab hold, so nobody else can write one |
| The pairing answer | the relay | the new device's certificate and the account's keys | sealed to the new device's keys, which never left it |
| The account's identity | the backend, the relay, the page | which account the devices pair into | the account `nxs` joins comes from a device of the person, not from the backend alone (see "Leg 2: the pairing") |
| A session's link (`code`, `member`, the repository, `key`) | the session's conversation with the person, the browser tab and its `sessionStorage`; never a server, since a fragment is not sent | the session's sign-in once the person clicks, and which account it joins | `key` signs only an account's identity for the session; the request is still accepted only with two typed words |
| The signed identity for a session | the page, manufakt.io's backend for 15 minutes, the session | which account the session joins | it names an account, and the backend cannot write one without `key` |

**The parties, one by one.**

- **The network and any proxy** see TLS only. A cloud session's proxy, which re-terminates TLS (NXS-514), sees what the session sends to the broker and the backend: tokens, never a key or a space's content.
- **central-infra's broker** issues the sign-in. It sees no invitation, no answer and no key. A sign-in it issues lets its holder reach the relay as the person, which reads nothing without a member key.
- **manufakt.io's backend** answers `relayApi.token`, `relayApi.admission` and `relayApi.accountIdentity`. It never receives an invitation or an answer: they travel in the fragment and on the loopback, and through the relay sealed. Its answer on the account's identity is checked against a device of the person wherever the flow can (see "Leg 2: the pairing").
- **manufakt.io's relay** carries the waits, the sealed answers and the encrypted changes. It cannot make a device pair: a wait posts nothing, an answer is taken only from the account the device waits for, and a request in the mailbox is accepted only with two typed words (NOC-607).
- **Another process on the machine** that sees the loopback gets a code without its verifier, public invitations, and messages it cannot forge without `mac`. A process that can read `nxs`'s memory, its key store or its folder holds the device itself; that is the device's protection, not the flow's (RFC 0001, "The local data on disk").
- **The browser** is a device of the person's account, as RFC 0001 has it ("Members"), and an endpoint, not the middle: it holds the account's keys and the space keys like any other device.

**What the flow never does.** It never sends a key, an invitation or an answer to a server in the clear; it never pairs a device on a URL alone, but only after the person's one confirmation (decided by the owner, NXS-531, 2026-12-16); it never takes an answer from another account than the one a device of the person holds; and it writes no token, code or key into a ticket, a decision, a log or the JSON it prints.

### Long-running sessions

A pm session runs for weeks, and its conversation is compacted again and again. Compaction loses what the agent remembers, not what its folder holds: the session's sign-in lives in `sign-in.keys` and its member key in `member.keys` (RFC 0011, "Where the tokens live"), and `nxs sync --status` tells pm when its sign-in ends (`signed_in_until`). What pm cannot keep is the sign-in itself: RFC 0011 caps it at 12 hours from the person's confirmation, absolute, so pm asks the person for a new device code twice a day, and its role sessions' sign-ins end with pm's grant (CEN-75). For a pm that runs for weeks, that is the person's most frequent task, and a missed one stops every lane.

The access must last as long as the pm session runs, bounded so that a copy of its files is not worth more than the session, and revocable by the person at any time. The access lasts as long as the session's container, and no longer: a new container is a new member, with new keys, and signs in and pairs again, and nothing secret leaves a container (decided by the owner, NXS-527, 2026-12-16: "I agree. "A" for now"; RFC 0001, "Starting pm"). *Not taken:* keeping the member key across containers as a secret of the cloud environment, alone or with a longer grant, which would let a key leave the container it was made in.

The owner chose (b) with the longer cap of (a): the grant's refresh is bound to a key the session holds, and the grant lasts 7 days of no use and 30 days in all. If central-infra has not shipped DPoP for `nexus-flow-agent` by 2026-12-20, (a) bridges until it has, with a cap of 7 days in all (decided by the owner (NXS-531, 2026-12-16), "(b) mit (a)"). The options weighed, each with its cost:

- **(a) A longer cap.** central-infra raises the cap of `nexus-flow-agent` grants, for example to 7 days of no use and 30 days in all, with the 12-hour cap gone. Costs: a copy of `sign-in.keys` signs in as the session for up to 30 days instead of 12 hours, and only the file's permissions protect it; central-infra changes a value it decided in CEN-72. Revocation stays at `<issuer>/oidc/agents` and through `nxs sign-out`.
- **(b) A refresh bound to a key of the session.** The session draws a key pair in its folder (`sign-in.key`, beside `member.keys`, readable by its user alone) when it signs in, and the broker binds the grant's refresh token to that key (DPoP, RFC 9449): every refresh carries a proof signed with the key, and a refresh token without it is refused. With that, the grant lasts as (a) has it. Costs: central-infra builds DPoP for `nexus-flow-agent`'s refresh; `nxs` signs a proof per refresh; the access tokens may stay bearer tokens, so manufakt.io's backend is unchanged. A token that leaks without the key, through a log, a transcript or a proxy, is worth nothing; a copy of the whole folder is still worth as much as the session. Revocation as in (a).
- **(c) A sign-in from the account.** pm proves to manufakt.io's backend with its NoCentralDB certificate that it is an agent of the person's account, and the backend gives it relay tokens and admissions without the broker. Costs: the backend checks NoCentralDB certificate chains, and learns of a removed agent only when NoCentralDB tells it, which it cannot read from the account space; revocation then means removing pm from the account (`nxs device remove`), which renews the account key, a heavy step for ending one session; the broker's list of agent sign-ins no longer shows pm.
- **(d) As today.** The 12-hour cap stays, and pm asks the person before it ends. Costs: two confirmations a day per pm, and lanes that stop while the person is away.

Under (a) and (b), a role session's grant stays bounded by pm's (CEN-75): it ends with pm's grant and with its revocation, and pm's 20 session grants keep their cap. `nxs sync --status` keeps `signed_in_until`, which then reads the end of the longer grant, and pm asks the person a day before it. central-infra shipped both on 2026-12-16 (CEN-99): a sign-in without a proof lasts 7 days in all, one bound by DPoP 7 days of no use and 30 days in all. RFC 0011's "How long a sign-in lasts" and "Where the tokens live" now say so (NXS-539).

### What the browser package builds

The browser package (`crates/browser`, published as `@nexus-flow/browser`) serves the page's side of leg 2. Today it opens a database with a fresh identity that belongs to no account of the person, gives its invitation for `nxs member add`, and syncs one space. It gains:

- **A database that is a device of the person's account**, opened for pairing (`openForPairing(name)`) under a name of its own, and kept on OPFS like `openPersistent`'s, with its keys in IndexedDB. A name of its own keeps it apart from a database another manufakt.io tab holds open (see "One tab at a time" below). `openForPairing` only makes the database: every later open of it, paired or still waiting, and of the account database the browser created, is `openPersistent(name)`, which reopens a database of either kind and creates no second account space, so the page need not remember which opener made a name (NXS-579).
- **`engine.waitForPairing(identity)`**, which resolves once a device of the account paired it, and **`engine.pairThroughRelay(invitation)`**, which pairs a waiting device and resolves with its member id. Both take the relay as `sync` does, with `relayToken`. The invitation is there from the open (`engine.invitation()`), before the wait starts, so the page can hand it over, or show the fallback's button, as soon as the wait runs.
- **`engine.handOver({ port, state, mac })`**, which signs the database's invitation as "The signed messages" has it, sends it to the loopback in the background as "Leg 2: the pairing" describes, and resolves with the loopback's answer. It rejects with `loopback-blocked` when the browser blocked the request or the person denied the permission, so the page takes the fallback. The page keeps `mac` in its `sessionStorage` and hands it to the package only for this call.
- **The wait is not resumable.** It lives as long as the page that started it: the SDK keeps the wait's handle in memory, and a second `waitForPairing` on the same database is refused (`NotAllowed`, a pairing request is open) until the first lapses at the relay after 10 minutes. What survives a reload is the device's keys and the wait the relay still holds, not the page's handle on it. So the page never reloads or navigates while it waits, and hands the invitation to `nxs` in the background, or in a tab of its own as the fallback (see "Leg 2: the pairing"). *Not taken:* a wait that survives a reload. NoCentralDB says it needs a new key on the device and an owner decision there (2026-12-17), and a replaced wait would not receive the answer `nxs` sealed to the old one.
- **`wait.withdraw()`**, which ends an open wait at once: the relay deletes it, the wait's `completed()` fails with `pairingExpired`, and a new `waitForPairing` on the same database works right away (the SDK's `PairingWait::withdraw`, in `nocentraldb` 0.6.0-beta.2 and 0.6.0-beta.3). The page withdraws the wait and starts a new one when the hand-off failed or the person asks to try again, and withdraws it on `pagehide` without awaiting it, so a page that is closed or reloaded leaves no wait behind. A page that reloads before its `pagehide` ran no longer knows its old wait, and a new wait is refused with `NotAllowed` until the old one lapses at the relay, up to 10 minutes.
- **`engine.requestPairing(identity)`** with the 32 words, and **`engine.pairingRequests()`** with accept by two words, for the path without a browser on the machine.
- **`engine.spaces()` for every space of the account**, since a device of the account lands in all of them, each with its repository's `host`, `org` and `repo`, or `null` for all three (see "The repository's origin in the space").

- **For a session that starts a project, and for a browser that asks by itself,** the calls that "The browser package's calls for the one page" names, on NoCentralDB 0.7.

The browser writes no `spaceMember` records outside a space it creates or a session it adds: elsewhere `nxs` writes them, as the pairing device (NXS-275) or as the device an app paired (NXS-451).

**The SDK in the browser.** `wait_for_pairing` and `pair_through_relay` build for `wasm32-unknown-unknown` and run in a Dedicated Worker on the database `OpenOptions::browser` opens, with `db.account()` and the device keys in IndexedDB, from `nocentraldb` 0.6.0-beta.2 on (NoCentralDB, 2026-12-16). Their futures are not `Send` on wasm32, so the package runs them with `wasm_bindgen_futures::spawn_local`. The package needs a pin at 0.6.0-beta.2 or later, a pin move the owner approves (RFC 0001, "The dependency on NoCentralDB").

**One tab at a time.** A database on OPFS is held by one tab of the origin (NXS-522): while the board is open in another manufakt.io tab with the browser's device database, `/connect` cannot open that database and gets `storage-failed`. With `join=browser` and `join=both` the page pairs a new database under a name of its own, which no other tab holds, so the board may stay open. When the page creates the account, it opens the browser's device database, which no board holds yet for a person new to manufakt.io. With `join=nxs` the page pairs with the browser's device database itself, the one the board holds; when it gets `storage-failed`, it says "Close the other manufakt.io tabs, then continue" and tries again on the person's click. *Not taken:* asking the person to close every other tab before every run, which costs a step where no lock is in the way; letting the board hand its database over between tabs, which the package does not offer and the flow does not need.

### What manufakt.io builds (MAN-90)

This section lists every part that is manufakt.io's; manufakt.io cuts its tickets from it (MAN-116, MAN-117, MAN-118). nexus-flow builds `nxs`'s side and the browser package the page calls (`openPersistent`, `openForPairing`, `handOver` and the pairing calls; NXS-563, NXS-564, NXS-538). manufakt.io builds the connect page and its two companions; `nxs` needs from them exactly what "Leg 1" and "Leg 2" describe:

- **`/connect`**: reads the fragment, keeps it in the tab's `sessionStorage` for the run and removes it from the address bar and history (`history.replaceState`), refuses a `v` it does not know, and signs the person in, through central-infra's signup when they are not yet a member. Then it shows one screen: the broker session's account, "Connect nxs on `<host>`?" with `client` and `version`, the button, "Sign in with another account" beside it, which switches the broker's session (CEN-95), and the missing consents. On the click it sends the browser to the broker's authorization endpoint with `nxs`'s values. It clears `sessionStorage` when the run ends.
- **The account, created in the browser**: when `relayApi.accountIdentity` knows no account for the person and the fragment says `own=fresh`, the click first creates the account in the browser's device database, and nothing else, records its identity (`relayApi.admission`) and syncs once (see "When the browser creates the account"). manufakt.io shows the account's recovery code after the run.
- **`/connect` after the callback** (`step=pair`): checks the HMAC and `identity` against its own `relayApi.accountIdentity`, then, according to `join`:
  - `browser` or `both`: opens a pairing database under its own name, reads its invitation, starts the wait, and then hands the invitation to the loopback in the background (`engine.handOver`). When that is blocked, it shows the fallback's button, whose click opens the loopback's `/pair` in a new tab, synchronously in the handler, with `noopener`; when `window.open` returns `null`, it shows the URL as a link. It never navigates away while the wait runs, and learns of the pairing from the wait. It offers "Try again", which withdraws the wait (`wait.withdraw()`) and starts a new one, and it withdraws the wait on `pagehide`.
  - `nxs`: sends its own account's identity to the loopback in the same tab, and on `step=go` opens its device database again and pairs `nxs`'s invitation, with no click.
  - `none`: shows that both are already devices of the account.
- **No `/connect` in the fallback's tab.** The tab opened toward the loopback shows the loopback's own page, or a static page of manufakt.io that opens no database, never `/connect`, which would meet the first tab's OPFS lock.
- **`/connect/code`**: shows the code and state to paste, for the path without a browser on the machine, after the same one screen as `/connect`.
- **The accept by two words** on the page, for a request of `nxs` posted to the account's mailbox.
- **No account of its own when `nxs` keeps one.** When the fragment says `own=kept`, the page creates no NoCentralDB account, and `nxs`'s account becomes the person's (`kept`, `created`).
- **Retiring `/pair`, "Koppeln"** and the browser databases with a fresh identity (`manufaktio-<n>`, MAN-94, MAN-95) that `nxs member add --role app` added, once the flow works on staging, not before.

central-infra registers `https://app.<stage>.manufakt.io/connect/code` as a second redirect URI of `manufaktio-desktop`, with `response_mode=fragment`.

#### What manufakt.io builds for fewer steps (G6)

These parts serve the owner's decisions of 2026-12-23 (NXS-603); manufakt.io cuts its tickets from them:

- **`/connect/session`, the one page for a session.** It reads the link's fragment, keeps it in the tab's `sessionStorage` for the run and removes it from the address bar and history, refuses a `v` it does not know and a `role` other than `pm`, and signs the person in, through central-infra's signup when they are not yet a member. It makes the browser a device of the account: on the click, it creates the account when the backend knows none, as `/connect` does; when the account exists and the browser is not yet a device, it asks by itself, as below, and goes on once paired. Then it shows one screen: the session's code and name, the repository from the link, checked as "How the browser checks the repository it shows" has it, with "New project" or "Your project" and its tickets and last change, the role, the consents the account still lacks, and the button "Let this session in". On the click it confirms the device code through central-infra (below), and sends the signed identity to its backend. It then finds the request whose `memberId` is the link's `member`, challenges it, and takes the two words. On the right words it creates the repository space or takes the existing one, as "Errors" in that section has it, adds the session and accepts with the spaces, through the browser package. It shows the cases of that table in words, and withdraws nothing it did not open.
- **The signed identity at the backend.** An endpoint where a signed-in person stores `{ id, identity, sig }` for 15 minutes, one per `id`, and one where a `nexus-flow-agent` bearer of the same person reads it by `id` (`sessionAccountApi.take({ id })`, `{ identity, sig }` or 404). It stores nothing else and checks nothing of `sig`, which it cannot.
- **A browser that is not yet a device asks by itself,** on every page outside a run of `/connect`, as "A browser that is not yet a device asks by itself" has it: one request per tab, withdrawn on `pagehide`, "Ask again" after a request lapsed or was declined, and nothing in a window without storage.
- **The requests page** shows and challenges a browser's request as it does a request of `nxs`, with two typed words.

#### manufakt.io's constraints for the page

manufakt.io's pm sent these from their integration (MAN-142, MAN-134, MAN-143). Each is taken, with the answer it asked for, except where it says otherwise:

1. **One engine at a time, in order.** An origin has one OPFS pool, so the page runs its steps strictly one after another and never holds two engines: the browser's device database, then the pairing, then the space. A board open in the same tab closes its engine first. *Answer:* the browser's device database does every step, and no space database is opened beside it. It is the account database the page created (step 4 of "A cloud session starts a project"), or the database that paired by itself and is reopened with `openPersistent` once paired (NXS-579), or the one the browser already held. On that one engine the page reads the session's request, challenges it, and calls `createRepositorySpace` or `findRepositorySpaces` and then `addSession`, which accepts the request with the space and writes the role records. Only a device that holds the account key may accept, and the space is created under the account, so a database of another kind could do neither.
2. **The words stay put.** While a request is shown, the page reads no second list; the positions of its challenge stay until the request is answered, declined or past `until`; and the page shows one request per member id, the newest. Taken: NoCentralDB 0.7 draws the positions once per challenge, and only the device that challenged may answer.
3. **A browser that asks by itself leaves nothing behind** (MAN-143). Taken, with one limit. A request needs the browser's keys, which live in a database, so the browser that asks holds one before it is accepted: a database for pairing under a name of its own, on OPFS. It leaves nothing behind: when its request is withdrawn, lapses or is declined, and at the next load when it is still waiting, the package calls `request.withdraw()` first, since otherwise the request stays visible to the account's devices for up to 10 minutes, then closes the database, then deletes it with `nc.deleteDatabase({ name })`. On reload or `pagehide` the request is withdrawn the same way, and a new one replaces it only as "A browser that is not yet a device asks by itself" has it, so requests do not pile up. The page shows the time left until `until`. *Not taken:* a database in memory until the request is accepted. NoCentralDB cannot move a database from memory to OPFS, and a device paired in memory that goes away stays a dead member of every space of the account until the person removes it with the recovery code; so the browser never pairs in memory. *Not taken as written:* "the phone must stay in front". With 0.7 the browser that asks shows the two words, and the person types them on one of their devices, so the page says that this tab stays open until the request is answered. The device it is answered on can be a phone, a computer or another browser.
4. **Refusals by kind.** The page shows the kind and the package's message, never one text for all. *Answer:* the browser package rejects with `{ kind, message }`, as it does today, whose `kind` is one of these:

   | `kind` | When |
   | --- | --- |
   | `pairing-lapsed` | The request is past `until` |
   | `pairing-withdrawn` | The device that asked withdrew it |
   | `pairing-answered` | Another device answered it first |
   | `pairing-not-waiting` | No such request waits, or this device did not challenge it |
   | `pairing-declined` | It was declined, also after the third wrong answer |
   | `wrong-word` | An answer did not match; carries the `position` and the tries left, never a word |
   | `role-refused` | The link names a role other than `pm` |
   | `origin-invalid` | The link's repository does not cut into an origin, or names a loopback host |
   | `space-of-other-account` | The only space of that origin was created by another account |
   | `space-not-held` | The link names a space the account does not hold |
   | `not-admitted` | `sync()` found no admission for a space, because the relay options give no `admission` function or it failed; the space's changes stay in the database for a later sync (NXS-607) |
   | `storage-unavailable`, `storage-failed`, `loopback-blocked` | As today (NXS-522, NXS-564) |

   NoCentralDB splits its own pairing-expired error (NOC-1035); the package maps its kinds onto the first five codes, and a kind it does not know onto `pairing-not-waiting` with NoCentralDB's message.
5. **The account before the pairing.** The page shows which account is signed in and offers "Sign in with another account" before anything pairs, as `/connect` does (CEN-95). After a switch, nothing of the previous account shows: the page drops what it read for it (the requests, the project, its tickets) and reads again; it keeps only the link's fragment, which is the session's (MAN-134). The signed identity is sent only after the click, so it always names the account shown.
6. **Names, not ids.** The page shows the repository as `<org>/<repo>`, the role in words ("project manager", for `pm`), and the session's code and name; it shows no space id and no relay URL anywhere ("die ID interessiert niemanden", the owner). The ids stay in the package's answers, for the page's own use.
7. **Layout.** The pairing panel sits in the content column, never behind the sidebar, with no permanent banners. Taken; the layout is manufakt.io's.
8. **Room for a QR code** (their goal G8). Taken: the panel leaves room for one beside the words; nothing of it is built for 2026-12-31.
9. **Staging only.** Pairing on the page stays off in prod until manufakt.io moves to prod. Taken: a link of the prod stage then shows that pairing is not offered there yet, and the session's request lapses.

#### The browser package's calls for the one page

Point 1 needs new calls. They come with the first release of the browser package whose `nocentraldb` pin is the 0.7 beta (NXS-578), planned as 0.703.0 and not before NoCentralDB's 0.7.0-beta.1, aimed at 2026-12-27, and are published as `@nexus-flow/browser` with it. In TypeScript:

```ts
interface Origin { host: string; org: string; repo: string }

interface IncomingPairing {
  memberId: string;                 // already in NoCentralDB 0.6
  kind: "device" | "agent";
  until: string;                    // RFC 3339
  challenge(): Promise<{ positions: [number, number] }>;
  decline(): Promise<void>;
}

interface FoundSpaces {
  own: HeldSpace[];                 // repository spaces of that origin the account created
  others: HeldSpace[];              // of that origin, created by another account
}

// On the browser's device database (an Engine from openPersistent):
engine.pairingRequests(): Promise<IncomingPairing[]>;
engine.findRepositorySpaces(origin: Origin): Promise<FoundSpaces>;
engine.createRepositorySpace(origin: Origin): Promise<HeldSpace>;
engine.addSession(
  request: IncomingPairing,
  answers: [string, string],
  options: { spaceId: string; role: "pm"; sessionName: string },
): Promise<{ memberId: string; spaces: string[] }>;

// Without an engine:
signSessionAccount(
  key: string,
  fields: { identity: string; member: string; code: string | null },
): Promise<{ id: string; sig: string }>;
discardPairing(engine: Engine): Promise<void>;

// The invitation way, until NOC-1004 (on the device database):
engine.addSessionByInvitation(
  invitation: string,               // ncdb-invite-1:…, from the link or pasted
  options: { spaceId: string; role: "pm"; sessionName: string },
): Promise<{ memberId: string; fingerprint: string; spaces: string[] }>;
```

- `findRepositorySpaces` compares by the origin's key ("When two origins are the same") over the spaces the account holds once caught up, with the rule of "The order of the setup".
- `createRepositorySpace` creates the space under the account, and writes its kind marker, its origin, the browser's `owner` role record and the records of the account's other devices (NXS-552). The package cannot reach manufakt.io's backend itself, so the page passes an `admission: (identity) => Promise<string>` in the relay options of `sync()` and the pairing calls, held per engine like `relayToken`, which calls `relayApi.admission`; the space is admitted at the next sync, and without that function `sync()` rejects with `not-admitted`.
- `addSession` creates pm's ad-hoc space when the repository has none, accepts the request with `accept(answers, { spaces: [{ space: spaceId, role: "admin" }, { space: adHoc, role: "reader" }] })` (NoCentralDB NOC-1004), and then writes its `pm` role records with `added` and `sessionName` (see "Roles: nexus-flow's and NoCentralDB's"). A wrong answer rejects with `wrong-word` and leaves the request and its positions as they were.
- `signSessionAccount` computes `id` and `sig` as "The account, signed for the session" has them.
- `addSessionByInvitation` is the invitation way while NOC-1004 is not there (see "If NOC-1004 is late: the invitation way"): it creates pm's ad-hoc space when needed, pairs the session with `db.account.pairThroughRelay({ kind: "agent", invitation })`, adds it with `space.members.add(invitation, { role })` per space, and writes the role records. It goes once NOC-1004 ships.
- `discardPairing(engine)` ends a browser's own request that was not accepted, as point 3 above has it: `request.withdraw()`, then closes the database, then `nc.deleteDatabase({ name })`.
- `pairingRequests`, `challenge` and `decline` replace the 0.6 forms with their fingerprint fields (NXS-578).

central-infra lets manufakt.io's page confirm a `nexus-flow-agent` device code with the person's own token, as CEN-75 lets pm confirm a role session's code with pm's, and refuses a code that is not waiting. The broker's own confirm page stays for RFC 0011's way.

### What it needs from NoCentralDB

- **The pairing calls on wasm32** (met in `nocentraldb` 0.6.0-beta.2): `wait_for_pairing`, `pair_through_relay` and `PairingWait::withdraw` in a Dedicated Worker, on the browser's database. The package's pin moves to it, as the owner approves.
- **A test that pairs in a real browser** through a relay, which neither NoCentralDB nor nexus-flow has yet ("Risks to test").
- **The change to pairing through the relay** (their RFC 0019, NOC-932; nexus-flow's NXS-578): `challenge()` and `PairingRequest.challenged`, in their alphas since v0.7.0-alpha.7, and the agent added into spaces at the accept, `accept(answers, { spaces: [{ space, role }] })`, built in NOC-1004, which a pm session's page path needs (see "What it needs from NoCentralDB 0.7"). Their 0.7.0-beta.1 is aimed at 2026-12-27, not confirmed. The pin moves to it as the owner approves; the typed words break against 0.6, so every path moves at once.
- **A readable form of the account's own fingerprint**, only if the owner chooses to have the person compare the account on one of their devices after a pairing. Every device already reads the account's identity (`db.account().identity()` in Rust, `db.account.identity` in TypeScript), the same on each of them; digits or words of it for a person to compare do not exist yet. It would be a new public name in NoCentralDB, small, with no change of a stored format.

### Public surfaces this RFC brings

- **Commands:** `nxs sync` runs the setup when nothing is set up, with a menu driven by the arrow keys in a terminal, and `c` to show the link; `nxs sync --stage <stage>`, also without a terminal; `nxs sync --leave-account`; `nxs sync` finds or creates the repository space of a checkout whose `nexus-flow.toml` names none, and the menu's "Your own URL" asks for a relay's URL; `nxs init` is no longer a step of the flow; `nxs sign-in` opens the connect page, and its `--stage` defaults to the build's ring; `nxs session request-pairing` prints the session's link and takes `--stage` (RFC 0011).
- **JSON output:** `nxs sync`'s `setup` object (`stage`, `account`, `account_identity`, `joined`, `way`, `rehomed`, `merged`, `space`, `stage_written`).
- **Error codes:** no new code; `validation`, `conflict`, `terminal_required`, `timeout`, `pairing_expired`, `pairing_declined` and `forbidden` in the cases above.
- **Stored formats:** `[sync] stage` in `nexus-flow.toml`; the collection `spaceOrigin` in the repository space; the collections `spaceMerge` and `spaceMergeRecord` in the repository space, with their indexes; `device.toml` unchanged; `sign-in.key` in a session's folder, once DPoP ships.
- **The connect URL:** its fragment's keys, `own` included, the loopback's `/callback` and `/pair`, `POST /pair` with its CORS answer, and the form of the four signed messages ("The signed messages"), a contract with manufakt.io, versioned by `v`. The session's link to `/connect/session`, its fragment's keys, and the form of the signed identity and its `id`, also versioned by `v`.
- **Browser package:** `openForPairing`, `waitForPairing` with `withdraw`, `handOver` and its `loopback-blocked`, `pairThroughRelay`, `requestPairing`, `pairingRequests`, and `spaces()` over the whole account, with `host`, `org` and `repo`; for a session that starts a project, the 0.7 pairing calls, `findRepositorySpaces`, `createRepositorySpace`, `addSession`, `signSessionAccount`, `discardPairing`, and the error codes of "manufakt.io's constraints for the page".
- **Library seam:** `Engine::origin()`, and the origin's parts on `ListedSpace`; nothing else new beyond the browser package; the setup reaches the SDK's pairing through the seam's existing pairing calls.

### Goal G4: reached when

The owner took these criteria as written (NXS-531, 2026-12-16); they go into `factory/GOALS.md` with a decision file:

1. **First machine.** On a Mac where nexus-flow was never set up, with the newest beta, `nxs init` and then `nxs sync` in a terminal set up sync through manufakt.io's staging relay: the menu offers staging, marks "your own URL" as not supported yet, and offers no prod; `nxs` opens manufakt.io's page, whose one screen shows the account, the consents and the one confirmation; the browser creates the person's account, `nxs` joins it, and the repository space moves into it, all in one tab; the run ends with the repository space synced, and the same browser shows the repository's tickets. Nothing is copied and no other command is run.
2. **Second machine.** On a second Mac of the same person, with the browser already paired, the same two commands end with that machine paired into the person's account and the repository synced, with no click after the confirmation.
3. **A browser not yet paired.** A person whose account exists, on a new machine and a browser not yet paired, is guided to confirm on one of their devices, and ends with both paired.
4. **Without a browser on the machine.** Over SSH, the printed URL, a pasted code and two typed words set up sync (part of G4, decided by the owner (NXS-531, 2026-12-16)).
5. **No one in the middle.** The tests show, for cases 1 to 3, that no invitation, pairing answer or key reaches the fake manufakt.io backend or broker, that a loopback message without a valid HMAC changes nothing, and that `nxs` refuses to join an account the backend names when the page's device holds another.
6. **A pm that runs for days.** A pm session on staging keeps syncing for at least 72 hours, through compactions, without a new device code, under the bridge or DPoP.
7. **Proven.** A test in CI runs the setup end to end against a fake manufakt.io and an in-process relay, as the guide's golden test does (NXS-466), for cases 1 to 3 and 5; and the owner runs cases 1, 2 and 6 on staging, cases 1 to 3 on Safari, Firefox and Arc (see "Risks to test").

Target date: Sunday, 2026-12-20, set by the owner on 2026-12-16 (NXS-529, `factory/GOALS.md`). The owner moved it to Tuesday, 2026-12-22, on 2026-12-17, for the flow in one tab (NXS-566).

## What it does not do

- **It pairs only where a person confirmed.** The person confirms once on manufakt.io's page; the browser and `nxs` then pair each other without a further click only because the invitation passed between them on the same machine. Every other path keeps the scan or the two typed words.
- **It serves one stage per device.** A device syncs every repository through one relay; a repository whose `nexus-flow.toml` names another stage is refused with `conflict` until the person signs out.
- **The browser is a device of the person's account.** It runs manufakt.io's connect page, which holds the fragment and pairs the devices, and it holds the account's keys as every device does (RFC 0001, "Members").
- **`host` and `version` on the page are what `nxs` sent.** The page cannot check them.
- **A browser that cannot reach `127.0.0.1`** from manufakt.io's page, such as one whose policy blocks loopback navigation as well as loopback requests, takes the path without a browser on the machine.
- **When the browser joins, the browser itself may ask.** Chrome and Firefox ask the person once per site whether manufakt.io may reach apps on the device. A browser that blocks the request, Safari as far as the sources show, takes the hand-off in a new tab with one more click (decided by the owner on 2026-12-17). `join=nxs`, the way of every person new to manufakt.io and the owner's step 7, takes neither.
- **One manufakt.io tab holds the browser's device database.** When `nxs` joins and the board is open in another tab, the person closes it first.
- **Moving a space into the account gives it a new id.** A `nexus-flow.toml` already pushed with the old id must be pushed again, and a space anyone else has seen never moves.
- **The first sync is all the setup runs.** Sync keeps running only where `nxs sync --watch` runs, as RFC 0001 has it.
- **Prod does not exist yet.** A stable build offers it; until manufakt.io's prod is up, the setup there fails at the broker's discovery with `io`.
- **Agent sessions sign in as RFC 0011 has it.** They keep its device code, confirmed on manufakt.io's page for a pm that pairs there, and their default stage may come from `nexus-flow.toml`. How long their sign-in lasts is in "Long-running sessions": central-infra shipped DPoP for `nexus-flow-agent` (CEN-99, 2026-12-16), and RFC 0011 now has it.
- **A session's repository is shown as the session sent it.** The page checks its form and whether the account holds a space of it, not that the session's checkout has that origin.
- **A session pairs on the page only on NoCentralDB 0.7.** Until the pin moves, pm sessions pair as RFC 0011 has it, and criterion 7 of G6 cannot be shown.
- **A second space can still arise.** A checkout whose `nexus-flow.toml` names no space, on a machine that lists the account's space only after 2 seconds, creates a space of its own, until NoCentralDB signals a complete list (NOC-1023).
- **It does not design G5.** Short-lived access that pm grants and renews for its role sessions through ad-hoc spaces is goal G5, which the owner has not prioritised.

### Risks to test

- **The loopback from the page.** A top-level navigation and a new tab from `https://app.<stage>.manufakt.io` to `http://127.0.0.1` work today in Safari, Chrome and Arc (manufakt.io, 2026-12-16), and local network access gates neither. The page's background request to the loopback is gated: by a permission in Chrome and Firefox, and by the mixed content rules in Safari as far as the sources show (see "The request to the loopback"). NXS-564 tests the request in Chrome, Firefox and Safari, and reports a blocked browser to pm rather than working around it. Leg 1's redirect, the same-tab navigation of `join=nxs`, the request of `join=browser` and its fallback are tested on Safari, Firefox and Arc before G4 counts as reached. The path without a browser on the machine is the fallback when a navigation is blocked.
- **Pairing in a real browser.** NoCentralDB's pairing calls build and run on wasm32, but no test yet pairs end to end in a real browser through a relay: NoCentralDB's TypeScript tests run against a fake core, and its bridge tests run natively. The browser package's first ticket adds such a test against an in-process relay, in a real browser.

## Migration

A device signed in with `nxs sign-in` keeps its sign-in: `device.toml` is unchanged, and `nxs sync` finds sync set up. A repository whose `nexus-flow.toml` names no stage gets one only when a device runs the setup there; nothing writes it otherwise.

A checkout on which `nxs init` ran keeps its space, and the setup moves or merges it as before. `nxs init` still works. A repository whose `nexus-flow.toml` names no `[sync] account` gets one when a device or a pm session finds or creates its space; a pm session that pairs on manufakt.io's page needs none in advance.

A browser that `nxs member add --role app --fingerprint` added before this RFC stays a member of the spaces it was added to, as a device of another account, with its `app` role record. Once the person paired the browser through the flow, the old member is stale: the person removes it with `nxs member remove <member>`, which `nxs member list` shows with role `app`. Nothing removes it on its own, since `nxs` cannot tell whether that browser database is still in use. The browser databases with a fresh identity behind those members (`manufaktio-<n>`, MAN-94, MAN-95) stay in the browser until manufakt.io retires them, once the browser is paired through the flow (MAN-90).

## Open questions

None. The owner answered them on 2026-12-16 (NXS-531), on 2026-12-17 (NXS-562), twice on 2026-12-22 (NXS-553, NXS-554) and on 2026-12-23 (NXS-603), and the answers are written into the text above and listed under "Decisions".

## Decisions

The owner answered the open questions on 2026-12-16 in NXS-531: questions 1 to 5, 7 and 8 in the comment of 11:23 UTC, "1. (a) / 2. ja / 3. ja / 4. ich stimme zu / 5. ja / … / 7. ja / 8. (b) mit (a)", and question 6, once pm had explained the flow, at 11:29 UTC: "Option (a) bei Frage 6".

- **The path without a browser on the machine is part of G4** ("Without a browser on this machine"; question 1, "(a)"). Why: the owner's step 4 names the terminal without a browser, and the path reuses RFC 0001's pairing by words. *Not taken:* a ticket after G4, as manufakt.io preferred for 2026-12-20; the broker's device grant for `manufaktio-desktop`.
- **`nxs sign-in` stays a verb** ("What becomes of `nxs init`, `nxs sign-in` and `nxs member add`"; question 2, "ja"). Why: the person needs only `nxs sync`, scripts keep `nxs sign-in`, and RFC 0011's sessions keep their verbs. *Not taken:* an alias of the setup; removing it.
- **The stage goes into `nexus-flow.toml` as `[sync] stage`** ("Where the choice is stored"; question 3, "ja"). Why: a stage name holds no secret and no private host, and it keeps a repository's members on one relay. *Not taken:* the stage only in `device.toml`.
- **A released build keeps to its ring, and a build from source offers both stages** ("Which endpoints a build offers"; question 4, "ich stimme zu"). Why: the owner's rule holds for every released build, and a developer who builds from `main` still reaches staging. *Not taken:* the ring for source builds too; `--stage` taking any stage.
- **The setup re-homes a space nobody else has seen** ("When the device already holds an account"; question 5, "ja"). Why: it keeps the owner's order of `nxs init` and `nxs sync`, and touches only such a space. *Not taken:* `nxs init` running the setup first; refusing with `conflict`.
- **The page asks one confirmation before it pairs, even when the browser is already paired** ("Leg 1: the sign-in", "Leg 2: the pairing"; question 6, "Option (a) bei Frage 6"). The page shows "Connect nxs on `<host>` to this account?", and after that click nothing more is clicked when `nxs` joins, the owner's step 7. Why: the person confirms what acts for them (GENESIS.md, principle 1), and a URL alone is not the person's confirmation. *Not taken:* a browser already signed in and paired going from the URL to the pairing without a click.
- **G4 is reached by the seven criteria as written** ("Goal G4: reached when"; question 7, "ja"), criterion 4 included, since question 1 is (a).
- **A long-running session's grant is bound to a key of the session (DPoP) and lasts 7 days of no use and 30 days in all; a cap of 7 days in all bridges until DPoP ships, if it is not there by 2026-12-20** ("Long-running sessions"; question 8, "(b) mit (a)"). Why: it ends the twice-daily code and keeps a token that leaks without the key worthless, with revocation where it is today. *Not taken:* a sign-in from the account through pm's certificate; the 12-hour cap.

- **One tab, one click: the browser carries a new account** (decided by the owner on 2026-12-17, approving the design of NXS-562). The menu is driven by the arrow keys, and the output shows one line per step ("Which endpoints a build offers", "The output"). The connect page shows one screen: the account, the confirmation, another account beside it, and the missing consents ("Leg 1: the sign-in"). A person new to manufakt.io gets their account created in the browser, which becomes its first device, and `nxs` joins it ("When the browser creates the account"). The repository space moves into the account when `nxs` joins (NXS-538). When the browser joins, the page hands its invitation to the loopback with a background request and keeps its wait, and withdraws the wait on `pagehide` ("Leg 2: the pairing"). Why: one tab and one click for every person new to manufakt.io, in every browser, with the security argument unchanged. *Not taken:* a wait that survives a reload, which NoCentralDB says needs a new key on the device and an owner decision there; the second tab for every browser that joins.

- **The request first, the browser's prompt where it asks, the new tab where it blocks** ("Leg 2: the pairing", "The request to the loopback"; decided by the owner on 2026-12-17, the answer "(a)" to the amendment's open question 1, through pm). When the browser joins, the page hands its invitation to the loopback with a background request. Chrome and Firefox let it through once the person allowed it in the browser's own prompt, once per site. A browser that blocks the request, Safari as far as the sources show, takes the hand-off in a new tab with one click. Why: the browser joins only in the rare case, a person whose account `nxs` already holds with a new browser, and the fallback exists and is tested. *Not taken:*
  - (b) also a wait at NoCentralDB that survives a reload, which needs a new key on the device, an owner decision there, and their work, and would move G4's date;
  - (c) the new tab in every browser, which costs the second tab and the click for everyone whose browser joins, to save a prompt.

- **A repository that moves keeps its first origin** ("The repository's origin in the space", "Who writes it"). Decided (owner, 2026-12-22): (a). The record stays as first written; a command to change it comes later. The owner's answer "(a)" in NXS-553, read by pm as accepting the section as written. Why: the label stays stable, a checkout whose `origin` is a fork never renames the project, and GitHub and GitLab forward a moved repository's old URL. *Not taken:* (b) `nxs sync` on a device overwriting the record when its checkout's origin has another key; (c) the same, only on a device that holds the admin role.

- **A copy merges only into a space the person's own account created** ("Which space it merges into"). Decided (owner, 2026-12-22): (a), the recommendation of open question 1 of the merge, in NXS-554: "Ich stimme den Empfehlungen zu." A teammate's space is not a candidate, and the setup stops with `conflict` as today. Why: the copy holds what the person wrote alone, and sharing it with people outside their account needs its own wording and tests. *Not taken:* (b) a space of another account as a candidate where the device's role is `owner` or `developer`, with the question naming how many members outside the account will see the copy; it can follow without a change of a stored format.
- **A copy whose origin matches no space keeps today's `conflict`** ("The order of the setup"). Decided (owner, 2026-12-22): (a), the recommendation of open question 2 of the merge, in NXS-554. Once the device paired beside the copy, the setup stops with `conflict` and nothing moves. Why: G6's criterion 5 asks for the existing space. *Not taken for NXS-554:* (b) the setup creating the space under the person's account and merging the copy into it, a re-home that keeps the content, which becomes a ticket of its own and needs no new stored format.
- **Withdrawn on 2026-12-23, replaced by "The merge runs without asking" below. The terminal asks once before the merge writes anything** ("What the person sees"). Decided (owner, 2026-12-22): (a), the recommendation of open question 3 of the merge, in NXS-554. Enter merges; `n` or Esc ends the setup with nothing moved. Why: the merge writes the copy into a space the person's sessions and agents read, cannot be taken back there, and the person confirmed only the pairing on the page. *Not taken:* (b) merging without asking, with the lines reporting it.
- **The manual script checks `nexus-flow.toml`, not the JSON** ("How it is proven on staging", step 4). Decided (owner, 2026-12-22): (a), in NXS-554: "1a, 2a". The script checks that `nexus-flow.toml` names the kept space id again. Why: asking `nxs sync` for JSON makes the terminal non-interactive, so the menu and the question would not appear, and the file names the space the copy works in from then on, which proves the same thing. *Not taken:* (b) keeping the JSON check and reading it through a second, non-interactive call, a script change that adds no assurance.
- **The account's spaces count as caught up after 2 seconds with no new space** ("The order of the setup"). Decided (owner, 2026-12-22): (a), in NXS-554: "1a, 2a". Every space the device holds is caught up and no new space has been listed for 2 seconds. A copy with content whose space is listed later merges at a later `nxs sync`, and a fresh copy gets a space of its own, with nothing lost. The rule gives way to NoCentralDB's signal that a member's list of spaces is complete (NOC-1023). Why: it ships G6's criterion 5 now, and the rare second space loses nothing. *Not taken:* (b) holding the merge until NoCentralDB has that signal, which costs days before G6 is due; (c) a longer wait, such as 10 seconds, which makes a second space rarer but not impossible and makes every setup slower.

- **G6 gains criterion 7: a cloud session starts a project, and the browser that accepts becomes the device** ("A cloud session starts a project"). Decided (owner, 2026-12-23, in pm's session, NXS-603): "Kriterium 7 in G6."; "Der Browser, über den die Kopplung stattfindet, wird zum Gerät, auch dann, wenn das Konto frisch erzeugt wurde." The session stays an agent, `pm`; the browser creates the repository space or takes the account's space of that origin, writes the origin and adds the session. Why: a project started in a cloud session is on none of the person's computers, and a session may not create a repository space. *Not taken:* a second stage of G6 after 2026-12-31, which pm offered.
- **`nxs init` folds into `nxs sync`** ("The space, found or created"). Decided (owner, 2026-12-23, NXS-603). Once paired, `nxs` finds the space `nexus-flow.toml` names, or else the account's space of the checkout's origin, and joins it; with none, it creates the space and writes `nexus-flow.toml`. Why: before pairing `nxs` cannot know whether the space exists, and after pairing it can look, so the person needs one command. *Not taken:* creating the space before pairing, which brings back the re-home and the merge on every second machine.
- **The choice of target stays** ("Which endpoints a build offers", "Where the choice is stored"). Decided (owner, 2026-12-23, NXS-603): "Die Auswahl des Stages muss bleiben, weil der Nutzer genauso gut ein eigenes Relay hosten kann." The menu keeps the manufakt.io stages and "Your own URL", which now asks for a relay's URL and goes on as `nxs sync --relay` does; the stage `nexus-flow.toml` names is preselected. Why: a person may host their own relay. *Not taken:* dropping the menu once `nxs init` folded into `nxs sync`.
- **The merge runs without asking** ("What the person sees"). Decided (owner, 2026-12-23, NXS-603): "Rückfrage entfällt". This replaces the decision of 2026-12-22 to ask once (open question 3 of the merge, (a)). The merge runs, reports what it copied afterwards, and the copy stays on the device as it was. Why: the candidates are the person's own spaces, nothing of the copy is lost, and the question cost a step on every second machine. *Not taken:* (a) of 2026-12-22, the question before the merge.
- **Fewer steps on the pairing paths** ("A browser that is not yet a device asks by itself", "A cloud session starts a project"). Decided (owner, 2026-12-23, NXS-603, against pm's flowchart of every pairing path). A browser that is signed in and not yet a device asks by itself. A pm session pairs on one page: its link carries the device code, the page shows code, repository and role, the person clicks once and types two words, and the broker's separate page, `nxs member requests`, the three words of `nxs account confirm-session` and `nxs member add --role pm` are not needed for it; the session takes its account from the page's signed identity. The two words stay wherever no local channel carries the invitation, and so do the sign-in and the consents once per account. The confirmation click on the loopback path stays (see "The confirmation click on the loopback path stays" below). Why: several steps followed already from the person's first command or link. *Not taken:* keeping the separate steps.

- **A project whose origin matches only a teammate's space stops with `conflict`** ("The space, found or created", "A cloud session starts a project", "Errors"). Decided (owner, 2026-12-23, NXS-603, 12:00 UTC: "Ich stimme den Empfehlungen zu"), the recommendation (a) of open question 1 of the amendment. `nxs sync` stops with `conflict` and the page declines the session's request, each naming the project and the account that created its space; nothing is created. Why: only a space of the person's own account is a candidate, as for the merge, and a shared project's checkout gets `nexus-flow.toml` from the teammate. *Not taken:* (b) adding the session or checkout to the teammate's space where the person's device is admin, which can follow without a change of a stored format; (c) a space of the person's own beside it, which gives one project two spaces in one account.
- **`nxs init` stays, for island mode and a space before any network, and is no longer a step of the flow** ("The space, found or created"). Decided (owner, 2026-12-23, NXS-603, 12:00 UTC: "Ich stimme den Empfehlungen zu"), the recommendation (a) of open question 2 of the amendment. Why: island mode and scripts keep working, its output contract stays, and the flow no longer needs it. *Not taken:* (b) removing it for a new `nxs sync --island`; (c) another name for `nxs sync`.
- **RFC 0011's way for a pm session stays beside the page** ("What becomes of `nxs init`, `nxs sign-in` and `nxs member add`"). Decided (owner, 2026-12-23, NXS-603, 12:00 UTC: "Ich stimme den Empfehlungen zu"), the recommendation (a) of open question 3 of the amendment. The device code on the broker's page, `nxs session request-pairing` with `[sync] account`, `nxs member requests` in a terminal and `nxs account confirm-session` stay, as the owner decided on 2026-12-12 (NXS-442). Why: it is built, and a developer who uses `nxs` alone keeps a way to pair pm. *Not taken:* (b) retiring it once the page works on staging.
- **The confirmation click on the loopback path stays** ("Leg 1: the sign-in"). Decided (owner, 2026-12-23, NXS-603, 12:00 UTC: "Ich stimme den Empfehlungen zu"), the recommendation (a) of open question 4, which pm put to the owner. This withdraws the first point of the owner's cut of 2026-12-23 ("Fewer steps on the pairing paths"); the decision of 2026-12-16 on one confirmation stays in force. *Not taken:* (b) the page going from the URL to the pairing without a click.
- **The session's page keeps one button before the two words** ("A cloud session starts a project"). Decided (owner, 2026-12-23, NXS-603, 12:00 UTC: "Ich stimme den Empfehlungen zu"), the recommendation (a) of open question 5, which pm put to the owner. The button confirms the device code, takes the consents the account still lacks, and replaces the broker's separate page. Why: the request can be posted only once the session is signed in, and the sign-in is granted only on the person's act on a page that names the session. *Not taken:* (b) confirming the code when the link is opened, with no act before the words.
- **The invitation way only while NOC-1004 is missing** ("If NOC-1004 is late: the invitation way"). Decided (owner, 2026-12-23, NXS-603, 12:00 UTC: "Ich stimme den Empfehlungen zu"), the recommendation (a) of open question 4 of the amendment. The page pairs by the session's invitation, carried in the link, with a fingerprint compared in place of two typed words, only if NOC-1004 is not in a NoCentralDB beta nexus-flow can pin by 2026-12-28, and the invitation way goes once NOC-1004 ships. Why: it shows criterion 7 by 2026-12-31 and keeps out everyone in the middle as the words do, since nothing is posted to the mailbox. *Not taken:* (b) criterion 7 waiting for NOC-1004; (c) the invitation way for good beside the words.
- **On a device that already holds the account, the space comes before the browser** ("The space, found or created", "When it runs"). Decided by the owner on 2026-12-23 (NXS-612, "Option (a)"). Why: without a space, the new account gives the relay nothing to serve the browser's wait from, and the setup ended in `timeout`; finding or creating the space first gives the same space, the same safety and no extra step. NXS-605 found it while building.

## History

- 2026-12-16: published as a draft in #530.
- 2026-12-16: G4's target date, Sunday, 2026-12-20, which the owner set (NXS-529), written into "Goal G4: reached when" and taken out of open question 7, in #530.
- 2026-12-16: the owner widened G4 (NXS-529): the security goal and its threat model ("Security goal and threat model"), long-running sessions with open question 8 ("Long-running sessions"), the account `nxs` joins taken from the page's device ("Leg 2: the pairing"), two more criteria for G4, and G5 named as out of scope, in #530.
- 2026-12-16: manufakt.io's review and NoCentralDB's answers written in: the fragment kept in `sessionStorage`, the broker session's account, signup and consents in the flow, the browser's invitation handed over in a new tab while its wait runs, one tab per database, the SDK on wasm32 from 0.6.0-beta.2, risks to test (the relay stays `sync.<stage>.manufakt.io`, as RFC 0001 has it), the retired browser databases, and manufakt.io's preference on open question 1, in #530.
- 2026-12-16: NoCentralDB's answers written in: an open wait is withdrawn (`wait.withdraw()`) when the new tab was blocked, on "Try again" and on `pagehide`; and "What it needs from NoCentralDB", in #530.
- 2026-12-16: the owner's answers to open questions 1 to 5, 7 and 8 (NXS-531) written into the text and "Decisions"; question 6 stays open, in #530.
- 2026-12-16: the owner's answer to open question 6 (one confirmation, NXS-531) written into the text and "Decisions"; no question stays open, in #530.
- 2026-12-16: the owner's decision that a session's access lasts as long as its container, and a new container is a new member (NXS-527), written into "Long-running sessions", in #530.
- 2026-12-16: the form of the signed leg 2 messages (key, `v` and `dir`, parameter order, signed input, signature, check), which manufakt.io asked for, written into "Leg 2: the pairing", in #530.
- 2026-12-16: decided by the owner's merge of #530, b5a02b2.
- 2026-12-16: the form of the pasted string, `nxs1.<state>.<code>`, which manufakt.io proposed for `/connect/code` (NXS-537, MAN-100), written into "Without a browser on this machine".
- 2026-12-16: central-infra's DPoP and 7-day bridge (CEN-99) are live, and RFC 0011 carries the longer sign-in, noted in "Long-running sessions" and "Decisions" (NXS-539).
- 2026-12-17: one tab, one click (NXS-562, the design the owner approved): the menu driven by the arrow keys and one line per step; one screen on the connect page; the account created in the browser for a person new to manufakt.io, with `own` in the connect URL; the repository space moving into the account (NXS-538); the browser's invitation handed to the loopback with `fetch`, with its CORS answer, the browsers' local network access rules and the new tab as the fallback; `--stage` without a terminal; what changes on the path without a browser on the machine; manufakt.io's parts named in one section; open question 1, on the browser's permission and Safari.
- 2026-12-17: the owner's answer to open question 1 (the request first, the browser's prompt, the new tab as the fallback; NXS-562) written into the text and "Decisions"; no question stays open.
- 2026-12-22: the repository's origin in the space (NXS-553, goal G6): which remote, how its URL is cut into host, org and repo and when two are the same, the collection `spaceOrigin`, who writes it and when existing spaces receive it, and what `spaces()` hands out; open question 1, on a repository that moves.
- 2026-12-22: the owner's answer to that question, (a), written into "Decisions" (NXS-553); no question stays open.
- 2026-12-22: a second copy of the project merges into the account's existing space (NXS-554, goal G6): when it runs and in which order, which space it merges into, what the person confirms, what moves and how ids, keys and authors are kept, what becomes of the copy, the collections `spaceMerge` and `spaceMergeRecord` that make it resumable, its safety, and mode 2 of the manual script; open questions 1 to 3.
- 2026-12-22: the owner's answers to those questions, (a) to each as recommended, written into "Decisions" (NXS-554); no question stays open.
- 2026-12-22: the owner's decisions on two points where the build departs from the text (NXS-554, "1a, 2a"), in #578. The manual script checks `nexus-flow.toml` instead of the JSON ("How it is proven on staging"). The account's spaces count as caught up after 2 seconds with no new space, until NoCentralDB signals a complete list (NOC-1023; "The order of the setup"). Both are written into "Decisions".
- 2026-12-23: criterion 7 of G6 and fewer steps (NXS-603): a cloud session starts a project on one page of manufakt.io, with the session's link, the account signed for the session, who writes what, what the session's `nxs sync` does and its errors; `nxs init` folds into `nxs sync`, which finds or creates the space; the menu's "Your own URL" asks for a relay; the merge runs without asking, replacing the decision of 2026-12-22; a browser that is not yet a device asks by itself; what manufakt.io, the browser package and NoCentralDB 0.7 bring; open questions 1 to 4; manufakt.io's constraints for the page (MAN-142, MAN-134, MAN-143) with their answers, and the browser package's calls for the one page; NoCentralDB's answers on roles in spaces at the accept (NOC-1004) and the invitation way while it is missing, the 0.7 dates, and no database in memory, in #585.
- 2026-12-23: the owner's answers to the amendment's open questions 1 to 4 and to pm's two questions on the confirmation click and the session page's button (NXS-603, "Ich stimme den Empfehlungen zu"), (a) to each, written into the text and "Decisions"; no question stays open, in #585.
- 2026-12-23: the encoding of the session's `sig` and `id` (base64url without padding) and the name of manufakt.io's read, `sessionAccountApi.take`, fixed for MAN-145, and the page reads the refusal's `kind`, as the package gives it today, not a `code`; a project whose only space is a teammate's is refused before the click and the session ends with `timeout` (MAN-145, NXS-603).
- 2026-12-23: `tickets` and `lastChange` on `HeldSpace`, and the refusal kind `not-admitted` with the relay options' `admission` function, as NXS-607 built them.
- 2026-12-23: the owner's answer to NXS-612: on a device that already holds the account, the space is found or created before leg 2.
- 2026-12-30: a committed `nexus-flow.toml` naming a space the device never held keeps its id: nothing moves, a device in an account holding the space syncs it, one in an account without it, joined or created, stops with `conflict`, and `nxs init` says the device does not hold the space yet (NXS-670).
