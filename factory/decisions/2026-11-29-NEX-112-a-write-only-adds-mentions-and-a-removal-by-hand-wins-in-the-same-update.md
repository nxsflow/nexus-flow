# 2026-11-29 · NEX-112 · A write only adds mentions, and a removal by hand wins in the same update

- Decided by: coder on NEX-112
- Why: RFC 0002 says editing the text never removes a mention, so `create`, `update`, `close`, `reopen` and `note` only add the tickets their texts cite to `mentions`, as one write of the set in the command's own change. When one `nxs ticket update` both sets a text that cites a ticket and names that ticket with `--remove-mention`, the hand's removal wins and the parsed key is not added, since the writer asked for exactly that removal. The note with which a closed PR reopens its ticket (NEX-114) is not parsed: its text is `nxs`'s own and names a URL, in which a false match is the only key it could find.
- Instead of: refusing the update as `--add-mention` and `--remove-mention` of one key are refused, which would make a text that cites a ticket unwritable together with its removal; or parsing `nxs`'s own reopen note, which can only link by accident.
- Topics: tickets, mentions, v2
