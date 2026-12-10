#!/usr/bin/env bash
# Rebuilds the golden v1 workspaces with v1's own binary at schema 9 (RFC 0008, "How the move is
# proven"; NXS-192). v1's crates are gone from v2, so the workspaces are written by the last stable
# v1 release, pinned here by version and sha256, and only the files the move reads are kept:
# `nxs/config.toml`, `nxs/replica.toml` and `nxs/db.sqlite` of each workspace (the folder is
# `nxs/` and not `.nxs/`, which the repository ignores). The signing key is never kept.
#
# Every workspace is built in a scratch repository with no git origin, under a scratch HOME, with
# fixed titles and bodies, so no fixture holds personal data. v1 gives every replica a new site,
# prefix and uuid, so a rebuild changes the reports too: after it, this script writes the expected
# reports again (`NXS_GOLDEN_BLESS=1`), and the diff of both goes into review.
#
# Usage: crates/migrate/tests/golden/build.sh   (from anywhere; needs curl, tar, git and cargo)

set -euo pipefail

VERSION=0.225.0
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) PLATFORM=linux-x86_64 SHA=e31cf4616803eb37bcb29999afdfb54dd3ba10881a4b18f685ffdc0830cbd3c8 ;;
  Linux-aarch64) PLATFORM=linux-aarch64 SHA=d4e296f31412ff1f7d59c954dffd437e66be9f1b2a0a4d8f13af64c8f54f9bff ;;
  Darwin-arm64) PLATFORM=darwin-aarch64 SHA=8d63d4e993a51784bd6a75362a51b7b22eb13110f144482489158956fb986cd5 ;;
  Darwin-x86_64) PLATFORM=darwin-x86_64 SHA=edc68e2bcca90651a06e8049b1f858cdb1e8d09142a87518bf8d89e924184ca0 ;;
  *) echo "no v1 $VERSION binary for $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

GOLDEN="$(cd "$(dirname "$0")" && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# v1's binary, checked against the pinned sha256, with `nxf` and `nxm` as v1's install links them.
ARCHIVE="nxf_${VERSION}_${PLATFORM}.tar.gz"
curl -fsSL -o "$SCRATCH/$ARCHIVE" \
  "https://github.com/nxsflow/nexus-flow/releases/download/v${VERSION}/${ARCHIVE}"
echo "$SHA  $SCRATCH/$ARCHIVE" | shasum -a 256 -c - >/dev/null
mkdir -p "$SCRATCH/bin"
tar -xzf "$SCRATCH/$ARCHIVE" -C "$SCRATCH/bin" nxs
ln -s nxs "$SCRATCH/bin/nxf"
ln -s nxs "$SCRATCH/bin/nxm"

export HOME="$SCRATCH/home" PATH="$SCRATCH/bin:$PATH" TZ=UTC
unset NXS_DB NXF_DB NXM_DB NXC_DB
mkdir -p "$HOME"
[ "$(nxs --version)" = "nxs $VERSION" ]

# A scratch repository for the workspace `$1`, entered.
start() {
  rm -rf "$SCRATCH/$1"
  mkdir -p "$SCRATCH/$1"
  cd "$SCRATCH/$1"
  git init -q -b main
}

# Keeps the files the move reads of the workspace `$1`, and checks v1 closed its database.
keep() {
  local nxs="$SCRATCH/$1/.nxs"
  if [ -e "$nxs/db.sqlite-wal" ] || [ -e "$nxs/db.sqlite-shm" ]; then
    echo "$1: v1 left its database open" >&2
    exit 1
  fi
  rm -rf "$GOLDEN/$1/nxs"
  mkdir -p "$GOLDEN/$1/nxs"
  cp "$nxs/config.toml" "$nxs/replica.toml" "$nxs/db.sqlite" "$GOLDEN/$1/nxs/"
}

# The id `nxf create --json` printed.
id() { sed -E 's/.*"id":"([^"]+)".*/\1/'; }

# board: flow and memory under `issue-tracker`, with every kind of op v1's CLI writes.
start board
nxs init --json --module flow --module memory --no-service >/dev/null
EPIC=$(nxf create --json --type epic --title "Offline mode" --description "Work without a network." --priority P1 | id)
FEAT=$(nxf create --json --type feature --title "Queue writes" --description "Keep writes until the network is back." \
  --priority P2 --parent "$EPIC" --design "A queue on disk." --dod "Writes survive a restart." | id)
BUG=$(nxf create --json --type bug --title "Crash on start" --description "The app stops at launch." --priority P0 | id)
CHORE=$(nxf create --json --type chore --title "Update the lockfile" --description "Bump the crates." --priority P3 \
  --due 2026-01-31T00:00:00Z --defer 2026-01-15T00:00:00Z | id)
DECISION=$(nxf create --json --type decision --title "Use SQLite" --description "One file per workspace." --priority P2 | id)
nxf update "$FEAT" --set title="Queue writes on disk" --set assignee=agent-a >/dev/null
nxf update "$CHORE" --set priority=P4 --set due= >/dev/null
nxf claim "$BUG" --assignee agent-b >/dev/null
nxf dep add "$FEAT" "$BUG" >/dev/null
nxf dep add "$CHORE" "$DECISION" >/dev/null
nxf dep remove "$CHORE" "$DECISION" >/dev/null
nxf mention add "$BUG" "$DECISION" >/dev/null
nxf contributes add "$DECISION" "$EPIC" >/dev/null
nxf label add "$BUG" crash >/dev/null
nxf label add "$BUG" ui >/dev/null
nxf label remove "$BUG" ui >/dev/null
nxf note add "$BUG" "Seen on Linux." >/dev/null
nxf note add "$BUG" "Fixed by a null check." >/dev/null
nxf close "$BUG" --reason "Fixed." >/dev/null
nxf close "$DECISION" --reason "Decided." >/dev/null
nxf archive "$DECISION" >/dev/null
nxm remember --key auth --introduction "How long tokens last" "Tokens expire after an hour." >/dev/null
nxm remember --key auth --introduction "How long tokens last" "Tokens expire after two hours." >/dev/null
nxm remember --key style --introduction "How we write" --category convention "Short sentences." >/dev/null
nxm remember --key old --introduction "A rule we dropped" "Squash every merge." >/dev/null
nxm classify style --scope project >/dev/null
nxm reorder style auth >/dev/null
nxm forget old >/dev/null
cd "$GOLDEN"
keep board

# empty: a workspace set up and never written to.
start empty
nxs init --json --module flow --module memory --no-service >/dev/null
cd "$GOLDEN"
keep empty

# personal-todo: a workspace under another plugin, which the move refuses.
start personal-todo
nxf init --json --plugin personal-todo >/dev/null
nxf create --json --type todo --title "Water the plants" --description "Every Monday." --priority later >/dev/null
cd "$GOLDEN"
keep personal-todo

# The expected reports, from the fixtures just built.
cd "$GOLDEN/../.."
NXS_GOLDEN_BLESS=1 cargo test -q -p nexus-flow-migrate --test golden
