#!/usr/bin/env bash
# Hermetic test harness for .github/scripts/require-green-ci.sh (nexus-flow 6j6v.31rs).
#
# That script is the release's fail-closed quality gate: it decides whether a tagged commit is
# allowed to be built, signed, notarized and published, on the strength of a CI run it did not
# perform. It replaced a job that ran the test suite a second time — a duplicate that was at least
# obviously honest. What replaces it has to be provably fail-closed instead of merely written to be,
# so every way OUT of the gate is asserted here, not just the happy one.
#
# Hermetic: `gh` is a stub on PATH that serves a canned `workflow_runs` payload from a file, and the
# timeouts are shrunk to milliseconds-worth of polling. No network, no token, no GitHub.
#
# MUTATION-CHECKED, recorded rather than asserted (PR #300 review, Test Quality #2 — this repo's own
# bar for the phrase is `docs/specs/E5c-chat-orchestration-api.md`'s "four deliberate perturbations,
# each seen red"). Five perturbations were planted in `.github/scripts/require-green-ci.sh`, each
# seen RED here, each reverted:
#
#   M1  drop `select(.event == "push" or .event == "workflow_dispatch")`
#       → "a green PULL_REQUEST run does not count" flipped to exit 0.          2 cases red
#   M2  `select(.status == "completed" and .conclusion == "success")`
#         → `select(.status == "completed")`
#       → "a red push run is a RED release" and the cancelled twin both passed. 2 cases red
#   M3  `exit 0` in the "nothing found" branch (the classic silent pass)
#       → "no run at all is a RED release" flipped to exit 0.                   3 cases red
#   M4  an API failure optimistically answered with a synthetic green run
#       → "a failing `gh` fails the gate" flipped to exit 0.                    1 case red
#   M5  `pending=0` hardcoded (never wait for an in-flight run)
#       → the queued-then-green case failed, and the never-finishing one lost
#         its "still running" wording.                                          2 cases red
#
# One perturbation that did NOT produce a red is worth recording too, because it says something
# about the gate rather than the harness: appending `|| echo "[]"` to the `gh` pipeline still ends
# in a non-zero exit. Swallowing the API error there cannot manufacture a pass — it can only
# mis-diagnose one. That is why the `gh`-failure case below asserts the MESSAGE, not just the code.
#
# Run: tests/require-green-ci.test.sh   (needs bash, jq)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GATE="$ROOT/.github/scripts/require-green-ci.sh"

command -v jq >/dev/null 2>&1 || { echo "jq is required to run this harness"; exit 1; }

PASS=0
FAIL=0
ok()  { PASS=$((PASS + 1)); printf '  ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf '  FAIL %s\n' "$1"; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/nxf-ci-gate-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/bin"

# The stub `gh`. It ignores its arguments except for honouring `--jq`, and instead replays the
# response bodies listed in $GH_REPLIES, one per invocation, so a test can model "still running,
# then green". The last body is reused once the list runs out. `$GH_EXIT` (default 0) makes the
# stub fail instead, which is how "GitHub could not be asked" is tested.
#
# A call for a run's JOBS (`…/runs/<id>/jobs`, 6j6v.ee3e) is answered from $GH_JOBS instead and
# does not advance the replay; `$GH_JOBS_EXIT` makes only that call fail.
cat > "$WORK/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
if [ "${GH_EXIT:-0}" != "0" ]; then
  echo "gh: simulated API failure" >&2
  exit "$GH_EXIT"
fi
# The real `gh api --jq` applies the filter itself; mirror just enough of that.
filter=""
want_filter=0
jobs_call=0
for arg in "$@"; do
  if [ "$want_filter" = 1 ]; then filter="$arg"; want_filter=0; continue; fi
  [ "$arg" = "--jq" ] && want_filter=1
  case "$arg" in */runs/*/jobs*) jobs_call=1 ;; esac
done
if [ "$jobs_call" = 1 ]; then
  if [ "${GH_JOBS_EXIT:-0}" != "0" ]; then
    echo "gh: simulated jobs API failure" >&2
    exit "$GH_JOBS_EXIT"
  fi
  if [ -n "$filter" ]; then jq -r "$filter" < "$GH_JOBS"; else cat "$GH_JOBS"; fi
  exit 0
fi
n="$(cat "$GH_CALL_COUNT" 2>/dev/null || echo 0)"
# shellcheck disable=SC2206  # deliberate word splitting: GH_REPLIES is a space-separated list
replies=($GH_REPLIES)
idx="$n"
[ "$idx" -ge "${#replies[@]}" ] && idx=$(( ${#replies[@]} - 1 ))
echo $(( n + 1 )) > "$GH_CALL_COUNT"
if [ -n "$filter" ]; then
  jq -c "$filter" < "${replies[$idx]}"
else
  cat "${replies[$idx]}"
fi
STUB
chmod +x "$WORK/bin/gh"

# One `workflow_runs` body. Each argument is `status:conclusion:event[:display_title]`. The title
# is what `ci.yml`'s `run-name` writes on a dispatch (6j6v.ee3e): `CI on <ref>: full gate` or
# `CI on <ref>: debug only`. The gate does NOT trust it (the jobs decide, see `jobs_body`); the
# cases carry it to show that a title which lies changes nothing.
body() { # <file> <run…>
  local out="$1"; shift
  local runs="" r
  for r in "$@"; do
    IFS=: read -r status conclusion event title <<< "$r"
    title="${title:-Some commit subject}"
    runs="$runs{\"id\":1,\"status\":\"$status\",\"conclusion\":$( [ "$conclusion" = "null" ] && echo null || echo "\"$conclusion\"" ),\"event\":\"$event\",\"display_title\":\"$title\",\"html_url\":\"https://example.invalid/run\"},"
  done
  printf '{"total_count":%d,"workflow_runs":[%s]}\n' "$#" "${runs%,}" > "$out"
}

# One `jobs` body for a run: a `quality-gates` job whose `Tests (release)` step concluded <c>, or
# `none` for a run that has no such step at all (or no `quality-gates` job).
jobs_body() { # <file> <conclusion|none>
  if [ "$2" = none ]; then
    printf '{"total_count":1,"jobs":[{"name":"lint","steps":[{"name":"Format","conclusion":"success"}]}]}\n' > "$1"
  else
    printf '{"total_count":2,"jobs":[{"name":"lint","steps":[]},{"name":"quality-gates","steps":[{"name":"Tests (debug)","conclusion":"success"},{"name":"Tests (release)","conclusion":"%s"}]}]}\n' "$2" > "$1"
  fi
}
jobs_body "$WORK/jobs_release_ran.json" success
jobs_body "$WORK/jobs_release_skipped.json" skipped
jobs_body "$WORK/jobs_no_release_step.json" none
# NXS-705: the release shards are jobs of their own with a step named `Tests (release)` too; a green
# shard must not stand in for `quality-gates` › `Tests (release)`, which collects them all.
printf '{"total_count":3,"jobs":[{"name":"Tests (release, shard 1/6)","steps":[{"name":"Tests (release)","conclusion":"success"}]},{"name":"quality-gates","steps":[{"name":"Tests (debug)","conclusion":"success"},{"name":"Tests (release)","conclusion":"failure"}]},{"name":"Tests (release, shard 2/6)","steps":[{"name":"Tests (release)","conclusion":"failure"}]}]}\n' > "$WORK/jobs_shard_green_gate_red.json"

# Run the gate against a list of canned bodies. Sets $RC and $OUT in THIS shell (never through a
# command substitution, which would run the function in a subshell and lose both).
#
# The four knobs a case may pre-set are read and reset here, so a case can never leak one into the
# next: $GH_EXIT, $RUN_TIMEOUT, $APPEAR_TIMEOUT, $JOBS, $GH_JOBS_EXIT.
RC=0
OUT=""
GH_EXIT=0
GH_JOBS_EXIT=0
JOBS="$WORK/jobs_release_ran.json"
RUN_TIMEOUT=0
APPEAR_TIMEOUT=0
run_gate() { # <body-file…>
  RC=0
  : > "$WORK/calls"
  OUT="$(
    PATH="$WORK/bin:$PATH" \
    GH_REPLIES="$*" \
    GH_CALL_COUNT="$WORK/calls" \
    GH_EXIT="$GH_EXIT" \
    GH_JOBS="$JOBS" \
    GH_JOBS_EXIT="$GH_JOBS_EXIT" \
    GH_REPO="nxsflow/nexus-flow" \
    SHA="deadbeef" \
    CI_GATE_POLL=0 \
    CI_GATE_RUN_TIMEOUT="$RUN_TIMEOUT" \
    CI_GATE_APPEAR_TIMEOUT="$APPEAR_TIMEOUT" \
    bash "$GATE" 2>&1
  )" || RC=$?
  GH_EXIT=0
  GH_JOBS_EXIT=0
  JOBS="$WORK/jobs_release_ran.json"
  RUN_TIMEOUT=0
  APPEAR_TIMEOUT=0
}

case_exit() { # <name> <expected-rc> <body-file…>
  local name="$1" want="$2"; shift 2
  run_gate "$@"
  if [ "$RC" = "$want" ]; then ok "$name"; else bad "$name (expected exit $want, got $RC)
$OUT"; fi
}

says() { # <name> <needle>
  case "$OUT" in *"$2"*) ok "$1" ;; *) bad "$1 — output was:
$OUT" ;; esac
}

never_says() { # <name> <needle>
  case "$OUT" in *"$2"*) bad "$1 — output was:
$OUT" ;; *) ok "$1" ;; esac
}

echo "require-green-ci.sh — every way out of the gate"

# --- the one way to pass ------------------------------------------------------------------------
body "$WORK/green.json"        completed:success:push
case_exit "a completed, successful push run passes" 0 "$WORK/green.json"
says "…and says it is trusting that run rather than repeating it" "trusts that run instead of repeating it"

body "$WORK/dispatch.json"     "completed:success:workflow_dispatch:CI on feat/x: full gate"
case_exit "a workflow_dispatch run whose Tests (release) step succeeded passes too" 0 "$WORK/dispatch.json"

# Since 6j6v.ee3e a branch dispatch runs the debug profile only unless asked for the full gate
# (`-f full=true`), so being a dispatch no longer says the release profile ran. The gate asks the
# run's JOBS whether `quality-gates` › `Tests (release)` concluded `success` — not its title, which
# `ci.yml` computes from a second spelling of the condition and which could drift from the jobs.
body "$WORK/dispatch_debug.json" "completed:success:workflow_dispatch:CI on feat/x: debug only"
JOBS="$WORK/jobs_release_skipped.json"
case_exit "a DEBUG-ONLY workflow_dispatch run does not count (its Tests (release) was skipped)" 1 "$WORK/dispatch_debug.json"
says "…and the refusal names the input that asks for the full gate" "-f full=true"

# The drift case the review named: a title that says `full gate` on a run that skipped the release
# profile. Trusting the title would pass it; the jobs refuse it.
JOBS="$WORK/jobs_release_skipped.json"
case_exit "a dispatch TITLED full gate whose Tests (release) was skipped does not count" 1 "$WORK/dispatch.json"

JOBS="$WORK/jobs_no_release_step.json"
case_exit "a dispatch with no quality-gates › Tests (release) step at all does not count" 1 "$WORK/dispatch.json"

JOBS="$WORK/jobs_shard_green_gate_red.json"
case_exit "a dispatch whose shard 1 is green but quality-gates › Tests (release) is red does not count" 1 "$WORK/dispatch.json"

# …and the other direction: the title is not needed either. Only the step decides.
body "$WORK/dispatch_untitled.json" completed:success:workflow_dispatch
case_exit "a dispatch whose Tests (release) succeeded passes whatever its title says" 0 "$WORK/dispatch_untitled.json"

# A push run is full by construction on the refs it runs on; its jobs are never asked.
GH_JOBS_EXIT=1
case_exit "a green push run passes without asking for its jobs" 0 "$WORK/green.json"

# Not being able to ask for the jobs is not permission either.
GH_JOBS_EXIT=1
case_exit "a failing jobs lookup fails the gate rather than counting the dispatch" 1 "$WORK/dispatch.json"
says "…carrying the jobs API failure itself" "simulated jobs API failure"

body "$WORK/green_among.json"  completed:failure:push completed:success:push
case_exit "a green run passes even next to an earlier red attempt on the same commit" 0 "$WORK/green_among.json"

# --- every way to fail --------------------------------------------------------------------------
body "$WORK/red.json"          completed:failure:push
case_exit "a red push run is a RED release" 1 "$WORK/red.json"

body "$WORK/cancelled.json"    completed:cancelled:push
case_exit "a cancelled run is not a green one" 1 "$WORK/cancelled.json"

body "$WORK/pr_only.json"      completed:success:pull_request
case_exit "a green PULL_REQUEST run does not count (it skips the release profile)" 1 "$WORK/pr_only.json"
says "…and the refusal says why" "pull_request"
# This is the shape a staging rehearsal hits (6j6v.rvyp): a feature branch has only `pull_request`
# runs, so the gate refuses — correctly — and the reader needs to be told the way OUT of it, not
# just the tag-on-`main` path they are not on. Costing every rehearser a failed run plus a five-
# minute wait to discover a two-line workaround is how a facility acquires a reputation for being
# "a bit odd", which is the erosion 6j6v.xk2t was about.
says "…and names the branch-dispatch route out, not only the tag-on-main one" "--ref <branch>"

body "$WORK/none.json"
case_exit "no run at all is a RED release, never a pass" 1 "$WORK/none.json"
says "…and names what it looked for" "no push run and no full-gate workflow_dispatch run"

body "$WORK/running.json"      in_progress:null:push
case_exit "a run that never finishes runs out of the wait and goes red" 1 "$WORK/running.json"
says "…and does not claim the tree is untested, only unfinished" "still running"

# --- waiting, and what it is for ----------------------------------------------------------------
body "$WORK/queued.json"       queued:null:push
RUN_TIMEOUT=60
case_exit "a queued run is waited for, then passes when it goes green" 0 \
  "$WORK/queued.json" "$WORK/running.json" "$WORK/green.json"

APPEAR_TIMEOUT=60
case_exit "a run that has not been created yet is waited for" 0 \
  "$WORK/none.json" "$WORK/none.json" "$WORK/green.json"

# --- not being able to ask is not permission to proceed -----------------------------------------
#
# The appear-window is deliberately WIDE here. A gate that treated an API failure as "no runs found"
# would still end up red, but only after burning the whole window and then blaming the wrong thing —
# a diagnosis that sends the next reader looking for a missing CI run instead of a broken token or a
# rate limit. So this asserts the error PROPAGATES: exit non-zero carrying `gh`'s own message, and
# never the "there is no run" wording.
GH_EXIT=1
APPEAR_TIMEOUT=60
case_exit "a failing \`gh\` fails the gate rather than falling through" 1 "$WORK/green.json"
says "…carrying the API failure itself" "simulated API failure"
never_says "…and never mis-reports it as a missing CI run" "no push run and no full-gate workflow_dispatch run"

echo
echo "passed: $PASS   failed: $FAIL"
[ "$FAIL" -eq 0 ]
