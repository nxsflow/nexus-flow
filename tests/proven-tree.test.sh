#!/usr/bin/env bash
# Hermetic test harness for .github/scripts/proven-tree.sh (NXS-410).
#
# That script decides, at the start of a push run of `ci.yml` on `main`, whether the pushed
# tree was already proven by a green, full `pull_request` run, and the push run then does no work.
# Every wrong "yes" is a gate that silently did not run, so every way the script can answer is
# asserted here, the "no"s above all: another event or ref, no recorded tree, a red, cancelled or
# debug-only run, a run of another workflow or of a pull request that is not the merged one, a
# skipped macOS lane, and every API failure.
#
# Hermetic: the commit is made in a scratch repository, and `gh` is a stub on PATH that answers each
# endpoint the script calls from a fixture file. No network, no token, no GitHub.
#
# Run: tests/proven-tree.test.sh   (needs bash, git, jq)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="$ROOT/.github/scripts/proven-tree.sh"

command -v jq >/dev/null 2>&1 || { echo "jq is required to run this harness"; exit 1; }

PASS=0
FAIL=0
ok()  { PASS=$((PASS + 1)); printf '  ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf '  FAIL %s\n' "$1"; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/nxf-proven-tree-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/bin" "$WORK/fx"

# The stub `gh`: `gh api <endpoint> [--jq <filter>] …`. It answers from $FX/<kind>.json, where the
# kind is read from the endpoint, applies `--jq` the way `gh` does (raw strings), and fails for the
# kind named in $GH_FAIL. An endpoint it does not know fails, so a new call cannot pass by accident.
cat > "$WORK/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
endpoint="" filter="" want_filter=0
for arg in "$@"; do
  if [ "$want_filter" = 1 ]; then filter="$arg"; want_filter=0; continue; fi
  case "$arg" in
    --jq) want_filter=1 ;;
    repos/*) endpoint="$arg" ;;
  esac
done
case "$endpoint" in
  */actions/artifacts\?*) kind=artifacts ;;
  */commits/*/pulls*) kind=pulls ;;
  */actions/runs/*/jobs*) id="${endpoint#*/actions/runs/}"; kind="jobs-${id%%/*}" ;;
  */actions/runs/*) id="${endpoint#*/actions/runs/}"; kind="run-${id%%\?*}" ;;
  *) echo "gh stub: unknown endpoint '$endpoint'" >&2; exit 9 ;;
esac
echo "$endpoint" >> "$FX/calls"
if [ "${GH_FAIL:-}" = "$kind" ] || [ "${GH_FAIL:-}" = "${kind%%-*}" ]; then
  echo "gh: simulated failure of $kind" >&2; exit 1
fi
[ -f "$FX/$kind.json" ] || { echo "gh stub: no fixture $kind" >&2; exit 1; }
if [ -n "$filter" ]; then jq -r "$filter" "$FX/$kind.json"; else cat "$FX/$kind.json"; fi
STUB
chmod +x "$WORK/bin/gh"

# The pushed commit, in a scratch repository.
REPO="$WORK/repo"
git init -q "$REPO"
git -C "$REPO" -c user.name=t -c user.email=t@example.com commit -q --allow-empty -m "the squash commit"
SHA="$(git -C "$REPO" rev-parse HEAD)"
TREE="$(git -C "$REPO" rev-parse "HEAD^{tree}")"
PR_HEAD="1111111111111111111111111111111111111111"

# ---- fixtures ----------------------------------------------------------------------------------

# A green, full pull_request run of ci.yml for the merged PR's head, that recorded $TREE.
good_fixtures() {
  rm -f "$WORK"/fx/*
  cat > "$WORK/fx/artifacts.json" <<EOF
{"total_count":1,"artifacts":[{"name":"ci-tested-tree-$TREE","expired":false,"workflow_run":{"id":7,"head_sha":"$PR_HEAD"}}]}
EOF
  cat > "$WORK/fx/pulls.json" <<EOF
[{"number":42,"merged_at":"2026-12-09T12:00:00Z","head":{"sha":"$PR_HEAD"}}]
EOF
  cat > "$WORK/fx/run-7.json" <<EOF
{"id":7,"path":".github/workflows/ci.yml","event":"pull_request","status":"completed","conclusion":"success","head_sha":"$PR_HEAD","html_url":"https://example.invalid/runs/7"}
EOF
  cat > "$WORK/fx/jobs-7.json" <<'EOF'
{"total_count":3,"jobs":[
 {"name":"lint","conclusion":"success","steps":[{"name":"Format","conclusion":"success"}]},
 {"name":"quality-gates","conclusion":"success","steps":[{"name":"Tests (debug)","conclusion":"success"},{"name":"Tests (release)","conclusion":"success"}]},
 {"name":"macOS tests (hosted)","conclusion":"success","steps":[{"name":"Tests (debug, macOS)","conclusion":"success"}]}
]}
EOF
}

# Rewrite one fixture with a jq program.
edit() { # <fixture> <jq program>
  jq "$2" "$WORK/fx/$1.json" > "$WORK/fx/$1.tmp" && mv "$WORK/fx/$1.tmp" "$WORK/fx/$1.json"
}

# ---- the runner --------------------------------------------------------------------------------

# Runs `proven-tree.sh decide` as the CI step would; sets OUT (stdout+stderr), RC, VERDICT, SUMMARY.
decide() { # [event] [ref]
  local event="${1:-push}" ref="${2:-refs/heads/main}"
  : > "$WORK/output"; : > "$WORK/summary"; : > "$WORK/fx/calls"
  set +e
  OUT="$(cd "$REPO" && PATH="$WORK/bin:$PATH" FX="$WORK/fx" \
    GITHUB_EVENT_NAME="$event" GITHUB_REF="$ref" GITHUB_SHA="$SHA" \
    GITHUB_REPOSITORY="o/r" GITHUB_OUTPUT="$WORK/output" GITHUB_STEP_SUMMARY="$WORK/summary" \
    bash "$SCRIPT" decide 2>&1)"
  RC=$?
  set -e
  VERDICT="$(sed -n 's/^proven=//p' "$WORK/output")"
  SUMMARY="$(cat "$WORK/summary")"
}

expect_full() { # <case> <text the reason must contain>
  if [ "$RC" = 0 ] && [ "$VERDICT" = false ] && grep -qF -- "$2" <<<"$OUT" && [ -z "$SUMMARY" ]; then
    ok "$1"
  else
    bad "$1 (rc=$RC verdict='$VERDICT' want reason '$2'): $OUT"
  fi
}

expect_proven() { # <case>
  if [ "$RC" = 0 ] && [ "$VERDICT" = true ] && grep -qF "https://example.invalid/runs/7" <<<"$OUT" \
    && grep -qF "::notice" <<<"$OUT" && grep -qF "$TREE" <<<"$SUMMARY"; then
    ok "$1"
  else
    bad "$1 (rc=$RC verdict='$VERDICT'): $OUT"
  fi
}

echo "proven-tree.sh"

# ---- the one way to "proven" ---------------------------------------------------------------------

good_fixtures
decide push refs/heads/main
expect_proven "a push to main whose tree a green full PR run of the merged PR recorded is proven"
if grep -qF "name=ci-tested-tree-$TREE" "$WORK/fx/calls"; then
  ok "the artifact is looked up by the pushed commit's tree"
else
  bad "the artifact lookup does not name the tree: $(cat "$WORK/fx/calls")"
fi


# ---- the name the pull_request run records under -------------------------------------------------

set +e
NAME="$(cd "$REPO" && bash "$SCRIPT" artifact-name 2>&1)"
set -e
if [ "$NAME" = "ci-tested-tree-$TREE" ]; then
  ok "artifact-name prints the name of HEAD's tree"
else
  bad "artifact-name printed '$NAME', want ci-tested-tree-$TREE"
fi

# ---- which runs may be proven ----------------------------------------------------------------------

good_fixtures
decide pull_request refs/pull/42/merge
expect_full "a pull_request run is never proven" "only a push"
if [ ! -s "$WORK/fx/calls" ]; then ok "a pull_request run asks GitHub nothing"; else bad "a pull_request run called gh"; fi

good_fixtures
decide workflow_dispatch refs/heads/main
expect_full "a dispatch is never proven" "only a push"

good_fixtures
decide push refs/heads/release/0.52
expect_full "a push to a maintenance line always runs in full" "refs/heads/release/0.52"

good_fixtures
decide push refs/heads/v2
expect_full "a push to the retired v2 branch always runs in full (NXS-424)" "refs/heads/v2"

good_fixtures
decide push refs/tags/main
expect_full "a pushed tag named main is not the branch" "refs/tags/main"

# ---- what the proving run must be ------------------------------------------------------------------

good_fixtures
edit artifacts '.artifacts = []'
decide
expect_full "no run recorded the tree" "no pull_request run recorded"

good_fixtures
edit artifacts '.artifacts[0].expired = true'
decide
expect_full "an expired record does not count" "no pull_request run recorded"

good_fixtures
edit run-7 '.conclusion = "failure"'
decide
expect_full "a red run does not prove the tree" "not green"

good_fixtures
edit run-7 '.conclusion = "cancelled"'
decide
expect_full "a cancelled run does not prove the tree" "not green"

good_fixtures
edit run-7 '.status = "in_progress" | .conclusion = null'
decide
expect_full "a run still going does not prove the tree" "not green"

good_fixtures
edit run-7 '.event = "workflow_dispatch"'
decide
expect_full "a dispatch run does not prove the tree" "not a pull_request run"

good_fixtures
edit run-7 '.path = ".github/workflows/other.yml"'
decide
expect_full "a run of another workflow does not prove the tree" "not a run of .github/workflows/ci.yml"

good_fixtures
edit pulls '.[0].head.sha = "2222222222222222222222222222222222222222"'
decide
expect_full "a run of a pull request that is not the merged one does not prove the tree" "not the head of a pull request merged as"

good_fixtures
edit pulls '.[0].merged_at = null'
decide
expect_full "an open pull request does not count" "belongs to no merged pull request"

good_fixtures
edit pulls '[]'
decide
expect_full "a commit pushed without a pull request runs in full" "belongs to no merged pull request"

good_fixtures
edit jobs-7 '(.jobs[] | select(.name == "quality-gates") | .steps[] | select(.name == "Tests (release)") | .conclusion) = "skipped"'
decide
expect_full "a debug-only run (Tests (release) skipped) does not prove the tree" "Tests (release)"

# NXS-705: the release shards are jobs of their own with a step named `Tests (release)` too. A
# green shard proves nothing alone; only `quality-gates` › `Tests (release)`, which collects them.
good_fixtures
edit jobs-7 '.jobs += [{"name":"Tests (release, shard 1/6)","conclusion":"success","steps":[{"name":"Tests (release)","conclusion":"success"}]}] | (.jobs[] | select(.name == "quality-gates") | .steps[] | select(.name == "Tests (release)") | .conclusion) = "failure"'
decide
expect_full "a green shard's Tests (release) does not stand in for quality-gates' own" "Tests (release)"

good_fixtures
edit jobs-7 '.jobs |= map(select(.name != "macOS tests (hosted)"))'
decide
expect_full "a run without the hosted macOS lane does not prove the tree" "macOS"

good_fixtures
edit jobs-7 '(.jobs[] | select(.name == "macOS tests (hosted)") | .steps[0].conclusion) = "skipped"'
decide
expect_full "a run whose macOS tests were skipped (docs-only) does not prove the tree" "macOS"

# A second record whose run is red does not spoil a good one.
good_fixtures
edit artifacts '.artifacts = [{"name":"x","expired":false,"workflow_run":{"id":8}}] + .artifacts'
cp "$WORK/fx/run-7.json" "$WORK/fx/run-8.json"; edit run-8 '.conclusion = "failure" | .id = 8'
decide
expect_proven "a red run beside a green one: the green one proves the tree"

# ---- every failure to ask GitHub is a full run -----------------------------------------------------

for kind in artifacts pulls run jobs; do
  good_fixtures
  GH_FAIL="$kind" decide
  unset GH_FAIL
  expect_full "a failing $kind call is a full run" "full run"
done

# ---- usage -----------------------------------------------------------------------------------------

set +e
# `env -u`: on a CI runner GITHUB_OUTPUT is set, and this case is about its absence.
OUT="$(cd "$REPO" && env -u GITHUB_OUTPUT PATH="$WORK/bin:$PATH" FX="$WORK/fx" \
  GITHUB_EVENT_NAME=push GITHUB_REF=refs/heads/main GITHUB_SHA="$SHA" \
  GITHUB_REPOSITORY=o/r bash "$SCRIPT" decide 2>&1)"
RC=$?
set -e
if [ "$RC" = 2 ] && grep -q "GITHUB_OUTPUT" <<<"$OUT"; then
  ok "decide without GITHUB_OUTPUT is an error, not a silent verdict"
else
  bad "decide without GITHUB_OUTPUT: rc=$RC $OUT"
fi

echo
echo "$PASS passed, $FAIL failed"
[ "$FAIL" = 0 ]
