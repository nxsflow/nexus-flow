#!/usr/bin/env bash
# The npm package of nexus-flow's browser package (NXS-496), as release.yml publishes it with every
# beta and stable. The package is the output of `wasm-bindgen --target web` for the crate
# `nexus-flow-browser` (crates/browser), plus what npm needs to publish it.
#
#   browser-package.sh dist-tag <version>
#       The npm dist-tag of a release version: `latest` for X.Y.Z, `beta` for X.Y.Z-beta.N,
#       `alpha` for X.Y.Z-alpha.N. Any other version is refused, so nothing is published under a
#       tag nobody chose.
#
#   browser-package.sh assemble <dir> <version>
#       Writes into <dir>, which holds wasm-bindgen's output, the package.json (name, version,
#       entry points, files, license, repository), the repository's LICENSE, a README, and
#       SHA256SUMS over every file of code and types the package ships. Refuses a directory
#       without the code, the wasm or the types, and a version with no dist-tag, before writing
#       anything.
#
#   browser-package.sh verify-pack <pack.json> <version>
#       Checks the listing `npm pack --dry-run --json` printed: the name, the version, every file
#       the package needs, and no file outside the package.
#
# tests/browser-package.test.sh tests every answer; install-sh-ci.yml runs it with shellcheck.
set -euo pipefail

NAME="@nexus-flow/browser"
STEM="nexus_flow_browser"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

die() { echo "::error::$*" >&2; exit 1; }

dist_tag() { # <version>
  local v="$1" core='(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)' n='[1-9][0-9]*'
  if [[ "$v" =~ ^${core}$ ]]; then echo latest
  elif [[ "$v" =~ ^${core}-beta\.${n}$ ]]; then echo beta
  elif [[ "$v" =~ ^${core}-alpha\.${n}$ ]]; then echo alpha
  else die "version '$v' is neither X.Y.Z, X.Y.Z-beta.N nor X.Y.Z-alpha.N: no npm dist-tag for it"
  fi
}

assemble() { # <dir> <version>
  local dir="$1" version="$2" f
  dist_tag "$version" >/dev/null
  for f in "$STEM.js" "${STEM}_bg.wasm" "$STEM.d.ts" "${STEM}_bg.wasm.d.ts"; do
    [ -s "$dir/$f" ] || die "$dir/$f is missing: is this wasm-bindgen's --target web output?"
  done

  # wasm-bindgen writes snippets/ only for a crate with inline JavaScript; ship it when it is there.
  local files=("$STEM.js" "${STEM}_bg.wasm" "$STEM.d.ts" "${STEM}_bg.wasm.d.ts")
  if [ -d "$dir/snippets" ]; then files+=("snippets/"); fi

  jq -n --arg name "$NAME" --arg version "$version" --arg stem "$STEM" \
    --argjson code "$(printf '%s\n' "${files[@]}" | jq -R . | jq -s .)" '{
      name: $name,
      version: $version,
      description: "nexus-flow in the browser: a member database in a Dedicated Worker, in memory or on OPFS, which syncs every space it holds and reads their tickets.",
      keywords: ["nexus-flow", "wasm", "browser", "local-first"],
      homepage: "https://nxsflow.com/",
      bugs: "https://github.com/nxsflow/nexus-flow/issues",
      repository: {type: "git", url: "git+https://github.com/nxsflow/nexus-flow.git", directory: "crates/browser"},
      license: "Apache-2.0",
      type: "module",
      main: ($stem + ".js"),
      module: ($stem + ".js"),
      types: ($stem + ".d.ts"),
      exports: {".": {types: ("./" + $stem + ".d.ts"), default: ("./" + $stem + ".js")},
                "./package.json": "./package.json",
                ("./" + $stem + "_bg.wasm"): ("./" + $stem + "_bg.wasm")},
      sideEffects: ["./snippets/*"],
      files: ($code + ["LICENSE", "README.md", "SHA256SUMS"])
    }' > "$dir/package.json"

  cp "$ROOT/LICENSE" "$dir/LICENSE"
  cat > "$dir/README.md" <<EOF
# $NAME

nexus-flow in the browser, built from the crate \`nexus-flow-browser\`
([crates/browser](https://github.com/nxsflow/nexus-flow/tree/main/crates/browser)) with
\`wasm-bindgen --target web\`. It opens a member database in a Dedicated Worker, syncs every space
it holds through a relay and reads their tickets, read-only.

\`\`\`js
import init, { openPersistent } from "$NAME";

await init();
const engine = await openPersistent("my-app"); // or openInMemory()
const { invitation, fingerprint } = engine.invitation();
// nxs member add <invitation> --role app --fingerprint <fingerprint>, on the person's device
await engine.sync({ spaceId, relayUrl, relayToken: async () => token }); // one space
await engine.sync({ relayUrl, relayToken: async () => token }); // every space it holds
const spaces = await engine.spaces(); // [{ spaceId, relayUrl, kind, name }]
const board = await engine.tickets(spaces[0].spaceId);
\`\`\`

\`openPersistent(name)\` keeps the database on OPFS and its keys in IndexedDB, both under
\`name\` (1 to 64 of \`a\`-\`z\`, \`0\`-\`9\`, \`-\` and \`_\`): after a reload the same name opens
the same member with the spaces and tickets it holds, and needs no new pairing. It opens in one
tab of the origin at a time: while one tab holds the database, an open in another rejects with
\`kind: "storage-failed"\`, and \`close()\` gives it back. A browser without OPFS, as a private
window of Firefox or Safari, rejects with \`storage-unavailable\`, and a database whose files
the browser dropped with \`storage-lost\`: pair the device again under a new name. Nothing falls
back to memory. \`openInMemory()\` keeps the database in memory: its keys and data go with the
worker, and a reload needs a new pairing.

\`tickets(spaceId)\` answers \`{ projects, unassigned }\`: the epics as projects, each with its
tickets, and the tickets of no epic, each a \`TicketItem\` (see \`$STEM.d.ts\`). They come in
the order \`nxs ticket list --sort rank\` gives, the order \`nxs ticket next\` ranks by: status,
claimed work first; the goal in focus; priority, an unset one after P4; type; due date; key. Each
ticket's \`rank\` is its position in that order across the whole space, 0 first, so a page sorts
the tickets of several projects into one lane by \`rank\`.

One engine serves every space its database holds: a device of the person's account is a member
of every space the account's devices administer, and the database syncs all of them through the
one relay the page gives \`sync\`. \`sync({ spaceId })\` waits for that space's membership to
arrive, then until it is caught up; \`sync()\` without \`spaceId\` waits until every space the
relay told the member of is caught up. \`tickets(spaceId)\` reads any space the database holds,
and \`onChange(listener)\` calls \`listener(spaceId)\` once for each space whose board a sync
changed.

\`spaces()\` lists the spaces the database holds, without the member's own account space, each
with the relay URL the page last gave \`sync\` (without the token), or \`null\` before a sync;
its \`kind\`, \`repository\`, \`coordination\` or \`ad-hoc\`, or \`null\` when not known; and its
\`name\`: a repository space's name as a coordination space the database holds records it, else
\`null\`.

The requests between the repositories of a group (RFC 0009) are read and decided in a
coordination space, for the repository the page names by its record's name, as
\`repositories(spaceId)\` lists it:

\`\`\`js
const incoming = await engine.requests(spaceId, "app", { direction: "incoming" }); // Request[]
const shown = await engine.request(spaceId, "app", incoming[0].key); // RequestDetail | null
// shown.transitions: what "app" may take now, such as ["accept", "decline"]
await engine.requestAccept(spaceId, "app", shown.key, "On it."); // comment optional
await engine.requestDecline(spaceId, "app", shown.key, "Out of scope."); // reason required
await engine.requestDone(spaceId, "app", shown.key); // comment optional
await engine.requestReopen(spaceId, "billing", shown.key, "Refunds are missing."); // reason required
await engine.requestComment(spaceId, "app", shown.key, "Which events?");
\`\`\`

The repository asked (the request's \`to\`) accepts, declines and marks done; the one that asks
(its \`from\`) reopens. \`requestDecline\` and \`requestReopen\` need a reason: an empty one
rejects with \`invalid\`. A move RFC 0009's table does not allow rejects with
\`kind: "request-transition-not-allowed"\`, the request's \`status\`, the \`transition\` asked for
and \`bySide\`, true when the move is the other side's. A request and each entry of its thread
name their author as a \`Person\`: its tag (\`name\`), \`role\` and \`memberKind\` (\`device\`
for a person's device, \`agent\` or \`subAgent\`), never a member id, so a page writes
"pm (yr)" or "owner". \`onChange\` names \`requests\` when a request was opened, changed its
status or got a comment.

\`SHA256SUMS\` holds the sha256 of every file of code and types in this package
(\`sha256sum -c SHA256SUMS\`). Licensed under Apache-2.0.
EOF

  # The checksums of the code and its types, every file under snippets/ included.
  (
    cd "$dir"
    {
      printf '%s\n' "$STEM.js" "${STEM}_bg.wasm" "$STEM.d.ts" "${STEM}_bg.wasm.d.ts"
      if [ -d snippets ]; then find snippets -type f; fi
    } | LC_ALL=C sort | while IFS= read -r f; do sha256sum "$f"; done > SHA256SUMS.tmp
    mv SHA256SUMS.tmp SHA256SUMS
  )
}

verify_pack() { # <pack.json> <version>
  local listing="$1" version="$2" name packed f fail=0
  name="$(jq -r '.[0].name' "$listing")"
  [ "$name" = "$NAME" ] || { echo "::error::the tarball's name is '$name', expected '$NAME'" >&2; fail=1; }
  packed="$(jq -r '.[0].version' "$listing")"
  [ "$packed" = "$version" ] || { echo "::error::the tarball's version is '$packed', expected '$version'" >&2; fail=1; }

  local paths
  paths="$(jq -r '.[0].files[].path' "$listing")"
  for f in package.json LICENSE README.md SHA256SUMS "$STEM.js" "${STEM}_bg.wasm" "$STEM.d.ts" "${STEM}_bg.wasm.d.ts"; do
    grep -qxF "$f" <<<"$paths" || { echo "::error::'$f' is missing from the tarball" >&2; fail=1; }
  done
  while IFS= read -r f; do
    case "$f" in
      package.json|LICENSE|README.md|SHA256SUMS|"$STEM.js"|"${STEM}_bg.wasm"|"$STEM.d.ts"|"${STEM}_bg.wasm.d.ts"|snippets/*) ;;
      *) echo "::error::'$f' is in the tarball but not part of the package" >&2; fail=1 ;;
    esac
  done <<<"$paths"
  [ "$fail" -eq 0 ] || exit 1
  echo "$NAME@$version packs as intended: $(wc -l <<<"$paths" | tr -d ' ') files"
}

case "${1:-}" in
  dist-tag)    [ "$#" -eq 2 ] || die "usage: $0 dist-tag <version>"; dist_tag "$2" ;;
  assemble)    [ "$#" -eq 3 ] || die "usage: $0 assemble <dir> <version>"; assemble "$2" "$3" ;;
  verify-pack) [ "$#" -eq 3 ] || die "usage: $0 verify-pack <pack.json> <version>"; verify_pack "$2" "$3" ;;
  *) die "usage: $0 dist-tag <version> | assemble <dir> <version> | verify-pack <pack.json> <version>" ;;
esac
