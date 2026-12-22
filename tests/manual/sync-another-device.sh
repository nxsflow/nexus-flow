#!/usr/bin/env bash
# Another device joins an existing account and syncs the project's existing space (NXS-585;
# goal G6; RFC 0012). Its twin for a fresh account is tests/manual/sync-new-account.sh (goal G4).
#
# A person runs this by hand on their own machine, with an account that already syncs the space a
# project's nexus-flow.toml names. It takes over every step that does not need them, and tells
# them the few that do:
#
#   1. downloads a release of nxs, checks its SHA-256, unpacks it into its own folder;
#   2. clones the project into a run folder with its own data directory, through direnv
#      (`PATH_add` for that release, `NXS_DATA_DIR`), so nothing touches the machine's other nxs
#      workspaces; it does NOT run `nxs init`;
#   3. runs `nxs sync`, which shows the menu and opens the browser: the person signs in there with
#      the EXISTING account, in a browser that is already a device of it (join=nxs);
#   4. checks that the space's tickets arrived (`nxs ticket next` lists at least one), creates one
#      ticket and syncs it, asks whether the first device shows it after its next `nxs sync`, and
#      writes a summary without codes or keys to paste into a report.
#
# Usage:
#   tests/manual/sync-another-device.sh <repository URL> [--version alpha|beta|<tag>]
#                               [--stage staging] [--base <dir>] [--mode join]
#
#   <repository URL>  what `git clone` takes: a project whose nexus-flow.toml names a space that
#              the person's account already syncs from another device.
#   --version  `alpha` (default): the newest alpha; `beta`: the newest beta; or a tag such as
#              v0.702.0-alpha.12.
#   --stage    the manufakt.io stage the menu should be used for; only printed, `nxs sync`
#              offers it. Default: staging.
#   --base     where the run's folder goes. Default: ~/nxs-e2e. Each run gets <base>/<run id>/
#              with `repo/` (the clone), `data/` (its nxs data directory) and the `.envrc`.
#   --mode     `join` (default, the only one built): the clone joins the existing space as it is.
#              `merge`, where the clone ran `nxs init` and has tickets of its own and the two
#              copies merge, waits on NXS-553 and NXS-554 and is refused until they land.
#
# Environment:
#   NXS_E2E_RELEASES         where releases are unpacked. Default: ~/.nxs-e2e/releases.
#
# Needs: bash, git, curl, shasum, tar, jq, direnv.
#
# No inbox is watched: an existing account that signs in from a browser that is already one of its
# devices gets no mail.
#
# A release without NXS-583 keeps the sign-in's keychain item per stage, not per data directory:
# with it, signing this device in replaces the sign-in that the machine's main nxs holds for the
# same stage. The script says so and asks before it starts; afterwards, `nxs sign-in` in a main
# workspace restores that one. A release with NXS-583 keeps the test data directory's sign-in apart.
set -euo pipefail

REPO="nxsflow/nexus-flow"

url=""
version="alpha"
stage="staging"
base="$HOME/nxs-e2e"
mode="join"

die() { printf '\n✗ %s\n' "$*" >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }
step_ok() { printf '  ✓ %s\n' "$*"; record "ok    $*"; }
step_bad() { printf '  ✗ %s\n' "$*"; record "FAIL  $*"; }
step_skip() { printf '  - %s\n' "$*"; record "skip  $*"; }
ask() { # ask <question> <default y|n>: 0 for yes
	local answer
	read -r -p "$1 " answer </dev/tty || answer=""
	answer="${answer:-$2}"
	case "$answer" in [yYjJ]*) return 0 ;; *) return 1 ;; esac
}

while [ $# -gt 0 ]; do
	case "$1" in
	--version) version="$2"; shift 2 ;;
	--stage) stage="$2"; shift 2 ;;
	--base) base="$2"; shift 2 ;;
	--mode) mode="$2"; shift 2 ;;
	-h | --help) sed -n '2,46p' "$0"; exit 0 ;;
	-*) die "unknown argument: $1 (see --help)" ;;
	*)
		[ -z "$url" ] || die "one repository URL only, not also $1 (see --help)"
		url="$1"
		shift
		;;
	esac
done

case "$mode" in
join) ;;
merge)
	die "--mode merge waits on NXS-553 (a space records its repository's origin URL) and NXS-554
  (a second copy of a project merges into the account's existing space); it is not built yet" ;;
*) die "unknown mode: $mode (join, or merge once NXS-553 and NXS-554 land)" ;;
esac
[ -n "$url" ] || die "give the repository URL of a project whose space your account syncs (see --help)"

for tool in git curl shasum tar jq direnv; do
	command -v "$tool" >/dev/null 2>&1 || die "this script needs $tool on PATH"
done

# The run id is today's date and five random characters, e.g. 20261221-k3f9x. It names the run's
# folder.
alphabet=abcdefghijklmnopqrstuvwxyz0123456789
suffix=""
for _ in 1 2 3 4 5; do suffix+="${alphabet:RANDOM%36:1}"; done
run="$(date +%Y%m%d)-$suffix"
mkdir -p "$base/$run"
dir="$(cd "$base/$run" && pwd -P)"
summary="$dir/summary.txt"
record() { printf '%s\n' "$*" >>"$summary"; }

# --- 1. The release -------------------------------------------------------------------------

say "1/5 The release"
case "$version" in
alpha | beta)
	tag="$(curl -fsSL "https://api.github.com/repos/$REPO/releases?per_page=30" |
		jq -r --arg kind "-$version." '[.[] | select(.tag_name | contains($kind))][0].tag_name')"
	[ -n "$tag" ] && [ "$tag" != "null" ] || die "no $version release found in $REPO"
	;;
*) tag="$version" ;;
esac
number="${tag#v}"
case "$(uname -s)" in
Darwin) os=darwin ;;
Linux) os=linux ;;
*) die "no release is built for $(uname -s)" ;;
esac
case "$(uname -m)" in
arm64 | aarch64) arch=aarch64 ;;
x86_64 | amd64) arch=x86_64 ;;
*) die "no release is built for $(uname -m)" ;;
esac
asset="nxf_${number}_${os}-${arch}.tar.gz"
releases="${NXS_E2E_RELEASES:-$HOME/.nxs-e2e/releases}"
mkdir -p "$releases"
bin="$(cd "$releases" && pwd -P)/$tag"

# The summary names the project by its URL without any user name or token in it.
shown_url="$(sed -E 's#^([a-z+]+://)[^/@]*@#\1#' <<<"$url")"
{
	printf 'nxs sync end-to-end test: another device joins an existing account\n'
	printf 'run      %s\n' "$run"
	printf 'release  %s (%s)\n' "$tag" "$asset"
	printf 'stage    %s\n' "$stage"
	printf 'mode     %s\n' "$mode"
	printf 'project  %s\n\n' "$shown_url"
} >"$summary"

if [ -x "$bin/nxs" ]; then
	step_ok "$tag is already unpacked in $bin"
else
	download="$(mktemp -d)"
	for file in "$asset" "$asset.sha256"; do
		curl -fsSL -o "$download/$file" "https://github.com/$REPO/releases/download/$tag/$file" ||
			die "could not download $file of $tag"
	done
	(cd "$download" && shasum -a 256 -c "$asset.sha256" >/dev/null) ||
		die "the SHA-256 of $asset does not match its .sha256: nothing was unpacked"
	step_ok "SHA-256 of $asset matches"
	mkdir -p "$bin"
	tar -xzf "$download/$asset" -C "$bin"
	rm -rf "$download"
fi
grep -q "$number" <<<"$("$bin/nxs" -V)" || die "$bin/nxs does not say it is $number"
step_ok "$("$bin/nxs" -V)"

# --- 2. The clone ---------------------------------------------------------------------------

say "2/5 The clone"
repo="$dir/repo"
data="$dir/data"
mkdir -p "$data"
if git clone -q "$url" "$repo"; then step_ok "cloned $shown_url"; else
	step_bad "git clone $shown_url"
	die "the repository could not be cloned"
fi
[ -f "$repo/nexus-flow.toml" ] ||
	die "the clone has no nexus-flow.toml: give a project whose space your account already syncs"
step_ok "the clone has nexus-flow.toml; nxs init is not run"
toml_stage="$(sed -nE 's/^[[:space:]]*stage[[:space:]]*=[[:space:]]*"([^"]*)".*/\1/p' "$repo/nexus-flow.toml" | head -n 1)"
if [ -n "$toml_stage" ] && [ "$toml_stage" != "$stage" ]; then
	printf '  ! nexus-flow.toml names the stage %s, not %s: the menu preselects %s\n' \
		"$toml_stage" "$stage" "$toml_stage"
fi

# The .envrc sits in the run folder, beside the clone, so the clone's worktree stays as cloned and
# an .envrc of the project's own is not loaded.
cat >"$dir/.envrc" <<EOF
# Written by tests/manual/sync-another-device.sh, run $run.
PATH_add "$bin"
export NXS_DATA_DIR="$data"
EOF
direnv allow "$dir"
in_repo() { (cd "$repo" && direnv exec "$dir" "$@"); }

found="$(in_repo sh -c 'cd "$(dirname "$(command -v nxs)")" && pwd -P')/nxs"
[ "$found" = "$bin/nxs" ] || die "in $repo, nxs is $found, not $bin/nxs: check direnv"
[ "$(in_repo sh -c 'printf %s "$NXS_DATA_DIR"')" = "$data" ] || die "NXS_DATA_DIR is not set in $repo"
step_ok "direnv puts $tag on PATH and NXS_DATA_DIR=$data"

cat <<EOF

  A release without NXS-583 keeps ONE sign-in per stage on this machine, whatever the data
  directory. If $tag is one, signing this device in to $stage replaces the sign-in your main
  nxs holds for $stage (for example in watch-bundestag). Afterwards, run
  \`nxs sign-in --stage $stage\` there.
EOF
ask "Go on? [y/N]" n || die "stopped before anything was signed in"

# --- 3. nxs sync ----------------------------------------------------------------------------

say "3/5 nxs sync: your part"
cat <<EOF

  1. nxs sync shows a menu: choose manufakt.io ($stage) with the arrow keys and Enter.
  2. The browser opens manufakt.io. Use a browser that is ALREADY a device of your account
     (one you used with it before), and sign in there with your EXISTING account: no new
     account, no sign-up. nxs joins the account through that browser (join=nxs).
     A browser that is no device of the account yet would make it join=both, which pairs
     through words confirmed in \`nxs member requests\` on a device: not what this run tests.
  3. Confirm in the browser whatever manufakt.io asks; nxs finishes in this terminal.

EOF
ask "Ready to start nxs sync? [Y/n]" y || die "stopped before nxs sync"
synced=yes
if in_repo nxs sync; then step_ok "nxs sync (setup, join)"; else
	rc=$?
	synced=""
	step_bad "nxs sync (setup, join), exit $rc"
fi

# --- 4. The space's tickets -----------------------------------------------------------------

say "4/5 The space's tickets"
if in_repo nxs sync --status; then step_ok "nxs sync --status"; else step_bad "nxs sync --status"; fi
in_repo nxs ticket next || true
if [ -z "$synced" ]; then
	# The device joined nothing, so no ticket can have arrived: no ticket and no question.
	step_skip "the space's tickets arrived (nxs sync did not finish)"
	step_skip "a ticket from this device reaches the first device (nxs sync did not finish)"
else
	next_json="$(in_repo nxs ticket next --json 2>/dev/null || true)"
	arrived="$(jq 'if type == "array" then length else 0 end' <<<"$next_json" 2>/dev/null || true)"
	[[ "$arrived" =~ ^[0-9]+$ ]] || arrived=0
	if [ "$arrived" -gt 0 ]; then
		step_ok "the space's tickets arrived: nxs ticket next lists $arrived"
	else
		step_bad "the space's tickets arrived: nxs ticket next lists none"
	fi

	title="E2E another device $run"
	key=""
	if key="$(in_repo nxs ticket create -q --title "$title" --type chore \
		--description "Created by tests/manual/sync-another-device.sh on a device that joined the account.")" &&
		[ -n "$key" ]; then
		step_ok "ticket created: $key $title"
	else
		step_bad "ticket create"
	fi
	if [ -n "$key" ]; then
		if in_repo nxs sync --timeout 120; then step_ok "nxs sync (the new ticket)"; else
			step_bad "nxs sync (the new ticket)"
		fi
		cat <<EOF

  On the FIRST device, the one that already synced this project, run:

      nxs sync
      nxs ticket show $key

EOF
		if ask "Does the first device show the ticket $key \"$title\" after its nxs sync? [y/n]" n; then
			step_ok "the first device shows the ticket from this device"
		else
			step_bad "the first device shows the ticket from this device"
		fi
	fi
fi
if [ -n "$(git -C "$repo" status --porcelain -- nexus-flow.toml)" ]; then
	printf '\n  nxs sync changed nexus-flow.toml in the clone (%s); it is not committed or pushed.\n' "$repo"
	record "note  nxs sync changed nexus-flow.toml in the clone"
fi

# --- 5. Sign out ----------------------------------------------------------------------------

say "5/5 Sign out"
if ask "Sign the test device out now (keeps the keychain free for your main nxs)? [Y/n]" y; then
	if in_repo nxs sign-out; then step_ok "nxs sign-out"; else step_bad "nxs sign-out"; fi
	printf '\n  Run "nxs sign-in --stage %s" in your main workspace to sign it in again.\n' "$stage"
fi

say "Done"
printf '  Summary (no codes or keys; paste it into your report): %s\n\n' "$summary"
cat "$summary"
