#!/usr/bin/env bash
# Hermetic test harness for .github/scripts/browser-package.sh (NXS-496).
#
# release.yml publishes the browser package to npm with every beta and stable. The script decides
# the dist-tag a version goes out under, writes the package.json the publish reads, the checksums
# of the shipped files, and checks what `npm pack` would put into the tarball. A wrong answer
# publishes a beta as `latest`, a package npm cannot resolve, or a tarball without its code, so
# every answer is asserted here.
#
# Hermetic: the wasm-bindgen output is stood in for by files with fixed content; `npm pack` is not
# run (the pack-listing cases feed the JSON shape `npm pack --dry-run --json` prints). No network.
#
# Run: tests/browser-package.test.sh   (needs bash, jq and sha256sum)
# `cond && ok … || bad …` is safe here: ok() only counts and prints, and never fails.
# shellcheck disable=SC2015
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="$ROOT/.github/scripts/browser-package.sh"

PASS=0
FAIL=0
ok()  { PASS=$((PASS + 1)); printf '  ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf '  FAIL %s\n' "$1"; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/nxf-browser-package-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

RC=0
OUT=""
run() { # <args…>
  RC=0
  OUT="$(bash "$SCRIPT" "$@" 2>&1)" || RC=$?
}

# ---- dist-tag: the version decides the tag ------------------------------------------------------

echo "dist-tag"
expect_tag() { # <version> <tag>
  run dist-tag "$1"
  if [ "$RC" -eq 0 ] && [ "$OUT" = "$2" ]; then ok "$1 → $2"; else bad "$1 → '$OUT' (rc $RC), expected $2"; fi
}
expect_tag 0.701.0 latest
expect_tag 0.701.0-beta.1 beta
expect_tag 0.701.0-beta.12 beta
expect_tag 1.0.0-alpha.3 alpha

for v in "" 0.701 0.701.0-rc.1 0.701.0-beta 0.701.0-beta.0 v0.701.0 "0.701.0 " 0.701.0-beta.1-x; do
  run dist-tag "$v"
  if [ "$RC" -ne 0 ]; then ok "refuses '$v'"; else bad "accepted '$v' as '$OUT'"; fi
done

# ---- assemble: package.json, LICENSE, README and SHA256SUMS -------------------------------------

echo "assemble"
fake_pkg() { # <dir>: the files wasm-bindgen --target web writes
  mkdir -p "$1"
  printf 'export default function init() {}\n' > "$1/nexus_flow_browser.js"
  printf 'export default function init(): Promise<void>;\n' > "$1/nexus_flow_browser.d.ts"
  printf '\0asm\1\0\0\0' > "$1/nexus_flow_browser_bg.wasm"
  printf 'export const memory: WebAssembly.Memory;\n' > "$1/nexus_flow_browser_bg.wasm.d.ts"
}

PKG="$WORK/pkg"
fake_pkg "$PKG"
run assemble "$PKG" 0.701.0-beta.1
if [ "$RC" -eq 0 ]; then ok "assembles a complete package"; else bad "assemble failed: $OUT"; fi

field() { jq -r "$1" "$PKG/package.json"; }
[ "$(field .name)" = "@nexus-flow/browser" ] && ok "name @nexus-flow/browser" || bad "name is $(field .name)"
[ "$(field .version)" = "0.701.0-beta.1" ] && ok "version from the release" || bad "version is $(field .version)"
[ "$(field .type)" = "module" ] && ok "an ES module" || bad "type is $(field .type)"
[ "$(field .module)" = "nexus_flow_browser.js" ] && ok "module entry" || bad "module is $(field .module)"
[ "$(field .main)" = "nexus_flow_browser.js" ] && ok "main entry" || bad "main is $(field .main)"
[ "$(field .types)" = "nexus_flow_browser.d.ts" ] && ok "types" || bad "types is $(field .types)"
[ "$(field .license)" = "Apache-2.0" ] && ok "license Apache-2.0" || bad "license is $(field .license)"
[ "$(field .repository.url)" = "git+https://github.com/nxsflow/nexus-flow.git" ] && ok "repository url" \
  || bad "repository url is $(field .repository.url)"
[ "$(field .repository.directory)" = "crates/browser" ] && ok "repository directory" \
  || bad "repository directory is $(field .repository.directory)"
files="$(field '.files | sort | join(",")')"
want="LICENSE,README.md,SHA256SUMS,nexus_flow_browser.d.ts,nexus_flow_browser.js,nexus_flow_browser_bg.wasm,nexus_flow_browser_bg.wasm.d.ts"
[ "$files" = "$want" ] && ok "files lists exactly the package" || bad "files is $files"
cmp -s "$PKG/LICENSE" "$ROOT/LICENSE" && ok "LICENSE is the repository's" || bad "LICENSE differs or is missing"
[ -s "$PKG/README.md" ] && grep -q "@nexus-flow/browser" "$PKG/README.md" && ok "README names the package" \
  || bad "README missing or without the name"

if (cd "$PKG" && sha256sum --quiet -c SHA256SUMS); then ok "SHA256SUMS verifies"; else bad "SHA256SUMS does not verify"; fi
sums="$(awk '{print $2}' "$PKG/SHA256SUMS" | sort | tr '\n' ',')"
[ "$sums" = "nexus_flow_browser.d.ts,nexus_flow_browser.js,nexus_flow_browser_bg.wasm,nexus_flow_browser_bg.wasm.d.ts," ] \
  && ok "SHA256SUMS covers the code and its types" || bad "SHA256SUMS covers $sums"

run assemble "$PKG" 0.701.0-beta.1
[ "$RC" -eq 0 ] && (cd "$PKG" && sha256sum --quiet -c SHA256SUMS) && ok "a second assemble is idempotent" \
  || bad "a second assemble failed: $OUT"

for missing in nexus_flow_browser.js nexus_flow_browser_bg.wasm nexus_flow_browser.d.ts; do
  rm -rf "$WORK/m"; fake_pkg "$WORK/m"; rm "$WORK/m/$missing"
  run assemble "$WORK/m" 0.701.0
  if [ "$RC" -ne 0 ] && [ ! -e "$WORK/m/package.json" ]; then ok "refuses a package without $missing"
  else bad "assembled without $missing (rc $RC)"; fi
done

rm -rf "$WORK/s"; fake_pkg "$WORK/s"; mkdir -p "$WORK/s/snippets/x"; printf 'export const a = 1;\n' > "$WORK/s/snippets/x/inline0.js"
run assemble "$WORK/s" 0.701.0
if [ "$RC" -eq 0 ] && jq -e '.files | index("snippets/")' "$WORK/s/package.json" >/dev/null \
  && grep -q ' snippets/x/inline0.js$' "$WORK/s/SHA256SUMS"; then ok "ships and sums wasm-bindgen's snippets/"
else bad "snippets/ not shipped or not summed: $OUT"; fi

rm -rf "$WORK/v"; fake_pkg "$WORK/v"
run assemble "$WORK/v" 0.701.0-rc.1
if [ "$RC" -ne 0 ] && [ ! -e "$WORK/v/package.json" ]; then ok "refuses a version with no dist-tag"; else bad "assembled 0.701.0-rc.1"; fi

# ---- verify-pack: the tarball npm would publish -------------------------------------------------

echo "verify-pack"
pack_json() { # <name> <version> <path…>
  local name="$1" version="$2"; shift 2
  jq -n --arg n "$name" --arg v "$version" '[{name: $n, version: $v, filename: "x.tgz", files: ($ARGS.positional | map({path: .}))}]' \
    --args "$@"
}
GOOD_FILES=(package.json LICENSE README.md SHA256SUMS nexus_flow_browser.js nexus_flow_browser.d.ts
  nexus_flow_browser_bg.wasm nexus_flow_browser_bg.wasm.d.ts)

pack_json @nexus-flow/browser 0.701.0-beta.1 "${GOOD_FILES[@]}" > "$WORK/pack.json"
run verify-pack "$WORK/pack.json" 0.701.0-beta.1
[ "$RC" -eq 0 ] && ok "accepts the complete tarball" || bad "refused the complete tarball: $OUT"

pack_json @nexus-flow/browser 0.701.0 "${GOOD_FILES[@]}" snippets/x/inline0.js > "$WORK/pack.json"
run verify-pack "$WORK/pack.json" 0.701.0
[ "$RC" -eq 0 ] && ok "accepts snippets/" || bad "refused snippets/: $OUT"

pack_json nexus-flow-browser 0.701.0 "${GOOD_FILES[@]}" > "$WORK/pack.json"
run verify-pack "$WORK/pack.json" 0.701.0
[ "$RC" -ne 0 ] && ok "refuses another name" || bad "accepted the name nexus-flow-browser"

pack_json @nexus-flow/browser 0.701.0 "${GOOD_FILES[@]}" > "$WORK/pack.json"
run verify-pack "$WORK/pack.json" 0.701.0-beta.1
[ "$RC" -ne 0 ] && ok "refuses another version" || bad "accepted a version that did not land"

for drop in nexus_flow_browser.js nexus_flow_browser_bg.wasm nexus_flow_browser.d.ts SHA256SUMS LICENSE; do
  kept=()
  for f in "${GOOD_FILES[@]}"; do [ "$f" = "$drop" ] || kept+=("$f"); done
  pack_json @nexus-flow/browser 0.701.0 "${kept[@]}" > "$WORK/pack.json"
  run verify-pack "$WORK/pack.json" 0.701.0
  [ "$RC" -ne 0 ] && ok "refuses a tarball without $drop" || bad "accepted a tarball without $drop"
done

pack_json @nexus-flow/browser 0.701.0 "${GOOD_FILES[@]}" .env > "$WORK/pack.json"
run verify-pack "$WORK/pack.json" 0.701.0
[ "$RC" -ne 0 ] && ok "refuses a file outside the package" || bad "accepted .env in the tarball"

# ---- usage ----------------------------------------------------------------------------------------

run frobnicate
[ "$RC" -ne 0 ] && ok "refuses an unknown command" || bad "accepted an unknown command"

echo
echo "passed: $PASS, failed: $FAIL"
[ "$FAIL" -eq 0 ]
