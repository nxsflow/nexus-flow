#!/usr/bin/env bash
#
# self-verify.sh — the release's in-pipeline trust gate, run by v2's own binary (NXS-413).
#
# The `nxs` inside the just-signed archive updates a copy of itself from that same archive, through
# `nxs self-update` against a /updater served on 127.0.0.1. That is the exact path an installed
# `nxs` takes for every update: it checks the archive's sha256, verifies its minisign signature
# under the public key compiled into the binary (fail-closed: no key, no update), extracts the
# member `nxs` and replaces itself. A signing key that does not match the compiled-in key, a
# checksum that does not match the bytes, or an archive without an `nxs` member fails here, before
# anything is published.
#
# The /updater answer offers the archive under a version one major above the binary's own, because
# `nxs self-update` only takes a strictly newer version. That number exists only in this check: the
# bytes, checksum and signature it offers are the release's own.
#
# Inputs (env):
#   VERSION       the version, X.Y.Z, X.Y.Z-beta.N or X.Y.Z-alpha.N (alpha.yml runs it too, NXS-429);
#                 the binary must report `nxs $VERSION`
#   ARTIFACT_DIR  the folder holding nxf_<VERSION>_<PLATFORM>.tar.gz{,.sha256,.minisig} (default dist)
#   PLATFORM      the archive this runner can execute (default linux-x86_64)
#
# Needs bash, tar, python3 (the local server) and jq. Touches nothing outside its own temp folder.
set -euo pipefail

: "${VERSION:?VERSION required}"
ARTIFACT_DIR="${ARTIFACT_DIR:-dist}"
PLATFORM="${PLATFORM:-linux-x86_64}"

archive="${ARTIFACT_DIR}/nxf_${VERSION}_${PLATFORM}.tar.gz"
for f in "$archive" "$archive.sha256" "$archive.minisig"; do
  [ -f "$f" ] || { echo "::error::self-verify: missing $f"; exit 1; }
done

work="$(mktemp -d "${TMPDIR:-/tmp}/nxs-self-verify.XXXXXX")"
server_pid=""
cleanup() {
  if [ -n "$server_pid" ]; then
    kill "$server_pid" 2>/dev/null || true
    wait "$server_pid" 2>/dev/null || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

# The binary under test: the archive's own `nxs`, extracted by its exact member name.
mkdir -p "$work/candidate" "$work/install" "$work/config" "$work/srv"
tar -xzf "$archive" -C "$work/candidate" nxs \
  || { echo "::error::self-verify: $archive has no member nxs"; exit 1; }
chmod 755 "$work/candidate/nxs"

reported="$("$work/candidate/nxs" --version)"
[ "$reported" = "nxs $VERSION" ] \
  || { echo "::error::self-verify: the binary reports '$reported', expected 'nxs $VERSION'"; exit 1; }
echo "the binary reports: $reported"

major="${VERSION%%.*}"
offered="$((major + 1)).0.0"

# Serve the archive and a /updater answer on a free loopback port. http.server ignores the query
# string, so `/updater?channel=…` reads the file `updater`.
cp "$archive" "$work/srv/archive.tar.gz"
port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()')"
base="http://127.0.0.1:${port}"
jq -n \
  --arg version "$offered" \
  --arg url "${base}/archive.tar.gz" \
  --arg sha256 "$(awk '{print $1; exit}' "$archive.sha256")" \
  --rawfile signature "$archive.minisig" \
  '{version: $version, pub_date: "1970-01-01T00:00:00Z", notes: "self-verify", url: $url,
    sha256: $sha256, signature: $signature}' > "$work/srv/updater"
(cd "$work/srv" && exec python3 -m http.server "$port" --bind 127.0.0.1) >/dev/null 2>&1 &
server_pid=$!
for _ in $(seq 1 50); do
  curl -fsS -o /dev/null "${base}/updater" 2>/dev/null && break
  sleep 0.1
done

cp "$work/candidate/nxs" "$work/install/nxs"
if ! out="$(env NXF_BASE_URL="$base" NXF_CONFIG_DIR="$work/config" HOME="$work" \
  "$work/install/nxs" self-update --channel beta 2>&1)"; then
  echo "$out"
  echo "::error::self-verify: nxs self-update refused the release archive (checksum, signature or member)"
  exit 1
fi
echo "$out"
case "$out" in
  *"$offered"*) ;;
  *)
    echo "::error::self-verify: nxs self-update did not report the update to the offered archive"
    exit 1
    ;;
esac

# The installed copy is now the one self-update extracted from the archive.
cmp -s "$work/install/nxs" "$work/candidate/nxs" \
  || { echo "::error::self-verify: the binary self-update installed is not the archive's nxs"; exit 1; }
echo "self-verify: v2's nxs verified ${archive##*/} (sha256 and minisign under its compiled-in key)"
