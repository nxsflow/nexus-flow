# 2026-12-05 · NXS-330 · `nxs` prints for whoever reads it: a screen in a terminal, JSON otherwise

- Decided by: Carsten (the owner approved the design of the pretty terminal output on 2026-12-05)
- Why: a person at a terminal reads a formatted, coloured screen better than a line of JSON, and an agent's Bash tool or a pipe such as `| jq` keeps getting JSON byte for byte, so nothing that reads `nxs` today breaks
- Instead of: JSON everywhere unless `--md`, or choosing the format from environment variables such as `CLAUDECODE`
- Topics: cli-output, nxs

## The rule

- **stdout is a terminal:** a formatted, coloured screen for a person, the pretty format.
- **stdout is not a terminal** (an agent's Bash tool, a pipe): JSON, exactly as before, byte for byte.
- **`--md`:** Markdown, exactly as before, in a terminal too.
- **`--json`:** JSON, in a terminal too.

Only whether stdout is a terminal decides. Colour is off when `NO_COLOR` is set or `TERM=dumb`. A global `-v` / `--verbose` shows the fields the pretty view hides. An error in the pretty format is three lines on stderr (a red `✗ <what failed>`, a dim "what to do", a dim `[<code>]`) with the exit code unchanged; a warning is a yellow `! <text>` on stderr.

## The owner's answers

- **F1:** environment variables such as `CLAUDECODE` are not read; only whether stdout is a terminal decides.
- **F2:** `--md` stays the Markdown format, for agents and for text to paste into a ticket or a PR.
- **F3:** a list shows five columns by default: key, type, status, priority and title; `-v` adds assignee, labels and due. More generally, the pretty view leaves out what nobody types (object ids, account fields, file lists) and shows it with `-v`.
- **F4:** the pretty format lives only in the CLI (`crates/nxs-v2/src/output/` and the command modules). The seam and the JSON do not change.
