# RFC 0011: Agent sessions sign in headlessly

Status: Decided (2026-12-12)

This RFC designs how an agent session in a container without a browser, a key store or a cloud role signs in to manufakt.io, syncs through its token-gated relay, and joins the person's NoCentralDB account. It extends RFC 0001 ("Members", "Sync"), which leaves agent sessions on manufakt.io's relay open, and follows `factory/GENESIS.md`, "Architecture and stack" (every member syncs its spaces through a relay) and principle 1 (the person confirms what acts for them). Once it is decided, a coding ticket can build the device-code sign-in of a session, the session's relay function, pm's pairing request through the relay, and the help for finding stale session members; it also says what waits for NoCentralDB's member expiry.

## What it solves

pm and the sessions it starts run in containers such as Claude Code cloud sessions. They have no browser, no platform key store and no cloud identity. RFC 0001 lets them work, but not on manufakt.io's relay:

- **They cannot sign in.** `nxs sign-in` signs a device in through the system browser, and until now central-infra's broker offered no device authorization grant (RFC 0001, "Signing in to manufakt.io").
- **So they cannot reach manufakt.io's relay.** The relay accepts a connection only with a relay token from manufakt.io's backend, and the backend wants a broker bearer (RFC 0001, "A token-gated relay"). RFC 0001 says "a session does not sync through manufakt.io's relay yet" and leaves the way open (NXS-404).
- **pm's pairing needs copied text.** pm prints a pairing request, the person carries it to a device, and the device's response back to pm (RFC 0001, "Starting pm"). Each copy is a step where a person relays text between screens.

The owner asked on 2026-12-11 that agent sessions join a person's account without a browser (NXS-442). The parts now exist:

- **central-infra's broker** offers a public client for agent sessions, `nexus-flow-agent`, with the device-code grant only (CEN-72, decided by the owner on 2026-12-12, live on prod). A sign-in bound to the session's key lasts 7 days of no use and 30 days in all (CEN-99, live on prod since 2026-12-16; RFC 0012, "Long-running sessions").
- **manufakt.io's backend** accepts that client's bearer at `relayApi.token`, `relayApi.admission` and `relayApi.accountIdentity` (MAN-63, on staging).
- **NoCentralDB 0.5.0-beta.2**, the version `main` pins, has the request without a scan (NoCentralDB RFC 0019): a database waiting to be paired posts its invitation to the account's mailbox at the relay, and a device of the account accepts it after the person types two of its fingerprint words.
- **Member expiry** is not there: NoCentralDB's owner planned it for Q2 2027 (NOC-395, decided in NOC-916). Until then, a session that dies leaves its member behind, and someone removes it by hand.

The owner and the agents need from this design:

- **A session signs in with one confirmation by the person,** who sees on the broker's page which session asks.
- **No secret travels** between sessions, into the repository, the environment, a ticket or a log (GENESIS.md, "What it must never do").
- **A sign-in ends on its own,** after 7 days of no use and 30 days in all, and the person can revoke it sooner.
- **pm joins the person's account without copied text,** and holds a certificate, never the account key.
- **Stale session members can be found,** until NoCentralDB lets them lapse.

Out of scope:

- **Creating repository and coordination spaces from a session.** A device creates them (RFC 0001, "Creating and finding a space"; RFC 0009). A session that creates such a space would need an admission of its own, and this RFC designs none. pm's ad-hoc spaces are the one exception it has to settle (see "Admissions for pm's ad-hoc spaces"). A session that starts a project on none of the person's computers gets its repository space from the person's browser, which creates it (RFC 0012, "A cloud session starts a project").
- **A developer's device.** It keeps signing in through the browser (RFC 0001, "Signing in to manufakt.io").
- **How manufakt.io accepts a pairing request in its browser.** That is manufakt.io's side; this RFC names only `nxs`'s. The one page on which a pm session pairs is designed in RFC 0012 ("A cloud session starts a project").
- **The cloud environment's network.** A session reaches the broker, the backend and the relay only where its environment allows `id.<stage>.nxsflow.com`, `app.<stage>.manufakt.io` and `sync.<stage>.manufakt.io` (for prod without `<stage>.`). That is a setting of the environment, not of `nxs`.

## The design

### The steps, in order

For pm, the whole way from a fresh container to a member of the person's spaces:

1. `nxs session start --role pm --pairing` opens pm's member database for pairing, as RFC 0001 has it ("Starting pm").
2. `nxs sign-in --device --stage <stage>` asks the broker for a device code and prints the code and the page where the person confirms it.
3. The person opens the page, signs in to the broker as themselves, sees the session's name and confirms.
4. `nxs sign-in --device --wait` polls until the broker answers, keeps the tokens in the session's folder, sets the session's relay to the stage's relay, and asks the backend for the person's account identity.
5. `nxs session request-pairing` posts pm's invitation to the account's mailbox at the relay and prints pm's fingerprint as digits and words.
6. On a device of the account that is signed in to the same stage, the person runs `nxs member requests` (or accepts in manufakt.io's browser), types the two words it asks for, and the device pairs pm as an agent.
7. `nxs session request-pairing` receives the certificate and prints pm's certified invitation, which the device adds as RFC 0001's step 4 does: `nxs member add <invitation> --role pm`.

**On manufakt.io's page.** Steps 2 to 7 can also run as one (decided by the owner, 2026-12-23, NXS-603): `nxs session request-pairing` asks for the device code itself, at the stage `--stage` names (one the build offers, as for `nxs sync --stage`), else the one `nexus-flow.toml` names, else `prod`, and prints a link to manufakt.io's page `/connect/session`, which carries the code, the repository and the role. The person opens it, clicks once, and types two words; the page confirms the code, signs its account's identity for the session, and adds pm to the repository space, creating it for a project that has none. The broker's separate page, `nxs member requests`, `nxs account confirm-session` and `nxs member add --role pm` are not needed then. RFC 0012 designs the page, the link and why it is as safe ("A cloud session starts a project"); it needs NoCentralDB 0.7 (NXS-578). The steps above stay for a person who accepts in a terminal.

A role session (coder, legal, …) is pm's sub-agent, added by pm, and never paired into the account (RFC 0001, "Starting a role session"). It gets its sign-in from pm's grant, not from the person: the person confirms once per pm, never per role session (see "Role sessions sign in on pm's grant").

### Signing in with a device code

A session signs in to manufakt.io through central-infra's broker with the OAuth 2.0 device authorization grant (RFC 8628), as the broker's client `nexus-flow-agent` offers it (CEN-72).

**Asking for a code.** `nxs sign-in --device [--stage prod|staging]`, run as a session (`NXS_SESSION` names it), sends `POST <issuer>/oidc/device/auth`, form-urlencoded, with:

- `client_id=nexus-flow-agent`, a public client with no secret;
- `scope=app:api`, the only scope the client takes;
- `resource`, the stage's API resource (`https://app.manufakt.io/api` or `https://app.staging.manufakt.io/api`), sent explicitly although the broker defaults to it, so that `nxs` names the audience it relies on;
- `session_name`, which the broker's confirm page shows: `nxs session <role>[ <ticket>] on <host>`, for example `nxs session coder NXS-42 on runner-7f3a`, with control characters removed and cut to the broker's 64 characters. The role and ticket come from the session's role record, the host from the machine's host name.

It prints, and returns at once:

```json
{
  "stage": "staging",
  "session": "<session id>",
  "state": "waiting",
  "user_code": "ABCD-EFGH",
  "verification_uri": "https://id.staging.nxsflow.com/oidc/device",
  "verification_uri_complete": "https://id.staging.nxsflow.com/oidc/device?user_code=ABCD-EFGH",
  "expires_at": "2026-12-12T10:40:00Z"
}
```

`expires_at` is the code's end, 600 seconds after the broker issued it. The `device_code`, which turns into tokens once the person confirms, is never printed: it goes into the session's sign-in file (see "Where the tokens live"). A second `nxs sign-in --device` replaces a code that still waits.

Run without a session, `nxs sign-in --device` refuses with `validation` and says that a device signs in with `nxs sign-in` through its browser. The client is for agent sessions, and its confirm page names one.

**Showing the code.** The session shows the person `verification_uri` and `user_code`, or `verification_uri_complete`, in its own conversation with them. `nxs` prints the code to stdout only. It never writes it into a ticket, a decision, a status note or a log, and the factory's roles say so: a code that lapses in ten minutes is not a durable record, and whoever confirms it signs the session in as themselves.

**Waiting for the person.** `nxs sign-in --device --wait [--timeout <seconds>]` polls `POST <issuer>/oidc/token` with `grant_type=urn:ietf:params:oauth:grant-type:device_code`, the `device_code` and `client_id`, every `interval` seconds (5), and five seconds slower after each `slow_down`, as RFC 8628 asks. Without `--timeout`, it waits until the code ends. The answers:

| Broker answers | `nxs` |
| --- | --- |
| `authorization_pending` | polls again |
| tokens | keeps them, and prints the result below |
| `access_denied` with the `error_description` "account is not a member of the group required by the client" | fails with `forbidden`: the person is not a member of manufakt.io (`manufaktio:member`) |
| any other `access_denied` | fails with `sign_in_denied`: the person cancelled |
| `expired_token`, or no code waits | fails with `sign_in_expired`, and says to run `nxs sign-in --device` again |
| `invalid_grant` at the code's end, or a few seconds before it | fails with `sign_in_expired`, as for `expired_token` |
| `invalid_grant` earlier | fails with `forbidden`: the broker refused the code |

Two steps instead of one command that shows the code and waits, because an agent's tool shows a command's output only when the command ends, and the person must see the code while the wait runs. It matches `nxs device join --request` and `--answer` (RFC 0001).

Once signed in, `nxs` asks the backend `relayApi.accountIdentity` with the new access token, records the stage in the session's `member.toml`, sets the session's relay to the stage's relay, and prints:

```json
{
  "stage": "staging",
  "session": "<session id>",
  "state": "signed_in",
  "signed_in_until": "2026-12-12T22:31:00Z",
  "account_identity": "<64 lowercase hex digits, or null>"
}
```

`account_identity` is the person's account identity as the backend knows it, or `null` when it knows none or could not be read. A session never creates an account, whatever the answer: it is an agent or a sub-agent, and only a device holds an account key (RFC 0001, "Members"). `signed_in_until` is 7 days after the confirmation, by the session's clock, and each refresh moves it to 7 days after that refresh, at most 30 days after the confirmation; the broker does not return the cap, so the field is `nxs`'s estimate, and the broker's `invalid_grant` on refresh is what ends the sign-in.

`nxs sign-in --device` refuses with `conflict` when the session's `member.toml` already names a relay other than the stage's: a member database syncs through one relay (RFC 0001, "One relay per member database"), and spaces synced elsewhere would not be at manufakt.io's.

**The tokens.** The access token is a JWT (RS256, `typ` `at+jwt`) with the stage's API as audience, `scope` `app:api`, `client_id` `nexus-flow-agent` and the person as `sub`; it lasts 300 seconds. A refresh token comes with it, and no ID token. `nxs` keeps the access token until 60 seconds before it ends, then refreshes with `grant_type=refresh_token`.

**Refreshes are serialized.** The broker rotates the refresh token on every refresh, and reusing an old one revokes the whole chain. Several `nxs` processes of one session can run at once (a `nxs sync --watch` in the background and a command in the foreground), so every process that needs an access token:

1. takes an exclusive lock on `sign-in.lock` in the session's folder;
2. reads the sign-in file again, and uses its access token if it has at least 60 seconds left;
3. otherwise refreshes, writes the new tokens to a temporary file, syncs it to disk and renames it over the sign-in file;
4. releases the lock.

So one session refreshes at most once per access token, whatever runs in it. *Not taken:* a refresh in each process with the token it read (two processes would present the same refresh token, and the second would revoke the chain); one long-lived process that holds the tokens for the others (every command would need it running).

**How long a sign-in lasts.** `nxs sign-in --device` draws a key pair for the sign-in and binds the grant to it (DPoP, RFC 9449): the token request and every refresh carry a proof signed with that key, and the broker refuses a refresh without one. A bound sign-in lasts 7 days of no use and 30 days in all from the person's confirmation: each refresh moves its end out by 7 days, up to the 30. The access token stays a bearer token of 5 minutes, so manufakt.io's backend is unchanged (CEN-99, NXS-539). After that the broker refuses the refresh with `invalid_grant`, and `nxs` treats it as RFC 0001's lapsed sign-in: `nxs sync` fails with `sign_in_required`, and `nxs sync --status` reports `sign_in: "required"`. The session's member, its database and its local work stay as they are. pm runs steps 2 to 4 again, and the person confirms again; a role session's sign-in ends with the pm grant it came from, and pm passes it the new one. `nxs sync --status`, run as a session, also reports `signed_in_until`, so pm can ask the person before a sign-in ends rather than after.

**Revocation.** The person lists the agent sign-ins, by their session names, and revokes any of them at `<issuer>/oidc/agents`. After a revocation the refresh fails, which `nxs` reports as `sign_in_required`; the access token in hand lasts at most 5 more minutes, and a relay token already fetched at most until its own end (900 seconds). `nxs sign-out`, run as a session, revokes the refresh token at the broker's revocation endpoint (RFC 7009), `POST <issuer>/oidc/token/revocation`, form-urlencoded with `token=<refresh token>`, `token_type_hint=refresh_token` and `client_id=nexus-flow-agent`, and no client secret. It then removes the sign-in file and the `[manufaktio]` table from `member.toml`. `nxs session end` revokes the same way after its last sync, and removes the whole session folder, the sign-in file with it. As RFC 0001's `nxs sign-out` does for a device, a broker it cannot reach, or a revocation that fails, is no error: the local file goes either way, and the grant ends 7 days after its last refresh. central-infra expects a revoked refresh token to end the whole grant and remove it from `<issuer>/oidc/agents`; that is expected, not yet verified for `nexus-flow-agent`, and central-infra adds a test for it once `nxs sign-out` is built on it.

#### Where the tokens live

A container has no key store `nxs` can reach (RFC 0001, "Starting pm"), so a session keeps its sign-in in a file beside its member key file:

```
sessions/<session id>/
  member.keys    # the member's keys, as RFC 0001 has them
  member.toml    # its relay and last sync, and now [manufaktio] stage and signed_in_until
  sign-in.keys   # the device code while it waits, then the refresh token and the access token with its end
  sign-in.key    # the private key the grant is bound to (PKCS#8), drawn anew with each device code
  sign-in.lock   # the lock that serializes refreshes; empty
```

`sign-in.keys` and `sign-in.key` are created readable by the session's user alone, as the SDK creates `member.keys`, and hold nothing else. It is never written to the repository, the environment, a ticket or a log, and it dies with the container. Whoever reads both holds the person's manufakt.io sign-in for the session until it ends or is revoked, just as whoever reads `member.keys` holds the member key: the files' permissions are the only protection in a container, and the grant's end bounds what a copy is worth. A refresh token that leaks without `sign-in.key`, through a log, a transcript or a proxy, is worth nothing. A new `nxs sign-in --device` over a sign-in the file holds first revokes its refresh token at the broker (RFC 7009), best effort, so the replaced grant frees its slot at once; a revocation that fails does not stop the new code, and the output's `previous_revoked` says whether the broker took it (`null` when the file held no sign-in).

*Not taken:* the platform key store where one exists and the file otherwise (two places for the same thing, as RFC 0001 declines for the member keys, NEX-226); only in memory (each `nxs` command is a process of its own); an environment variable (shared by every session of the environment, and a cloud environment holds secrets only as headers its proxy adds).

### Reaching manufakt.io's relay

A signed-in session reaches manufakt.io's relay as a signed-in device does (RFC 0001, "A token-gated relay"): its relay function calls `relayApi.token` at the stage's backend with the session's access token as `Authorization: Bearer`, adds the relay token to the relay URL as `?access_token=`, keeps it until 60 seconds before it ends, and the SDK calls the function before each connect (`OpenOptions::relay_with`). manufakt.io's backend accepts bearers of `nexus-flow-agent` there and still refuses every other client it does not know (MAN-63). The relay's `$connect` gate is on for staging (MAN-52), so a connection without a token is refused there; `nxs` sends one on every stage.

The function is the one RFC 0001 describes, built from the session's sign-in file instead of the device's key store, and its answers are the same: a 401 refreshes once and tries again, a 403 or a refused refresh is `RelayError::SignInRequired`, a 500 or 503 is `RelayError::Unavailable`. A session that is not signed in, or has a sign-in of another stage, gives no token, as RFC 0001's function gives none to another relay.

`nxs sync --relay <url>` stays for a session that syncs through another relay; it then has no sign-in to manufakt.io.

#### Admissions for pm's ad-hoc spaces

pm creates an ad-hoc space for every role session it starts, and pm's own is created by the device that adds pm (RFC 0001, "Roles in a space"). A NoCentralDB relay creates any space, an ad-hoc one included, only for a creator its allowlist names, under an admission that holds, or as an account's one guest space (NoCentralDB RFC 0015; `ncdb-relay` 0.5.0-beta.2 checks every genesis this way). manufakt.io's relay admits by admission (RFC 0001, "Using manufakt.io's relay").

manufakt.io's backend gives an admission whatever client asks: a member's `nexus-flow-agent` bearer gets from `relayApi.admission` the same admission as a `manufaktio-desktop` bearer (manufakt.io, from the code on its `main`). The admission names the person's NoCentralDB identity, and the relay admits every genesis whose creator certificate is under that identity; it does not treat ad-hoc spaces differently. The condition is that pm creates each space under the person's identity and asks for the admission with that same identity. An agent's own, fresh identity is refused with 409 `RelayAdmissionOtherIdentity`, since manufakt.io keeps one identity per account (MAN-29).

The pairing above meets that condition before pm's first genesis. pm creates no space before it is paired, since its ad-hoc spaces are created when it adds a session, after step 7. Once paired, pm holds an agent certificate signed by the person's account key that carries the account's statement, and its identity is the person's (`nocentraldb` 0.5.0-beta.2: an agent's certificate carries the statement; `ncdb-relay` 0.5.0-beta.2 reads the creator's identity from that statement, not from its kind). So the SDK calls pm's admission function with the person's identity, and `nxs` fetches the admission from `relayApi.admission` with pm's bearer. manufakt.io's pm describes the condition as a creator certificate "as a device of the person's account". pm's certificate is an agent's, under the person's identity. manufakt.io adds no check of its own on member certificates: its relay is `ncdb-relay` unchanged, pinned in its `apps/relay/relay-pin.json`. That pin is 0.4.0-beta.2, not 0.5.0-beta.2, so the reading above holds for manufakt.io's relay only once its pin moves to `ncdb-relay` 0.5, a dependency a manufakt.io ticket owns. Whether a 0.4 relay accepts a 0.5 client and its agent certificates at all is asked of NoCentralDB.

A role session is a sub-agent: it holds no account, the SDK has no identity to ask for, and it creates no space.

**How many spaces.** An admission's `spaces` is a ceiling on how many spaces the identity has ever created on that relay, not a quota per admission or per period. A later admission replaces `until`, `spaces` and the key, and keeps the count of spaces already created; `until` bounds only when new spaces may be created, and spaces that exist keep working after it (NoCentralDB RFC 0015, "Admission tokens", "How the relay takes it"; `ncdb-relay`'s `admission.rs` and its conformance test `an_admission_is_recorded_and_replaced_with_its_count_kept`). manufakt.io's admission says 50 spaces and lasts 30 days (MAN-44, as nexflowit-app has it), so after 50 geneses under the person's identity the relay refuses the next with `not_allowed`, even under a fresh admission that again says 50; only an admission with a higher `spaces` lifts it. An agent's genesis counts against the person's identity, ad-hoc spaces count like any other, and spaces cannot be deleted before NoCentralDB brings space deletion (planned for Q2 2027 at the earliest), so the count never goes down.

The 50 are deliberate and in total: nexflowit-app's owner decided 50 spaces per identity (NEX-111), and manufakt.io adopts it, so MAN-44 stands. They are shared with the person's own spaces on their devices and in the browser: a new account already uses about 6, then one per area, and more where a second device duplicates them. One ad-hoc space per session does not fit: with two lanes of about three tickets a day each, on 22 working days, a repository run on agents starts about 130 role sessions and some 20 pm sessions a month, about 150 geneses, three times the whole ceiling.

#### One ad-hoc space per role

So sessions reuse their ad-hoc spaces. pm keeps one ad-hoc space per role in its repository, one for `coder`, one for `legal` and so on, and one for pm itself, which the device creates when it first adds a pm and every later pm reuses. When pm adds a role session, it adds the session as a reader of that role's space, writes the session's role record there, keyed by its member id, and writes the copies of the requests the session's tickets wait for there. It creates the space only when the repository has had no session of that role yet. When a session ends or pm archives it, pm removes it from the space and leaves the space for the next session of the role; `nxs member remove` no longer deletes the ad-hoc space it empties. A repository then creates about 2 to 4 ad-hoc spaces once, and about none a month after.

The cost: every session of a role reads the role records and request copies of the other sessions of that role that share the space. `nxs prime` still reads only its own record, by its member id (NXS-340), and the request copies are of the repository's own requests, which pm reads anyway. A session's own work stays in the repository space, as before.

*Not taken:* one ad-hoc space per session, RFC 0001's layout, which spends about 150 of the person's 50 spaces a month; an ad-hoc space per working copy, which a container's checkout does not outlive. If agent sessions ever need more spaces than reuse leaves, pm sends manufakt.io the expected number of spaces per person per month, for the owner to weigh against NEX-111.

### Joining the person's account without a scan

pm joins the person's account by NoCentralDB's request without a scan (NoCentralDB RFC 0019), in place of RFC 0001's copied pairing request and response. The copied way stays for a relay that holds no mailbox and for island mode.

**pm asks.** `nxs session request-pairing [--timeout <seconds>] [--stage <stage>]`, run as a pm session that waits to be paired and is signed in, calls the SDK's `request_pairing` with the person's account identity from `[sync] account` in the repository's committed `nexus-flow.toml`, which the desktop sync setup writes once its device is in the account and the file names no account, never over another one (RFC 0012; NXS-588), and the owner commits; never from the sign-in, so the relay and manufakt.io's backend cannot steer the session into another account. On manufakt.io's page, the identity comes instead from the page, signed for the session under a key only the session and the page hold, and must match `[sync] account` where the file names one (RFC 0012, "The account, signed for the session"). The backend's `relayApi.accountIdentity` must name the same account: a file that names none is `validation`, and a sign-in that names another account is `forbidden`, both before anything is posted. The SDK fetches the account's mailbox record from the relay, checks it against the identity, seals pm's invitation to the mailbox key and posts it. pm's database was opened as an agent for pairing, so the request asks to be paired as an agent, and the person's device shows it as one (`IncomingPairing::kind`, `PairKind::Agent`). The request lapses after 10 minutes, by the relay's clock.

The SDK keeps an open request in the process that posted it and not on disk, so the command runs until the request is answered, declined or lapsed. It prints JSON lines, one object per line, as `nxs request watch` does (RFC 0009): at once

```json
{"session":"<session id>","state":"waiting","fingerprint":"<60 digits>","fingerprint_words":["<32 words>"],"until":"2026-12-12T10:50:00Z"}
```

and once a device of the account accepted,

```json
{"session":"<session id>","state":"paired","member":null,"invitation":"ncdb-invite-…"}
```

the shape `nxs session complete-pairing` prints, with `state` added, and then

```json
{"session":"<session id>","state":"confirm","account_words":[{"position":1,"word":"<word>"},"…"],"next":"…"}
```

with the 32 fingerprint words of the account the session joined, numbered. An agent runs it as a background task and reads the first line while it waits. The session shows the person its fingerprint words in its own conversation with them.

On manufakt.io's page, run by a pm session that waits to be paired, the lines are these instead. First, at once, the link to show the person, with the device code when the session held no sign-in:

```json
{"session":"<session id>","state":"open","pair_url":"https://app.staging.manufakt.io/connect/session#v=1&…","user_code":"ABCD-EFGH","until":"2026-12-12T10:40:00Z"}
```

then `{"session":"<session id>","state":"signed_in","signed_in_until":"…"}` once the person clicked, when it asked for a code; then `waiting`, as above, with the `account_identity` the page signed and without the fingerprint fields, once the request is posted; then, once the page challenged it,

```json
{"session":"<session id>","state":"challenged","positions":[7,21],"words":["<word>","<word>"]}
```

whose two words the session shows the person; and last `{"session":"<session id>","state":"paired","member":"<member id>","spaces":["<space id>","…"]}`, with the spaces the page added it to. No `confirm` line follows: the session joined the account the page signed for it. The page's path is built on NoCentralDB 0.7 (NXS-578), which drops the fingerprint fields of a request on every path. When it fails:

| Case | Error code |
| --- | --- |
| The person declined | `pairing_declined` |
| The request lapsed, or `--timeout` ran out (the request is then withdrawn) | `pairing_expired` |
| The relay holds no mailbox for the account: no device of the account has followed its requests there yet | `not_found`, saying to open the requests on a device of the account once and ask again |
| The mailbox record does not hold for the identity | `forbidden`, and nothing is sealed |
| The session is not signed in, or the backend knows no account for the person | `sign_in_required`, or `not_found` saying that a device signs in first and creates the account |
| `nexus-flow.toml` names no `[sync] account`, or the sign-in names another account than it | `validation`, or `forbidden`; nothing is posted |
| A role session, or a pm that is already paired | `validation`: a role session is added by pm; or `conflict` |
| On manufakt.io's page: the checkout has no origin on a forge | `validation`, before the link is printed |
| On manufakt.io's page: no signed identity arrived before the code or the request ended | `timeout` |
| On manufakt.io's page: `nexus-flow.toml` names another account than the page signed | `forbidden`; nothing is posted |

**The person accepts.** On a device of the account that syncs through the same stage's relay, `nxs member requests [--decline]` follows the account's mailbox (`pairing_requests`). For each open request it shows the kind, the fingerprint as digits, never its words, when it lapses, and the two positions the SDK picked; the person types the two words from the session's conversation, and `nxs` pairs the session as an agent (`IncomingPairing::accept`). A wrong word names its position, never a word, and the request stays open. It is the one command that also answers a new device's request (RFC 0001, "Pairing through the relay"): it lists the open requests anywhere, as JSON without a terminal or with `--json`, and accepting or declining needs a terminal and refuses with `terminal_required` without one: the person, not an agent, confirms who joins their account (GENESIS.md, principle 1). It prints the paired member as JSON when it ends, `{member, kind, fingerprint, state: "paired"}`. manufakt.io's browser can accept the same request; how is manufakt.io's. A pm session that pairs on manufakt.io's page needs neither: the page takes its request and the two words (RFC 0012).

Only a device that holds the account key can follow the mailbox and accept; NoCentralDB refuses it on an agent. And the relay holds an account's mailbox record only once a device of the account has followed its requests there, so the first request of an account fails with `not_found` until the person has opened `nxs member requests` or manufakt.io's requests once.

**The person confirms the account.** Once per new session, after `paired`, the person checks that the session joined their account and no other (NXS-575). On a device of the account, `nxs account confirm-session` draws three distinct positions at random at that moment and asks, in a terminal, for the session's words at those positions; the session shows every word, so it cannot know which ones are asked. A match prints `{state: "confirmed"}`. A mismatch is `account_not_confirmed`, and the person stops the session and removes it from the account with `nxs member remove`. The answer stays on the person's device: nothing reports back over the account. Without a terminal, or with `--json`, it is `terminal_required`. manufakt.io's browser can run the same check; how is manufakt.io's. After manufakt.io's page, there is nothing to confirm: the session took its account from the page's signed identity before it posted (decided by the owner, 2026-12-23, NXS-603).

**pm joins its spaces.** Pairing an agent adds it to no space in 0.5.0-beta.2; only a paired device joins the spaces where the pairing device is admin. So the device then adds pm as RFC 0001's step 4 has it, `nxs member add <invitation> --role pm`, with the certified invitation `nxs session request-pairing` printed: admin of the repository space, writer of the coordination space, and pm's ad-hoc space with its role record. That invitation still travels as copied text, without a secret, until NoCentralDB lets the accepting device add the agent it paired (requirement R18 below). NoCentralDB's `accept(answers, { spaces: [{ space, role }] })` (NOC-1004, for 0.7) meets R18: the page adds pm to its spaces as it accepts, as admin of the repository space and reader of pm's ad-hoc space, and writes the `pm` role records after (RFC 0012, "Roles: nexus-flow's and NoCentralDB's"); `nxs member requests` can do the same once it accepts with `spaces`. While NOC-1004 is not there, the page pairs pm by its invitation, carried in the session's link, and adds it per space with `space.members.add(invitation, { role })` (RFC 0012, "If NOC-1004 is late: the invitation way"). pm holds its own member key and a certificate from the person's account, never the account key.

**Role sessions** need no pairing. pm adds each as its sub-agent, by the invitation the session hands it, as RFC 0001's "Starting a role session" has it; the session is a writer of the repository space and a reader of its ad-hoc space. To sync through manufakt.io's relay it signs in on pm's grant, below.

#### Role sessions sign in on pm's grant

The person confirms once per pm. pm passes its grant on to the role sessions it starts, and the person does not confirm them one by one (decided by the owner, 2026-12-12, NXS-442). The broker offers this as central-infra's CEN-75, decided by the owner on 2026-12-12 as central-infra's option (a2) with nexus-flow's refinements: each role session gets a grant of its own, which pm, not the person, confirms. No token travels between sessions, and the tokens keep their format and claims, so manufakt.io's `relayApi.token` takes a role session's bearer as it takes pm's.

1. **pm names its grant.** pm, signed in, fetches a non-secret id of its own grant from a new endpoint under `<issuer>/oidc/agents`, with its access token: `nxs sign-in --grant`, which prints `{stage, session, grant}`. The id grants nothing by itself, like a space id, so pm hands it to the role session with its task, the way the session learns its repository and ticket.
2. **The role session asks under pm's grant.** The role session runs `nxs sign-in --device --grant <id>`: its own device authorization request as `nexus-flow-agent`, as in step 2, naming pm's grant in a parameter of its own. It prints the same JSON as step 2, and the session hands pm its `user_code` along the path its invitation takes (RFC 0001, "Starting a role session").
3. **pm confirms.** pm runs `nxs sign-in --confirm <user_code>`, which confirms the code with pm's own valid token through a new endpoint. Only the pm whose grant the request names can confirm it.
4. **The role session receives its own tokens.** Its `nxs sign-in --device --wait` polls as in step 4 and keeps its own tokens in its own sign-in file.

The role session's grant belongs to the same account as pm's, has at most pm's scopes, and ends no later than pm's grant, and with its revocation. The broker checks the required group (`manufaktio:member`) on every refresh. A pm grant holds at most 20 active session grants. A request past the cap fails with a named OAuth error, which `nxs sign-in --device --grant` reports as `too_many_sessions`. Revoking a session's refresh token (RFC 7009) frees its slot at once, so `nxs sign-out` and `nxs session end` in a role session revoke it, as in "Revocation". `<issuer>/oidc/agents` lists the role sessions under their pm. The person gets one e-mail for each new pm grant, and a daily digest.

When pm signs in again after its grant ends, its new grant has a new id. pm hands the id to its running role sessions, and they sign in again under it; pm confirms, not the person.

The parameter that names pm's grant, the two new endpoints and the error past the cap are named in the broker's README for CEN-75. Until then the RFC names them by what they do; their names are filled in from CEN-75's contract. `nxs sign-in --grant` and `--confirm` are `nxs`'s own names. Until CEN-75 ships, a role session does not sync through manufakt.io's relay: its `nxs sync` there fails with `sign_in_required`, so the gap is never silent.

Ad-hoc spaces will play a part in how pm hands its grant on once NoCentralDB provides that function; this RFC designs nothing on top of them.

*Not taken* (decided by the owner): one device code per role session, which the person confirms for each session and again each time it ends; role sessions kept off manufakt.io's relay.

*Not taken:* pairing every role session into the person's account as an agent of its own (the person would accept a request for each, and RFC 0001's chain person, pm, coder would go); handing pm's bearer or relay token to the sessions it starts (a secret travelling between sessions, and every grant would carry pm's session name).

### The lifetime of a session member

A session member's certificate does not expire, and NoCentralDB 0.5.0-beta.2 has no members that lapse (RFC 0001, requirement R5). NoCentralDB's owner planned member expiry for Q2 2027 (NOC-395). Until then:

- **A session that ends cleanly removes itself.** `nxs session end` leaves every space its member holds, waits for its last writes, deletes its database and, with this RFC, its sign-in (RFC 0001, "Ending a session's member").
- **pm removes the role sessions it archives,** with `nxs member remove`, as RFC 0001 has it.
- **A pm member that died, and a role session pm never archived, stay** until the person removes them by hand with `nxs member remove <member>` on a device that is admin of the space. Nobody can sign as them: their keys died with the container.
- **Their sign-in ends on its own.** A dead session's broker grant ends 7 days after its last refresh, and 30 days after its confirmation at the latest, so a stale member cannot reach manufakt.io's relay for longer, even if a copy of its files survived.

**Finding stale session members.** `nxs member list --sessions` lists the members of the repository space that are sessions: pm (`agent`) and role sessions (`subAgent`). For each it gives, beside RFC 0001's row:

- `added`: when the member that added it wrote its `spaceMember` record;
- `session_name`: the name its sign-in showed on the broker's page, the same name `<issuer>/oidc/agents` lists, so the person can match a member with a grant;
- `stale`: why it may be stale, or `null` when nothing says so: `ticket_done` when the ticket of its role record is done, `replaced` for a pm member when a later pm member was added to the same space. The session that runs the command is never marked.

`nxs` cannot tell whether a session still runs: NoCentralDB does not say who wrote last (requirement R6), and a session that writes a heartbeat into a shared space would fill its log. So `stale` is a hint for the person, and `nxs` removes nothing on its own. The two fields come from the `spaceMember` record, which gains `added` and `session_name`; the member that adds a session writes them in the same step, and a session's `session_name` is the one its first `nxs sign-in --device` sent, which the session writes into its own record's copy in the repository space once it signs in (it is a writer there). Records written before this RFC have neither, and show `null`.

*Not taken:* a heartbeat record each session updates on sync (it writes to the shared log on every sync of every session); a flag that removes every stale member at once (the hint can be wrong, and a removal cannot be undone by the session it cuts off).

### What is built now, and what waits

**Built now,** on NoCentralDB 0.5.0-beta.2, CEN-72 and MAN-63:

- `nxs sign-in --device` and `--wait`, the session's sign-in file and its serialized refresh, `signed_in_until` in `nxs sync --status`, and `nxs sign-out` as a session;
- the session's relay function on manufakt.io's relay;
- `nxs session request-pairing`, and `nxs member requests` on the person's device;
- `nxs member list --sessions` with `added`, `session_name` and `stale`, and the two new fields of `spaceMember`.
- one ad-hoc space per role, reused by its sessions, on every relay, and `nxs member remove` keeping the ad-hoc space it empties.


**Waits for others:**

- **Member expiry (NOC-395, NoCentralDB R5).** Once a member can be added with an expiry or a lease, `nxs member add` gives session members one, and a session renews it while it runs; then a dead session lapses on its own, and `nxs member list --sessions` and the manual removal become a fallback. How the lease maps to the sign-in's end is designed when NoCentralDB's RFC for NOC-395 is decided, as a change to this RFC.
- **manufakt.io's relay on `ncdb-relay` 0.5** (a manufakt.io ticket), before pm's ad-hoc spaces are relied on there.
- **An agent paired through the mailbox lands in spaces (R18).** Until then, pm's certified invitation is copied to the device once.
- **A grant pm hands on to the sessions it starts** (central-infra's CEN-75, decided on 2026-12-12, being built): the broker's endpoints for pm's grant id and for pm's confirmation, the request's parameter that names pm's grant, and the error past the cap of 20; `nxs sign-in --grant`, `--device --grant` and `--confirm` follow its contract.

Creating repository and coordination spaces from a session stays out of scope: it needs an admission path for a session that this RFC does not design.

### Public surfaces this RFC brings

- **Commands:** `nxs sign-in --device [--stage prod|staging]`, `nxs sign-in --device --wait [--timeout <seconds>]`, `nxs sign-in --grant` (as pm), `nxs sign-in --device --grant <id>` (as a role session), `nxs sign-in --confirm <user_code>` (as pm), `nxs session request-pairing [--timeout <seconds>] [--stage <stage>]`, `nxs account confirm-session`, `nxs member requests [--watch] [--decline]`, `nxs member list --sessions`; `nxs sign-out` and `nxs session end` as a session also remove its sign-in.
- **JSON output:** `nxs sign-in --grant` (`stage`, `session`, `grant`); `nxs sign-in --device` (`stage`, `session`, `state: "waiting"`, `user_code`, `verification_uri`, `verification_uri_complete`, `expires_at`, `previous_revoked`); with `--wait` (`stage`, `session`, `state: "signed_in"`, `signed_in_until`, `account_identity`); `nxs session request-pairing`, JSON lines (`session`, `state: "waiting"`, `fingerprint`, `fingerprint_words`, `until`; then `session`, `state: "paired"`, `member`, `invitation`; then `session`, `state: "confirm"`, `account_words`, `next`; on manufakt.io's page `state: "open"` with `pair_url`, `user_code`, `until`, then `signed_in`, `waiting` with `account_identity`, `challenged` with `positions`, `words` and `next`, the sentence the session shows the person at once, unasked (NXS-649), and `paired` with `member` and `spaces`); `nxs account confirm-session` (`state: "confirmed"`); `nxs member requests` (`member`, `kind`, `fingerprint`, `state`); `nxs member list --sessions` (RFC 0001's row, plus `added`, `session_name`, `stale`); `nxs sync --status` as a session gains `signed_in_until`, `null` for a device and for a session not signed in.
- **Error codes:** `sign_in_denied`, `sign_in_expired`, `too_many_sessions`, `pairing_declined`, `pairing_expired`, `account_not_confirmed`, `terminal_required`; and `sign_in_required`, `forbidden`, `not_found`, `conflict` and `validation` in the cases above.
- **Library seam:** `Engine::request_pairing`, a stream of the same events `nxs session request-pairing` prints, and `Engine::pairing_requests`, the open requests on a device of the account with their accept and decline, so manufakt.io need not reach the SDK for them (the decision on CLI and library parity stays in force). The device-code sign-in stays in `nxs`, as RFC 0001's sign-in does, and reaches the seam through `Engine::with_relay`.
- **Stored formats:** `sessions/<session id>/sign-in.keys` and `sign-in.lock`; `[manufaktio] stage` and `signed_in_until` in a session's `member.toml`; the fields `added` and `session_name` of `spaceMember`, an additive change of the model; the session name `nxs` sends, `nxs session <role>[ <ticket>] on <host>`; `[sync] account` in `nexus-flow.toml`, 64 lowercase hex digits, which an agent session reads and the desktop sync setup writes into a file that names none (NXS-588).

### Changes to the decided RFCs

Once this RFC is decided, RFC 0001 changes in these places, each rewritten in a follow-up of its own as a decided RFC changes (`docs/rfc/README.md`, "How a decided RFC changes"):

- **"Sync", "Agent sessions on manufakt.io's relay":** the open paragraph and its reference to CEN-58 and NXS-404 give way to this RFC's design: a session signs in with a device code through `nexus-flow-agent` (CEN-72), and its relay function and backend calls are those of a device, with the session's bearer (MAN-63).
- **"Sync", "Signing in to manufakt.io":** "A machine without a browser has no way to sign in: the broker offers no device authorization grant to any client" becomes true of devices only; the broker offers the grant to `nexus-flow-agent`, for agent sessions. The *Not taken* on a device flow stays for devices.
- **"Sync", the table of stages:** a row for the session's client, `nexus-flow-agent` on both stages.
- **"Starting pm":** steps 1 to 3 gain the request without a scan through manufakt.io's relay (`nxs sign-in --device`, `nxs session request-pairing`, `nxs member requests`); the copied request and response stay for a relay without a mailbox and for island mode. "The person acts once per pm, when pm is paired, and never per session" (under "Members") stays: on manufakt.io's relay the person confirms pm's sign-in, and pm's grant signs in its role sessions.
- **"The role record":** `spaceMember` gains `added` and `session_name`.
- **"Ending a session's member":** `nxs session end` also removes the session's sign-in, and `nxs member list --sessions` helps the person find the members a dead session left behind until R5.
- **"Roles in a space", "Starting a role session", "The role record" and "Ending a session's member":** one ad-hoc space per role in the repository, plus one for pm, reused by every session of that role, in place of one per session; pm creates a role's space only for the repository's first session of that role, and `nxs member remove` keeps the ad-hoc space it empties (in place of NXS-372's deletion). The reason is the person's ceiling of 50 spaces (NEX-111, MAN-44).
- **"The local data on disk":** `sessions/<session id>/` gains `sign-in.keys` and `sign-in.lock`, and `member.toml` the session's `[manufaktio]` table.
- **"Public surfaces this RFC brings":** the commands, JSON fields, error codes, seam symbols and stored formats above.
- **"What nexus-flow needs from NoCentralDB":** R5 names NOC-395 and its plan for Q2 2027, and R18 joins the requests.
- **"What it does not do":** "A machine without a browser cannot sign in to manufakt.io" and "A session does not sync through manufakt.io's relay yet" are rewritten to this RFC's limits.

### What nexus-flow needs from NoCentralDB, central-infra and manufakt.io

**Met:**

- **A request without a scan** (NoCentralDB RFC 0019, 0.5.0-beta.2): `Account::request_pairing` on a database waiting to be paired, `Account::pairing_requests` with `IncomingPairing::accept` and `decline` on a device that holds the account key, a fingerprint as 60 digits and 32 words, two positions per request, and a lifetime of 10 minutes. The request of a database opened as an agent for pairing carries its kind, and the device pairs it as an agent.
- **A device-code client for agent sessions** (central-infra, CEN-72): `nexus-flow-agent`, scope `app:api`, `session_name`, codes of 10 minutes, rotating refresh tokens bound to the session's key by DPoP, lasting 7 days of no use and 30 days in all (CEN-99), grants listed and revocable at `<issuer>/oidc/agents`.
- **Revoking a grant from the session** (central-infra): `POST <issuer>/oidc/token/revocation` (RFC 7009) takes `nexus-flow-agent`'s refresh token without a client secret. That it ends the whole grant is expected, not yet verified; central-infra adds a test once `nxs sign-out` uses it.
- **The backend takes the session's bearer** (manufakt.io, MAN-63, on staging): `relayApi.token`, `relayApi.admission` and `relayApi.accountIdentity`.
- **Admissions for pm's ad-hoc spaces** (manufakt.io): `relayApi.admission` gives a `nexus-flow-agent` bearer the person's admission, and the relay admits pm's ad-hoc spaces under it, since pm creates them under the person's identity. manufakt.io's admission sets a ceiling of 50 spaces the identity may ever create, and lasts 30 days (MAN-44).

**Requests:**

- **Role sessions under pm's grant** (central-infra, CEN-75, decided on 2026-12-12 as option (a2) with nexus-flow's refinements): a non-secret id of pm's grant, a role session's own device request that names it, a confirmation only that pm can give with its own token, session grants bounded by pm's in account, scope, end and revocation, the group checked on every refresh, at most 20 per pm grant, revocation that frees a slot at once, the sessions listed under their pm, and an e-mail per new pm grant with a daily digest. Its names come with the broker's README.

- **R5. Members that lapse** (RFC 0001), now NoCentralDB's NOC-395, planned for Q2 2027.
- **R18. An agent paired through the mailbox lands in spaces.** Either the accepting device can add the agent it paired to its spaces with a role, or it receives the agent's certified invitation, so that pm's invitation need not be copied to the device. At 0.5.0-beta.2, pairing an agent adds it to no space, and `PairedThroughRelay` gives the device no invitation.
- **A request that outlives its process** (NoCentralDB). The SDK keeps an open pairing request in memory, so `nxs session request-pairing` must run until it is answered. Not needed to build this RFC; it would let the command return and a later one wait.
- **manufakt.io's relay pin moves to `ncdb-relay` 0.5** (manufakt.io): its relay runs `ncdb-relay` 0.4.0-beta.2, and this RFC's reading of how the relay takes pm's agent certificate is that of 0.5.0-beta.2. Whether a 0.4 relay accepts a 0.5 client is asked of NoCentralDB.

## What it does not do

- **pm cannot sign in without the person.** pm's sign-in needs the person to confirm a code within 10 minutes, and again when its grant ends, at the latest 30 days after the confirmation; a pm that runs for weeks asks about once a month. Its role sessions' sign-ins end with pm's grant.
- **Role sessions do not sync through manufakt.io's relay** until CEN-75 ships at the broker.
- **A role session that dies holds its slot.** Its refresh token died with it, so nobody revokes it; its slot among pm's 20 frees only when pm's grant ends, at most 30 days after the person confirmed it, or when the person revokes it at `<issuer>/oidc/agents`.
- **The code reaches the person through the session's conversation.** `nxs` does not deliver it. A session that cannot show text to the person cannot sign in.
- **A copy of `sign-in.keys` signs in as the session** until the cap or a revocation. Only the file's permissions protect it in a container, as they protect `member.keys`.
- **A process that dies in the middle of a refresh can end the sign-in.** When the broker has rotated the refresh token but the new one was not written yet, the next refresh presents the old one, the broker revokes the chain, and the session must sign in again.
- **`signed_in_until` is an estimate** by the session's clock. The broker's refusal is what ends the sign-in.
- **A revocation from the session is expected, not verified, to end the whole grant** until central-infra's test for `nexus-flow-agent` runs. A revocation that fails leaves the grant until it ends, 7 days after its last refresh.
- **A revocation is not immediate.** After the person or the session revokes a grant, the session keeps the access token it holds for up to 5 minutes and a relay token for up to 900 seconds. How long manufakt.io's relay keeps an open connection after its token ends is manufakt.io's.
- **pm's certified invitation is still copied once** to the device, until R18.
- **The first request of an account needs a device that has followed the mailbox.** Until a device of the account has opened its requests on manufakt.io's relay, the relay holds no mailbox, and the request fails with `not_found`.
- **`nxs session request-pairing` runs until it is answered,** up to 10 minutes, because the SDK keeps the request in memory.
- **On manufakt.io's relay, pm's agent certificate is read as `ncdb-relay` 0.5 reads it only once manufakt.io's relay pin moves to 0.5.** Until then its relay runs 0.4.0-beta.2, and whether that relay accepts a 0.5 client and pm's genesis is not known.
- **pm's ad-hoc spaces spend the person's lifetime ceiling.** Every genesis under the person's identity counts against their 50 spaces, for good, shared with their own spaces. Reuse keeps pm to a few per repository, but a person with many repositories and roles can still reach the ceiling; then pm's next ad-hoc space, and every space the person creates, stays refused, reported by `nxs sync` as `refused` with `not_allowed`.
- **Sessions of one role share an ad-hoc space,** so each reads the role records and request copies of the others.
- **Stale members stay until someone removes them,** until NOC-395. `nxs member list --sessions` gives hints, not certainty: it cannot see whether a session still runs.
- **Sessions do not create repository or coordination spaces** on manufakt.io's relay.
- **The cloud environment must allow the broker, the backend and the relay.** Where its network does not, the session has no way to sign in, and stays on another relay or in island mode.

## Migration

Nothing to migrate. A session's sign-in is new and lives in its own folder, which dies with the container. `spaceMember` gains two optional fields, an additive change of the model; records written before read them as `null`. Developers' devices keep signing in as before. Before a session pairs through the relay, the owner commits `[sync] account` to `nexus-flow.toml`; an `nxs` older than NXS-575 refuses a file with that key as one of a format it does not know, so every device of the repository updates `nxs` first.

## Open questions

None. The owner answered them on 2026-12-12 (NXS-442), and the answers are written into the text above.

## Decisions

- **A session signs in in two steps: `nxs sign-in --device` prints the code and returns, and `--wait` polls** ("Signing in with a device code"). Decided by the owner on 2026-12-12 (NXS-442, open question 1; for questions 1, 2 and 4 to 7 the owner took the recommendation of each, comment of 21:36 UTC: "Ich stimme den Empfehlungen zu"). Why: an agent's tool shows a command's output only when it ends, and the person must see the code while the wait runs; it matches `nxs device join --request` and `--answer`. *Not taken:* one command that prints JSON lines, the code first and the result last.
- **A session's sign-in lives in `sign-in.keys` in its folder, readable by its user alone** ("Where the tokens live"). Decided by the owner on 2026-12-12 (NXS-442, open question 2). Why: a container has no key store, the file has the same protection as `member.keys` and dies with the container, and each `nxs` command is a process of its own. *Not taken:* the tokens inside `member.keys`, whose format is the SDK's; the tokens only in a `nxs sync --watch` process that every other command would need.
- **pm fetches the admissions for its ad-hoc spaces from `relayApi.admission` with its own bearer** ("Admissions for pm's ad-hoc spaces"). Decided by the owner on 2026-12-12 (NXS-442, open question 4). Why: manufakt.io gives a `nexus-flow-agent` bearer the person's admission, and pm, paired into the person's account, creates its spaces under the person's identity. *Not taken:* the person's device creating each role's ad-hoc space, which keeps pm from starting a session of a new role on its own; no ad-hoc spaces on manufakt.io's relay, which leaves its role sessions without a role record.
- **The person accepts pm's pairing request with `nxs member requests` in a terminal, as well as in manufakt.io's browser** ("Joining the person's account without a scan"). Decided by the owner on 2026-12-12 (NXS-442, open question 5). Why: a developer who uses `nxs` alone can then pair pm through the relay, and only a person at a terminal confirms who joins their account. *Not taken:* only manufakt.io's browser accepting.
- **`nxs member list --sessions` shows `added`, `session_name` and a `stale` hint, and the person removes stale members by hand** ("The lifetime of a session member"). Decided by the owner on 2026-12-12 (NXS-442, open question 6). Why: `nxs` cannot tell whether a session still runs, so a hint can be wrong, and the person should look at each member before removing it. *Not taken:* `nxs member remove --stale`; only RFC 0001's `nxs member list`.
- **`nxs sign-in --device` runs only as a session** ("Signing in with a device code"). Decided by the owner on 2026-12-12 (NXS-442, open question 7). Why: `nexus-flow-agent` is the broker's client for agent sessions, its confirm page names a session, and a developer's device signs in through its browser. *Not taken:* allowing it on a headless developer machine.
- **Role sessions sign in on pm's grant; the person confirms once per pm** ("Role sessions sign in on pm's grant"). Decided by the owner on 2026-12-12 (NXS-442, open question 3, "die zweite Option"). Why: a person who confirms every role session, and again every 12 hours, becomes the bottleneck of the lanes, and RFC 0001 already has the person act once per pm. The broker offers it as central-infra's CEN-75, which the owner decided the same day as option (a2) with nexus-flow's refinements: pm hands a role session the non-secret id of its grant, the session asks for a grant of its own under it, and only that pm confirms it; no token travels between sessions. *Not taken:* one device code per role session; role sessions kept off manufakt.io's relay.
- **A new `nxs sign-in --device` revokes the sign-in it replaces** ("Where the tokens live"). Decided by pm on 2026-12-12 (NXS-457), following the owner's rule that revoking a refresh token frees its slot. Why: a replaced sign-in otherwise lives on at the broker until its 12-hour cap, though nothing uses it. *Not taken:* replacing the file without revoking; refusing a new code while a sign-in holds.
- **An agent session joins only the account `nexus-flow.toml` names, and the person confirms it on a device of the account** ("pm asks", "The person confirms the account"). Decided by the owner on 2026-12-19 (NXS-575, option (A)). Why: a cloud session has no terminal the person reaches, so its account is pinned by a file the relay and manufakt.io's backend cannot change, and checked on the person's own device at positions that device draws, with nothing reported back over the account. A sign-in that names another account is refused rather than ignored. *Not taken:* the identity from the sign-in; the person answering in the session's own terminal, which a cloud session lacks; the agent relaying the person's answer.
- **The desktop sync setup writes `[sync] account`** ("pm asks", "Public surfaces this RFC brings"). Decided by pm on 2026-12-20 (NXS-588). Why: the owner copied the identity by hand; the setup writes the account the device's own database holds once the device is in it, into a file that names none, so the relay and manufakt.io's backend still cannot choose it, and a file that names another account is never overwritten: the setup stops with `conflict` and the file stays as it was. *Not taken:* the identity the sign-in names; overwriting an account the file names.
- **The accepting screen shows the fingerprint as digits only, and `nxs member requests` is one command with RFC 0001's** ("The person accepts", "Public surfaces this RFC brings"). Decided by pm on 2026-12-12 (NXS-448), applying the owner's decision NOC-607, which the owner reaffirmed on 2026-12-12; it waits for the owner's approval of #482. Why: the person types two of the fingerprint words from the session's conversation, and a screen that shows the words beside the positions would let them be copied from the accepting device, which empties the check NOC-607 requires; and RFC 0001 and this RFC each defined `nxs member requests`. *Not taken:* the words beside the digits; `validation` without a terminal; two commands.

- **A pm session pairs on one page of manufakt.io** ("The steps, in order", "pm asks", "The person confirms the account", "pm joins its spaces"). Decided by the owner on 2026-12-23 (NXS-603, in pm's session). The session's link carries its device code, repository and role; the page confirms the code, signs its account's identity for the session, takes the request and the two words, and adds pm to its spaces, creating the repository space for a project that has none. On that path the broker's separate page, `nxs member requests`, the three words of `nxs account confirm-session` and `nxs member add --role pm` are not needed. Why: the person's own browser accepts into the person's account, and the session takes that account from a device of the person, which is what `[sync] account` and the three words secured. RFC 0012 designs it. *Not taken:* keeping the separate steps on manufakt.io's relay; the identity from the backend.

## History

- 2026-12-12: published as a draft in #476.
- 2026-12-12: the owner's answer to open question 3 (role sessions sign in on pm's grant) written into the text, in #476.
- 2026-12-12: the owner's decision on CEN-75 (option (a2): role sessions ask under pm's grant id, and pm confirms) written into "Role sessions sign in on pm's grant", in #476.
- 2026-12-12: the owner's answers to open questions 1, 2 and 4 to 7 (the recommendation of each) written into the text and "Decisions", in #476.
- 2026-12-12: decided by the owner (NXS-442), in #476.
- 2026-12-12: the accepting screen of `nxs member requests` shows the fingerprint as digits only (NOC-607), and the command is the one RFC 0001 also defines, listing anywhere and answering with `terminal_required` without a terminal, written into "The person accepts", "Public surfaces this RFC brings" and "Decisions", in #482 (NXS-448).
- 2026-12-12: a new `nxs sign-in --device` revokes the sign-in it replaces, with `previous_revoked` in its output (pm, NXS-457), in #488.
- 2026-12-16: a session's sign-in is bound to a key in `sign-in.key` by DPoP and lasts 7 days of no use and 30 days in all, replacing the 12-hour cap, as RFC 0012 ("Long-running sessions") decided and central-infra shipped (CEN-99), written into "How long a sign-in lasts", "Where the tokens live" and the places that named 12 hours (NXS-539).
- 2026-12-20: the owner's decision on NXS-575 (option (A): the account from `[sync] account` in `nexus-flow.toml`, confirmed with `nxs account confirm-session`) written into "pm asks", "The person confirms the account", "Public surfaces this RFC brings", "Migration" and "Decisions", in #561.
- 2026-12-20: the desktop sync setup writes `[sync] account` into a file that names none, never over another account (pm, NXS-588), written into "pm asks", "Public surfaces this RFC brings" and "Decisions", in #564.
- 2026-12-23: a pm session pairs on one page of manufakt.io (the owner, NXS-603), as RFC 0012 designs it: written into "Out of scope", "The steps, in order", "pm asks", "The person accepts", "The person confirms the account", "pm joins its spaces", "Public surfaces this RFC brings" and "Decisions", in #585.
