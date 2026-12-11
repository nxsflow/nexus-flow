#!/usr/bin/env bash
# Hermetic test harness for .github/scripts/self-verify.sh (NXS-413).
#
# The release's self-verify gate makes the archive's own `nxs` update a copy of itself from that
# archive through `nxs self-update` against a local /updater. Building the real `nxs` here would
# cost minutes, so the fixture archive carries a stub `nxs` that keeps v2's contract for the parts
# the script relies on: `--version` prints `nxs <version>`; `self-update` asks `$NXF_BASE_URL/updater`,
# takes only a strictly newer version, downloads from the same origin, checks the sha256, verifies
# the minisign signature under ITS key (here a throwaway key in STUB_PUBKEY, standing in for the
# compiled-in one), extracts the member `nxs` and replaces itself, then prints the new version.
# The real binary's side of that contract is tested in crates/nxs; the release run proves the two
# together.
#
# Cases: S1 a good archive passes; S2 a signature by another key, S3 a wrong checksum, S4 a binary
# that reports another version, S5 an archive without `nxs` and S6 a missing .minisig each fail;
# S7 an alpha archive passes, as alpha.yml runs the script too (NXS-429).
#
# Run: tests/self-verify.test.sh   (needs bash, python3, tar, jq, curl, minisign, sha256sum)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="$ROOT/.github/scripts/self-verify.sh"

PASS=0
FAIL=0
ok()  { PASS=$((PASS + 1)); printf '  ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf '  FAIL %s\n' "$1"; }

for tool in python3 tar jq curl minisign sha256sum; do
  command -v "$tool" >/dev/null 2>&1 || { echo "self-verify tests need $tool"; exit 1; }
done

WORK="$(mktemp -d "${TMPDIR:-/tmp}/nxs-self-verify-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

VERSION="0.700.0-beta.1"
PLATFORM="linux-x86_64"
DIST="$WORK/dist"
ARCHIVE="nxf_${VERSION}_${PLATFORM}.tar.gz"
mkdir -p "$DIST" "$WORK/stage"

minisign -G -W -p "$WORK/test.pub" -s "$WORK/test.key" >/dev/null 2>&1
minisign -G -W -p "$WORK/other.pub" -s "$WORK/other.key" >/dev/null 2>&1
STUB_PUBKEY="$(sed -n '2p' "$WORK/test.pub")"
export STUB_PUBKEY

# The stub `nxs`. STUB_REPORTS overrides what `--version` prints (S4).
write_stub() { # <path> <version it reports>
  cat > "$1" <<EOF
#!/usr/bin/env bash
set -euo pipefail
reports="\${STUB_REPORTS:-$2}"
case "\${1:-}" in
  --version) echo "nxs \$reports"; exit 0 ;;
  self-update) ;;
  *) echo "stub nxs: unknown command \$*" >&2; exit 2 ;;
esac
[ "\${2:-}" = "--channel" ] && [ "\${3:-}" = "beta" ] || { echo "stub nxs: expected --channel beta" >&2; exit 2; }
[ -n "\${NXF_CONFIG_DIR:-}" ] || { echo "stub nxs: no NXF_CONFIG_DIR" >&2; exit 2; }
here="\$(cd "\$(dirname "\$0")" && pwd)"
tmp="\$(mktemp -d)"; trap 'rm -rf "\$tmp"' EXIT
curl -fsS "\$NXF_BASE_URL/updater?channel=beta&current_version=\$reports" -o "\$tmp/offer"
offered="\$(jq -r .version "\$tmp/offer")"
[ "\$(printf '%s\n%s\n' "\$reports" "\$offered" | sort -V | tail -n1)" = "\$offered" ] && [ "\$offered" != "\$reports" ] \
  || { echo '{"kind":"up_to_date"}'; exit 0; }
url="\$(jq -r .url "\$tmp/offer")"
case "\$url" in "\$NXF_BASE_URL"/*) ;; *) echo "untrusted origin \$url" >&2; exit 1 ;; esac
curl -fsS "\$url" -o "\$tmp/a.tar.gz"
[ "\$(sha256sum "\$tmp/a.tar.gz" | cut -d' ' -f1)" = "\$(jq -r .sha256 "\$tmp/offer")" ] \
  || { echo "sha256 mismatch" >&2; exit 1; }
jq -r .signature "\$tmp/offer" > "\$tmp/a.minisig"
minisign -V -q -P "\$STUB_PUBKEY" -m "\$tmp/a.tar.gz" -x "\$tmp/a.minisig" >/dev/null 2>&1 \
  || { echo "signature verification failed" >&2; exit 1; }
mkdir "\$tmp/x"; tar -xzf "\$tmp/a.tar.gz" -C "\$tmp/x" nxs
cp "\$tmp/x/nxs" "\$here/.nxs.new" && chmod 755 "\$here/.nxs.new" && mv -f "\$here/.nxs.new" "\$here/nxs"
printf '{"kind":"updated","previous_version":"%s","new_version":"%s"}\n' "\$reports" "\$offered"
EOF
  chmod 755 "$1"
}

# pack <signing key> [members...]: build the archive, its .sha256 and its .minisig in $DIST.
pack() {
  local key="$1"; shift
  rm -f "$DIST"/*
  tar -czf "$DIST/$ARCHIVE" -C "$WORK/stage" "$@"
  (cd "$DIST" && sha256sum "$ARCHIVE" > "$ARCHIVE.sha256")
  minisign -S -H -s "$key" -m "$DIST/$ARCHIVE" -x "$DIST/$ARCHIVE.minisig" >/dev/null 2>&1
}

run() { env VERSION="$VERSION" ARTIFACT_DIR="$DIST" PLATFORM="$PLATFORM" "$@" bash "$SCRIPT"; }

expect_fail() { # <case name> <what the error must say> [env...]
  local name="$1" says="$2"; shift 2
  local out
  if out="$(run "$@" 2>&1)"; then
    bad "$name passed, expected a failure"
  elif printf '%s' "$out" | grep -q -- "$says"; then
    ok "$name"
  else
    bad "$name failed without saying '$says' (got [$out])"
  fi
}

write_stub "$WORK/stage/nxs" "$VERSION"
printf 'license\n' > "$WORK/stage/LICENSE"

# S1 a good archive: the archive's nxs updates a copy of itself from it.
pack "$WORK/test.key" nxs LICENSE
if out="$(run 2>&1)"; then
  case "$out" in
    *"self-verify: v2's nxs verified $ARCHIVE"*) ok "S1 a good archive passes the self-verify" ;;
    *) bad "S1 passed without its closing line (got [$out])" ;;
  esac
else
  bad "S1 a good archive failed (got [$out])"
fi

# S2 signed by a key the binary does not carry.
pack "$WORK/other.key" nxs LICENSE
expect_fail "S2 a signature by another key fails" "refused the release archive"

# S3 the checksum does not match the bytes.
pack "$WORK/test.key" nxs LICENSE
printf '%064d  %s\n' 0 "$ARCHIVE" > "$DIST/$ARCHIVE.sha256"
expect_fail "S3 a wrong checksum fails" "refused the release archive"

# S4 the binary reports another version than the release.
pack "$WORK/test.key" nxs LICENSE
expect_fail "S4 a binary reporting another version fails" "expected 'nxs $VERSION'" STUB_REPORTS=0.699.0

# S5 an archive without the member nxs.
pack "$WORK/test.key" LICENSE
expect_fail "S5 an archive without nxs fails" "has no member nxs"

# S6 no .minisig beside the archive.
pack "$WORK/test.key" nxs LICENSE
rm -f "$DIST/$ARCHIVE.minisig"
expect_fail "S6 a missing .minisig fails" "missing"

# S7 an alpha (alpha.yml, NXS-429): the offered X+1.0.0 is newer than X.Y.Z-alpha.N too.
ALPHA="0.700.0-alpha.3"
write_stub "$WORK/stage/nxs" "$ALPHA"
ARCHIVE="nxf_${ALPHA}_${PLATFORM}.tar.gz"
pack "$WORK/test.key" nxs LICENSE
if out="$(env VERSION="$ALPHA" ARTIFACT_DIR="$DIST" PLATFORM="$PLATFORM" bash "$SCRIPT" 2>&1)"; then
  case "$out" in
    *"self-verify: v2's nxs verified $ARCHIVE"*) ok "S7 an alpha archive passes the self-verify" ;;
    *) bad "S7 passed without its closing line (got [$out])" ;;
  esac
else
  bad "S7 an alpha archive failed (got [$out])"
fi

echo
echo "self-verify tests: $PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
