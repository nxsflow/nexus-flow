#!/usr/bin/env bash
# The sync setup end to end, on a fresh test account (NXS-584; goal G4; RFC 0012). Its twin for
# another device joining an existing account is a separate script (goal G6).
#
# A person runs this by hand on their own machine. It takes over every step that does not need
# them, and tells them the few that do:
#
#   1. downloads a release of nxs, checks its SHA-256, unpacks it into its own folder;
#   2. makes a test repository with its own data directory, through direnv
#      (`PATH_add` for that release, `NXS_DATA_DIR`), so nothing touches the machine's
#      other nxs workspaces;
#   3. runs `git init`, `nxs init` and creates one ticket;
#   4. names a new test address `<inbox>@qa.nxsflowmail.com` and watches that inbox through
#      email-test-infra's email-retriever Lambda, printing each code and link as mail arrives;
#   5. runs `nxs sync`, which shows the menu and opens the browser: the person signs up there
#      with the test address;
#   6. checks the result (`nxs sync --status`, `nxs ticket next`), asks whether manufakt.io
#      shows the ticket, and writes a summary without codes or keys to paste into a report.
#
# Usage:
#   tests/manual/sync-new-account.sh [--version alpha|beta|<tag>] [--stage staging] [--base <dir>]
#                            [--inbox <local part>] [--minutes <n>]
#
#   --version  `alpha` (default): the newest alpha; `beta`: the newest beta; or a tag such as
#              v0.702.0-alpha.12.
#   --stage    the manufakt.io stage the menu should be used for; only printed, `nxs sync`
#              offers it. Default: staging.
#   --base     where the run's folder goes. Default: ~/nxs-e2e. Each run gets <base>/<run id>/
#              with `repo/` (the test repository) and `data/` (its nxs data directory).
#   --inbox    the local part of the test address. Default: the run id, today's date and five
#              random characters (20261221-k3f9x). A new one per run,
#              so the account is new and the inbox holds no older mail.
#   --minutes  how long the inbox is watched. Default: 20.
#
# Environment:
#   NXS_E2E_AWS_PROFILE      the AWS profile that may invoke email-test-infra's Lambda. Default:
#                            testmail-infra. The test repository's .envrc exports it as
#                            AWS_PROFILE. When it is not signed in, the script runs
#                            `aws sso login` for it.
#   NXS_E2E_EMAIL_RETRIEVER  the Lambda's name or ARN. Default: found in eu-west-1 by the name
#                            email-retriever.
#   NXS_E2E_RELEASES         where releases are unpacked. Default: ~/.nxs-e2e/releases.
#
# Needs: bash, git, curl, shasum, tar, jq, direnv; aws for the inbox.
#
# A release without NXS-583 keeps the sign-in's keychain item per stage, not per data directory:
# with it, signing the test account in replaces the sign-in that the machine's main nxs holds for
# the same stage. The script says so and asks before it starts; afterwards, `nxs sign-in` in a main
# workspace restores that one. A release with NXS-583 keeps the test data directory's sign-in apart.
set -euo pipefail

# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$(dirname "$0")/lib.sh"

REPO="nxsflow/nexus-flow"
MAIL_DOMAIN="qa.nxsflowmail.com"
MAIL_REGION="eu-west-1"

version="alpha"
stage="staging"
base="$HOME/nxs-e2e"
inbox=""
minutes=20

die() { printf '\n✗ %s\n' "$*" >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }
step_ok() { printf '  ✓ %s\n' "$*"; record "ok    $*"; }
step_bad() { printf '  ✗ %s\n' "$*"; record "FAIL  $*"; }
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
	--inbox) inbox="$2"; shift 2 ;;
	--minutes) minutes="$2"; shift 2 ;;
	-h | --help) sed -n '2,46p' "$0"; exit 0 ;;
	*) die "unknown argument: $1 (see --help)" ;;
	esac
done

for tool in git curl shasum tar jq direnv; do
	command -v "$tool" >/dev/null 2>&1 || die "this script needs $tool on PATH"
done

# The run id is today's date and five random characters, e.g. 20261221-k3f9x. It names the run's
# folder and, unless --inbox says otherwise, the test address.
alphabet=abcdefghijklmnopqrstuvwxyz0123456789
suffix=""
for _ in 1 2 3 4 5; do suffix+="${alphabet:RANDOM%36:1}"; done
run="$(date +%Y%m%d)-$suffix"
inbox="${inbox:-$run}"
grep -Eq '^[a-zA-Z0-9._%+-]{1,64}$' <<<"$inbox" ||
	die "the inbox '$inbox' is no local part the inbox can hold (letters, digits, . _ % + -)"
address="$inbox@$MAIL_DOMAIN"
mkdir -p "$base/$run"
dir="$(cd "$base/$run" && pwd -P)"
summary="$dir/summary.txt"
record() { printf '%s\n' "$*" >>"$summary"; }
# What nxs sync prints to stderr, kept in the run folder; the summary names only its code and text.
sync_err="$dir/sync-stderr.txt"

# --- 1. The release -------------------------------------------------------------------------

say "1/6 The release"
case "$version" in
alpha | beta)
	tag="$(curl -fsSL "https://api.github.com/repos/$REPO/releases?per_page=30" |
		jq -r --arg kind "-$version." '[.[] | select(.tag_name | contains($kind))] | sort_by(.published_at) | last | .tag_name')"
	if [ -z "$tag" ] || [ "$tag" = "null" ]; then die "no $version release found in $REPO"; fi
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

{
	printf 'nxs sync end-to-end test\n'
	printf 'run      %s\n' "$run"
	printf 'release  %s (%s)\n' "$tag" "$asset"
	printf 'stage    %s\n' "$stage"
	printf 'address  %s\n\n' "$address"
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

# --- 2. The test repository -----------------------------------------------------------------

say "2/6 The test repository"
profile="${NXS_E2E_AWS_PROFILE:-testmail-infra}"
repo="$dir/repo"
data="$dir/data"
mkdir -p "$repo" "$data"
git -C "$repo" init -q
cat >"$repo/.envrc" <<EOF
# Written by tests/manual/sync-new-account.sh, run $run.
PATH_add "$bin"
export NXS_DATA_DIR="$data"
export AWS_PROFILE="$profile"
EOF
direnv allow "$repo"
in_repo() { (cd "$repo" && direnv exec "$repo" "$@"); }

# shellcheck disable=SC2016 # the inner sh expands these, in the clone's direnv environment
found="$(in_repo sh -c 'cd "$(dirname "$(command -v nxs)")" && pwd -P')/nxs"
[ "$found" = "$bin/nxs" ] || die "in $repo, nxs is $found, not $bin/nxs: check direnv"
# shellcheck disable=SC2016 # the inner sh expands these, in the clone's direnv environment
[ "$(in_repo sh -c 'printf %s "$NXS_DATA_DIR"')" = "$data" ] || die "NXS_DATA_DIR is not set in $repo"
step_ok "direnv puts $tag on PATH and NXS_DATA_DIR=$data"

cat <<EOF

  A release without NXS-583 keeps ONE sign-in per stage on this machine, whatever the data
  directory. If $tag is one, signing the test account in to $stage replaces the sign-in your main
  nxs holds for $stage (for example in watch-bundestag). Afterwards, run
  \`nxs sign-in --stage $stage\` there.
EOF
ask "Go on? [y/N]" n || die "stopped before anything was signed in"

# --- 3. nxs init and a ticket ---------------------------------------------------------------

say "3/6 nxs init and a ticket"
title="E2E sync test $run"
if in_repo nxs init; then step_ok "nxs init"; else step_bad "nxs init"; die "nxs init failed"; fi
if in_repo nxs ticket create --title "$title" --type chore \
	--description "Created by tests/manual/sync-new-account.sh to check the sync setup end to end."; then
	step_ok "ticket created: $title"
else
	step_bad "ticket create"
	die "the ticket could not be created"
fi

# --- 4. The inbox ---------------------------------------------------------------------------

say "4/6 The inbox $address"
retriever="${NXS_E2E_EMAIL_RETRIEVER:-}"
watcher=""
aws_() { aws --profile "$profile" "$@"; }

if ! command -v aws >/dev/null 2>&1; then
	printf '  ! no aws CLI: the inbox is not watched. Read the mail at https://%s instead.\n' "$MAIL_DOMAIN"
else
	if ! aws_ sts get-caller-identity >/dev/null 2>&1; then
		printf '  AWS profile "%s" is not signed in: running aws sso login\n' "$profile"
		aws sso login --profile "$profile" || true
	fi
	if aws_ sts get-caller-identity >/dev/null 2>&1; then
		step_ok "AWS profile $profile is signed in"
	else
		printf '  ! AWS profile "%s" still cannot sign in\n' "$profile"
	fi
	if [ -z "$retriever" ]; then
		retriever="$(aws_ lambda list-functions --region "$MAIL_REGION" \
			--query "Functions[?contains(FunctionName, 'email-retriever') || contains(FunctionName, 'emailretriever')].FunctionName | [0]" \
			--output text 2>/dev/null || true)"
	fi
	if [ -z "$retriever" ] || [ "$retriever" = "None" ]; then
		printf '  ! no email-retriever Lambda found in %s with profile "%s":\n' "$MAIL_REGION" "$profile"
		printf '    set NXS_E2E_AWS_PROFILE or NXS_E2E_EMAIL_RETRIEVER. Read the mail at https://%s instead.\n' "$MAIL_DOMAIN"
		retriever=""
	fi
fi

watch_inbox() {
	# Each invocation polls 110 s and sees the mail of the last 120 s, so back-to-back invocations
	# miss nothing. A message is shown once, by its id.
	local until=$(($(date +%s) + minutes * 60)) out="$dir/.mail.json" seen="$dir/.mail-seen" n=0
	: >"$seen"
	while [ "$(date +%s)" -lt "$until" ]; do
		if ! aws_ lambda invoke --region "$MAIL_REGION" --function-name "$retriever" \
			--cli-binary-format raw-in-base64-out --cli-read-timeout 200 \
			--payload "{\"prefix\":\"$inbox\",\"timeoutMs\":110000}" "$out" >/dev/null 2>&1; then
			printf '\n  ! [inbox] the Lambda could not be invoked; retrying in 10 s\n'
			sleep 10
			continue
		fi
		[ "$(jq -r '.found' "$out")" = "true" ] || continue
		local id
		id="$(jq -r '.email.messageId' "$out")"
		# The newest mail of the last 120 s comes back at once on every call until it ages out, so a
		# mail already shown waits a little instead of invoking the Lambda in a tight loop.
		if grep -qxF "$id" "$seen"; then sleep 5; continue; fi
		printf '%s\n' "$id" >>"$seen"
		n=$((n + 1))
		jq -r '.email.text // ""' "$out" >"$dir/mail-$n.txt"
		printf '\n  ┌─ [inbox] mail %d for %s\n' "$n" "$address"
		printf '  │ from     %s\n' "$(jq -r '.email.from' "$out")"
		printf '  │ subject  %s\n' "$(jq -r '.email.subject' "$out")"
		grep -Eo '(^|[^0-9])[0-9]{6,8}([^0-9]|$)' "$dir/mail-$n.txt" | tr -cd '0-9\n' | sort -u |
			sed 's/^/  │ code     /' || true
		grep -Eo 'https://[^][ <>")]+' "$dir/mail-$n.txt" | sort -u | sed 's/^/  │ link     /' || true
		printf '  └─ full text: %s\n' "$dir/mail-$n.txt"
	done
}

if [ -n "$retriever" ]; then
	watch_inbox &
	watcher=$!
	trap '[ -n "$watcher" ] && kill "$watcher" 2>/dev/null || true' EXIT
	step_ok "watching the inbox for $minutes minutes"
fi

# --- 5. nxs sync ----------------------------------------------------------------------------

say "5/6 nxs sync: your part"
cat <<EOF

  1. nxs sync shows a menu: choose manufakt.io ($stage) with the arrow keys and Enter.
  2. The browser opens manufakt.io. Sign up as a NEW account with:

         $address

  3. A code or link from the mail appears here as soon as it arrives.
  4. Confirm in the browser whatever manufakt.io asks; nxs finishes in this terminal.
EOF
account_hint "$stage" new "$address"
echo
ask "Is that browser signed out of manufakt.io? Then press Enter to start nxs sync. [Y/n]" y ||
	die "stopped before nxs sync"
synced=yes
if run_sync "$sync_err" in_repo nxs sync; then step_ok "nxs sync (setup)"; else
	rc=$?
	synced=""
	step_bad "nxs sync (setup), exit $rc"
	record_sync_error "$sync_err"
fi

# --- 6. The result --------------------------------------------------------------------------

say "6/6 The result"
if in_repo nxs sync --status; then step_ok "nxs sync --status"; else step_bad "nxs sync --status"; fi
in_repo nxs ticket next || true
if [ -z "$synced" ]; then
	# No sync was set up, so there is nothing for manufakt.io to show: no question to ask.
	printf '  - nxs sync did not finish, so manufakt.io is not asked about the ticket\n'
	record "skip  manufakt.io shows the ticket (nxs sync did not finish)"
elif ask "Does manufakt.io ($stage) show the space with the ticket \"$title\"? [y/n]" n; then
	step_ok "manufakt.io shows the ticket"
else
	step_bad "manufakt.io shows the ticket"
fi
if ask "Sign the test device out now (keeps the keychain free for your main nxs)? [Y/n]" y; then
	if in_repo nxs sign-out; then step_ok "nxs sign-out"; else step_bad "nxs sign-out"; fi
	printf '\n  Run "nxs sign-in --stage %s" in your main workspace to sign it in again.\n' "$stage"
fi

say "Done"
printf '  Summary (no codes or keys; paste it into your report): %s\n\n' "$summary"
cat "$summary"
