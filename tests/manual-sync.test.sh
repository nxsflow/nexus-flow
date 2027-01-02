#!/usr/bin/env bash
# Hermetic harness for what the manual sync tests (tests/manual/sync-*.sh) say when `nxs sync` fails
# and which account they ask for (NXS-702). It needs no nxs, no network and no terminal: a fake `nxs`
# prints an error as nxs does (a red `✗ <what failed>`, a hint, the dimmed `[<code>]`) with links,
# long hex strings and an address in it.
#
#   - tests/manual/lib.sh's `run_sync` returns the command's exit code, passes its stdout through
#     and copies its stderr to a file while the person still sees it;
#   - `sync_error` names the code from the `[code]` line and the text only after its links, long hex
#     strings and every word that is not plainly a word are gone; nothing else survives;
#   - both scripts source the library, record the error in their summary, and say which account
#     `nxs sync` needs before it starts.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd -P)"
PASS=0
FAIL=0
ok() { PASS=$((PASS + 1)); printf '  ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf '  FAIL %s\n' "$1"; }
check() { # check <case> <command...>
	local name="$1"
	shift
	if "$@"; then ok "$name"; else bad "$name"; fi
}

WORK="$(mktemp -d "${TMPDIR:-/tmp}/nxs-manual-sync-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# shellcheck source-path=SCRIPTDIR source=manual/lib.sh
. "$ROOT/tests/manual/lib.sh" || {
	echo "  FAIL tests/manual/lib.sh could not be sourced"
	exit 1
}

# The fake nxs: a line on stdout, then the error on stderr with the colours a terminal gets.
cat >"$WORK/nxs" <<'FAKE'
#!/usr/bin/env bash
echo "nxs sync: choose a stage"
esc=$'\033'
printf '%s[31m✗ the sign-in at https://id.staging.nxsflow.com/oauth2/authorize?code=Zk3q9 for someone@example.com failed: device 0123456789abcdef0123456789abcdef is no device of account 7f3e2a1b-9c8d-4e5f-a6b7-c8d9e0f1a2b3%s[0m\n' "$esc" "$esc" >&2
printf '  %s[2mrun nxs sign-in --stage staging%s[0m\n' "$esc" "$esc" >&2
printf '  %s[2m[not_a_member]%s[0m\n' "$esc" "$esc" >&2
exit 3
FAKE
chmod +x "$WORK/nxs"

echo "run_sync"
out="$(run_sync "$WORK/err" "$WORK/nxs" sync 2>"$WORK/seen")"
rc=$?
check "returns the command's exit code" [ "$rc" = 3 ]
check "passes the command's stdout through" [ "$out" = "nxs sync: choose a stage" ]
check "the person still sees stderr" grep -q 'not_a_member' "$WORK/seen"
check "stderr is copied to the file" grep -q 'not_a_member' "$WORK/err"
check "stdout is not in the file" bash -c "! grep -q 'choose a stage' '$WORK/err'"
printf '#!/usr/bin/env bash\necho fine\n' >"$WORK/ok"
chmod +x "$WORK/ok"
run_sync "$WORK/err-ok" "$WORK/ok" >/dev/null 2>&1
check "returns 0 when the command succeeds" [ "$?" = 0 ]

echo "sync_error"
said="$(sync_error "$WORK/err")"
expected="[not_a_member] the sign-in at <link> for … failed: device <hex> is no device of account …"
if [ "$said" = "$expected" ]; then ok "names the code and the cleaned text"; else
	bad "names the code and the cleaned text"
	printf '       got:      %s\n       expected: %s\n' "$said" "$expected"
fi
for leak in 'https://' 'nxsflow.com' 'Zk3q9' 'someone' 'example.com' '0123456789abcdef' '7f3e2a1b' $'\033' 'sign-in --stage'; do
	# shellcheck disable=SC2016 # bash -c expands "$1" and "$2", the arguments after it
	check "leaves out ${leak//$'\033'/ESC}" bash -c '! grep -qF -- "$1" <<<"$2"' _ "$leak" "$said"
done

printf '✗ something failed\n' >"$WORK/no-code"
check "without a [code] line it says so" [ "$(sync_error "$WORK/no-code")" = "[no code] something failed" ]
printf '  [Not A Code]\n✗ x\n' >"$WORK/odd-code"
check "a [code] that is not snake_case is not taken" [ "$(sync_error "$WORK/odd-code")" = "[no code] x" ]
: >"$WORK/empty"
check "nothing printed: nothing to name" [ -z "$(sync_error "$WORK/empty")" ]
printf '✗ %s\n  [network_unreachable]\n' "$(printf 'word %.0s' {1..80})" >"$WORK/long"
check "a long text is cut" [ "$(sync_error "$WORK/long" | wc -c)" -le 200 ]
printf '✗ pairing with apple-tree-river-stone failed\n  [pairing_failed]\n' >"$WORK/words"
check "a run of hyphenated words (like pairing words) is left out" \
	[ "$(sync_error "$WORK/words")" = "[pairing_failed] pairing with … failed" ]

echo "the scripts"
# shellcheck disable=SC2016 # the patterns name the scripts' own variables, unexpanded
for script in sync-another-device.sh sync-new-account.sh; do
	file="$ROOT/tests/manual/$script"
	check "$script sources lib.sh" grep -qF '. "$(dirname "$0")/lib.sh"' "$file"
	check "$script runs nxs sync through run_sync" grep -q 'run_sync "\$sync_err" in_repo nxs sync' "$file"
	check "$script records the error in the summary" grep -q 'record_sync_error "\$sync_err"' "$file"
	check "$script says which account before nxs sync" grep -q 'account_hint' "$file"
done

printf '\n%d passed, %d failed\n' "$PASS" "$FAIL"
[ "$FAIL" = 0 ]
