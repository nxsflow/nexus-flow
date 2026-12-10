---
type: feature
tickets: [NXS-344]
---
v2's `nxs prime` now reads the `prime` block in the front matter of the session's role file and prints only the decisions in force for the topics it names.

## Problem
`nxs prime` printed every decision in force to every session, whatever its role.

## Use
`nxs prime` reads the `prime` block in the front matter of the session's role file (`factory/roles/<role>.md` in the working tree). When the block names `topics`, the decisions part holds only the decisions in force with one of those topics, plus every decision with the topic `all`; JSON adds `decision_topics` (the topics sorted, without repeats, then `all`) before `decisions`, and Markdown and the screen say which topics were applied under "Decisions in force". A role file that is missing, or a block that is invalid, does not change what is printed: `nxs prime` prints every decision in force, adds `role_file_error` (`role_file_missing` or `invalid_prime_block`, with a message naming the file and the key) to the role block, and exits 0. `tickets` and `limit` are checked but print no tickets part yet. A device, or a session without a role, reads no role file.
