#!/usr/bin/env bash
# Was this push's tree already proven by a green, full pull_request run of ci.yml? (NXS-410)
#
# A merge into `v2` or `main` lands a commit whose tree is very often the tree the merged pull
# request's last CI run tested: that run checked out the merge ref, the merge of the PR's head into
# the current base, and the squash commit of an up-to-date PR has that same tree. Running the full
# gate again on it, the hosted macOS lane included, re-answered a question already answered (25 % of
# the repository's CI minutes, NXS-409). So `ci.yml`'s `lint` job runs this first on a push, and on
# `proven=true` every other job of the run is skipped.
#
#   proven-tree.sh artifact-name     prints the name a pull_request run records HEAD's tree under
#   proven-tree.sh decide            the push run's step: writes proven=true|false to $GITHUB_OUTPUT
#
# THE RECORD. A pull_request run that is the full gate uploads an artifact named
# `ci-tested-tree-<tree>` (the tree of the merge commit it checked out). GitHub runs record no merge
# commit, so the run says itself which tree it tested; the name alone is the record.
#
# THE PROOF. `decide` finds the artifacts of that name for the pushed commit's tree and accepts the
# first run that is all of these, read from the API, never from the artifact:
#
#   - a run of `.github/workflows/ci.yml`, on the `pull_request` event, completed `success`;
#   - a run for the head of a pull request GitHub lists as merged into the pushed commit, so the
#     record belongs to the change that landed, not to any branch that happens to share its tree;
#   - the full gate: `quality-gates` › `Tests (release)` and `macOS tests (hosted)` › `Tests (debug,
#     macOS)` concluded `success`. A debug run (a draft's `ci` label) or a docs-only run skips one
#     of them, and proves nothing.
#
# FAIL-CLOSED. Anything else is `proven=false`, and the push run runs in full: another event or
# ref, no record, an expired one, a red, cancelled or unfinished run, a commit pushed without a
# pull request, and every failure to ask GitHub. The step itself never fails on such a case; a
# missing $GITHUB_OUTPUT (a broken workflow, not a verdict) is the one error.
#
# Only pushes to `v2` and `main` may be proven. A maintenance line (`release/<major>.<minor>`) runs
# in full: its push run is the release's own record, and its PRs are not trains.
#
# Bash 3.2 compatible, like docs-only.sh.
set -uo pipefail

ARTIFACT_PREFIX="ci-tested-tree-"
WORKFLOW_PATH=".github/workflows/ci.yml"

# The full gate's two marks: <job name><TAB><step name>, each must conclude `success`.
FULL_GATE_STEPS="quality-gates	Tests (release)
macOS tests (hosted)	Tests (debug, macOS)"

artifact_name() { # [commit]
  local tree
  tree="$(git rev-parse -q --verify "${1:-HEAD}^{tree}")" || return 1
  echo "${ARTIFACT_PREFIX}${tree}"
}

# Prints the proving run's URL and returns 0, or prints why the run must be full and returns 1.
prove() {
  local event="${GITHUB_EVENT_NAME:-}" ref="${GITHUB_REF:-}" sha="${GITHUB_SHA:-}"
  local repo="${GITHUB_REPOSITORY:-}" name runs heads id run why="" job step concl

  if [ "$event" != "push" ]; then
    echo "full run: only a push may be proven (event '$event')"; return 1
  fi
  case "$ref" in
    refs/heads/v2|refs/heads/main) ;;
    *) echo "full run: a push to $ref always runs in full"; return 1 ;;
  esac
  if [ -z "$sha" ] || [ -z "$repo" ]; then
    echo "full run: GITHUB_SHA or GITHUB_REPOSITORY is not set"; return 1
  fi
  name="$(artifact_name "$sha")" || { echo "full run: the tree of $sha is not known here"; return 1; }

  runs="$(gh api "repos/$repo/actions/artifacts?name=$name&per_page=100" \
    --jq '.artifacts[] | select(.expired == false) | .workflow_run.id')" \
    || { echo "full run: could not list the artifacts named $name"; return 1; }
  if [ -z "$runs" ]; then
    echo "full run: no pull_request run recorded the tree ${name#"$ARTIFACT_PREFIX"}"; return 1
  fi

  heads="$(gh api "repos/$repo/commits/$sha/pulls" --jq '.[] | select(.merged_at != null) | .head.sha')" \
    || { echo "full run: could not ask which pull request $sha belongs to"; return 1; }
  if [ -z "$heads" ]; then
    echo "full run: $sha belongs to no merged pull request"; return 1
  fi

  for id in $(printf '%s\n' "$runs" | sort -u); do
    run="$(gh api "repos/$repo/actions/runs/$id" \
      --jq '[.path, .event, .status, (.conclusion // "-"), .head_sha, .html_url] | @tsv')" \
      || { echo "full run: could not read run $id"; return 1; }
    local r_path r_event r_status r_concl r_head r_url
    IFS='	' read -r r_path r_event r_status r_concl r_head r_url <<EOF
$run
EOF
    if [ "$r_path" != "$WORKFLOW_PATH" ]; then
      why="run $id is not a run of $WORKFLOW_PATH"; continue
    fi
    if [ "$r_event" != "pull_request" ]; then
      why="run $id is not a pull_request run"; continue
    fi
    if [ "$r_status" != "completed" ] || [ "$r_concl" != "success" ]; then
      why="run $id is not green ($r_status/$r_concl)"; continue
    fi
    if ! printf '%s\n' "$heads" | grep -qx "$r_head"; then
      why="run $id tested $r_head, not the head of a pull request merged as $sha"; continue
    fi

    local jobs missing=""
    # shellcheck disable=SC2016  # $j is a jq variable, not a shell one
    jobs="$(gh api "repos/$repo/actions/runs/$id/jobs?per_page=100" \
      --jq '.jobs[] | .name as $j | .steps[]? | [$j, .name, (.conclusion // "-")] | @tsv')" \
      || { echo "full run: could not read the jobs of run $id"; return 1; }
    while IFS='	' read -r job step; do
      concl="$(printf '%s\n' "$jobs" | awk -F'\t' -v j="$job" -v s="$step" '$1 == j && $2 == s { print $3 }')"
      if [ "$concl" != "success" ]; then
        missing="${missing:+$missing, }$job › $step (${concl:-absent})"
      fi
    done <<EOF
$FULL_GATE_STEPS
EOF
    if [ -n "$missing" ]; then
      why="run $id is not the full gate: $missing"; continue
    fi

    echo "$r_url"
    return 0
  done
  echo "full run: no run proves the tree ${name#"$ARTIFACT_PREFIX"}; last: $why"
  return 1
}

decide() {
  if [ -z "${GITHUB_OUTPUT:-}" ]; then
    echo "::error::GITHUB_OUTPUT is not set: nowhere to write the verdict"; return 2
  fi
  local verdict="false" reason tree
  if reason="$(prove)"; then
    verdict="true"
  fi
  echo "proven=$verdict" >> "$GITHUB_OUTPUT" || return 2
  if [ "$verdict" = "true" ]; then
    tree="$(git rev-parse "${GITHUB_SHA}^{tree}")"
    echo "::notice title=Tree already proven::Not run: every job of this push run. Its tree $tree is the tree the green, full pull_request run $reason tested (.github/scripts/proven-tree.sh)."
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
      # shellcheck disable=SC2016  # the backticks are Markdown for the job summary, not a command
      printf '**Skipped as proven:** every job of this push run. Its tree `%s` is the tree the green, full pull_request run %s tested (`.github/scripts/proven-tree.sh`).\n' \
        "$tree" "$reason" >> "$GITHUB_STEP_SUMMARY"
    fi
  else
    echo "$reason"
  fi
}

case "${1:-}" in
  artifact-name) artifact_name HEAD ;;
  decide) decide ;;
  *) echo "usage: proven-tree.sh artifact-name | decide" >&2; exit 2 ;;
esac
