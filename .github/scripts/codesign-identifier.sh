#!/usr/bin/env bash
# codesign-identifier.sh <binary> <identifier>
#
# Fails unless <binary>'s code signature carries exactly <identifier> (NXS-525). release.yml and
# alpha.yml run it right after `codesign -i`, before notarizing: the macOS keychain lets a signed
# update of nxs open the device keys only while the identifier and the team stay the same, so a
# signature whose identifier codesign took from the file name must never ship.
set -euo pipefail

bin="${1:?usage: codesign-identifier.sh <binary> <identifier>}"
want="${2:?usage: codesign-identifier.sh <binary> <identifier>}"

# codesign writes the display to stderr.
if ! display="$(codesign --display --verbose=4 "$bin" 2>&1)"; then
  echo "::error::codesign cannot read the signature of $bin: $display"
  exit 1
fi
got="$(printf '%s\n' "$display" | sed -n 's/^Identifier=//p' | head -n 1)"
if [ "$got" != "$want" ]; then
  echo "::error::$bin is signed with the identifier '${got:-none}', expected '$want'"
  exit 1
fi
echo "$bin is signed with the identifier $want"
