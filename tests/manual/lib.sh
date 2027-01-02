# shellcheck shell=bash
# What the manual sync tests (sync-another-device.sh, sync-new-account.sh) share (NXS-702): they
# say which account `nxs sync` needs before it starts, and when it fails, the summary names why.
# Sourced, not run. Written for the bash 3.2 and BSD sed a Mac has as well as for Linux.
# tests/manual-sync.test.sh tests it with a fake nxs.

# The page of manufakt.io's stage <stage>, where a browser shows which account is signed in.
stage_page() { # stage_page <stage>
	case "$1" in
	prod) printf 'https://app.manufakt.io' ;;
	*) printf 'https://app.%s.manufakt.io' "$1" ;;
	esac
}

# What the person checks in the browser before `nxs sync` opens it. A browser stays signed in to
# manufakt.io, and `nxs sync` takes whichever account it finds there: in the run that asked for
# this (NXS-673), the browser still held the test account sync-new-account.sh had made.
account_hint() { # account_hint <stage> existing|new [address]
	local page
	page="$(stage_page "$1")"
	case "$2" in
	existing)
		cat <<EOF

  WHICH ACCOUNT: the one that already holds this project's space, the one your first device
  syncs with. Not a test account that tests/manual/sync-new-account.sh made: a browser that ran
  that script may still be signed in with it.

  Check it now: open $page in the browser you will use. If it shows another account
  signed in, sign out there and sign in with your existing account before you go on.
EOF
		;;
	new)
		cat <<EOF

  WHICH ACCOUNT: a new one, signed up with $3. A browser that is already signed in to
  manufakt.io would connect nxs to that account instead.

  Check it now: open $page in the browser you will use. If it shows an account signed
  in, sign out there (or use a private window as your default browser) before you go on.
EOF
		;;
	esac
}

# Runs <command...> with its stderr copied to <file>: the person still sees it, stdout stays the
# terminal (nxs draws its menu there), and the command's exit code is returned.
run_sync() { # run_sync <file> <command...>
	local file="$1" rc=0
	shift
	# In an `||` list, a failing pipeline stops no `set -e` script before its status is read.
	{
		"$@" 2>&1 1>&3 3>&- | tee "$file" >&2 3>&-
		rc="${PIPESTATUS[0]}"
	} 3>&1 || true
	return "$rc"
}

# "[<code>] <text>" for the error nxs printed to <file>, or nothing when it printed none. The code
# comes from the `[code]` line only when it is snake_case. The text is the `✗` line with its links
# and long hex strings replaced; of what is left, only plain words (letters, one hyphen or
# apostrophe inside), short numbers and the punctuation around them are kept, anything else becomes
# `…`. So an address, an account or device id, a pairing code or a path never reaches the summary,
# whatever form it takes. The `run …` hint line is not used.
sync_error() { # sync_error <file>
	local file="$1" esc=$'\033' clean line code="" text="" found=""
	local code_re='^[[:space:]]*\[([a-z][a-z0-9_]{0,63})\][[:space:]]*$'
	[ -s "$file" ] || return 0
	clean="$(sed "s/${esc}\[[0-9;]*m//g" "$file")"
	while IFS= read -r line; do
		if [[ "$line" =~ $code_re ]]; then code="${BASH_REMATCH[1]}"; fi
		line="${line#"${line%%[![:space:]]*}"}"
		case "$line" in "✗ "*)
			text="${line#"✗ "}"
			found=yes
			;;
		esac
	done <<<"$clean"
	[ -n "$found" ] || [ -n "$code" ] || return 0
	text="$(sed -E 's#[A-Za-z][A-Za-z0-9+.-]*://[^[:space:]]*#<link>#g; s#[0-9A-Fa-f]{16,}#<hex>#g' <<<"$text")"
	local word_re="^[A-Za-z]+([-'][A-Za-z]+)?$" number_re='^[0-9]{1,4}[a-z]{0,2}$'
	local out="" word core pre suf last=""
	local -a words=()
	read -r -a words <<<"$text" || true
	for word in ${words[@]+"${words[@]}"}; do
		core="$word" pre="" suf=""
		while [ -n "$core" ]; do
			case "${core:0:1}" in
			"(") pre="$pre(" core="${core:1}" ;;
			'"' | "'" | '`') core="${core:1}" ;;
			*) break ;;
			esac
		done
		while [ -n "$core" ]; do
			case "${core: -1}" in
			")" | "." | "," | ";" | ":" | "!" | "?") suf="${core: -1}$suf" core="${core%?}" ;;
			'"' | "'" | '`') core="${core%?}" ;;
			*) break ;;
			esac
		done
		if [ "$core" = "<link>" ] || [ "$core" = "<hex>" ] || [[ "$core" =~ $number_re ]] ||
			{ [ "${#core}" -le 24 ] && [[ "$core" =~ $word_re ]]; }; then
			last=""
		else
			core="…"
			[ -z "$pre$suf" ] && [ "$last" = "…" ] && continue
			last="…"
		fi
		out="${out:+$out }$pre$core$suf"
	done
	if [ "${#out}" -gt 160 ]; then out="${out:0:160}…"; fi
	printf '[%s] %s\n' "${code:-no code}" "$out"
}

# The error of the failed `nxs sync` whose stderr <file> holds, on the terminal and in the summary
# (the scripts' `record`).
record_sync_error() { # record_sync_error <file>
	local said
	said="$(sync_error "$1")"
	[ -n "$said" ] || said="(nxs printed no error)"
	printf '    nxs said: %s\n' "$said"
	record "      nxs said: $said"
}
