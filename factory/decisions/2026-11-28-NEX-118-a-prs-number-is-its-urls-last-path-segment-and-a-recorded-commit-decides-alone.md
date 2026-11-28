# 2026-11-28 · NEX-118 · A PR's number is its URL's last path segment, and a recorded commit decides alone

- Decided by: coder on NEX-118
- Why: RFC 0002 says a PR without a recorded commit is on main when a commit on the base branch "names the key and the PR's number (`(#143)`)", without saying where the number comes from. URLs are not parsed as GitHub's (NEX-114), so the number is the last segment of the URL's path, query and fragment and a trailing `/` left out, when it is all digits; a URL without one gives `false`. The key is named as in any title, a range included, and the number is written exactly `(#n)`. A PR with a recorded commit is on main when that commit is reachable, and a title does not override it, since the RFC reads the title only "without one". A PR's branch does not count for the PR: the RFC names a branch's tip only for a branch linked alone.
- Instead of: parsing `/pull/<n>` alone, which ties the rule to one host; or falling back to the title when the recorded commit is unreachable, which reads a wrong commit as on main.
- Topics: tickets, work-links, derived-state, v2
