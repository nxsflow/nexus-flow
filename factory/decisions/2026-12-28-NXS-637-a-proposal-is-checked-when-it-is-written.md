# 2026-12-28 · NXS-637 · A proposal is checked when it is written, and refuses with codes of its own

- Decided by: coder on NXS-637, agreed by pm for the key and for the role session's refusal
- Why: RFC 0013 names what a proposal holds and who may change it, but not what a proposal that no rule could take does, nor the codes of its refusals. `nxs factory propose` checks before it writes:
  - the target names a part, `genesis`, `role:<name>` or `retire-role:<name>`, with a role's name never one of the frame's (`owner`, `developer`, `app`, `migration`, `ci`), otherwise `factory_target_invalid`;
  - a retirement names a role that exists, otherwise `factory_part_missing`;
  - the text is not empty, otherwise `factory_proposal_empty`;
  - a role's front matter is a `prime` block the current parser reads, otherwise `invalid_prime_block`;
  - a reason is given, otherwise `validation`.
  The base is the version of the target as it stands, and none for a new role or for a part that had no text, so it reads the factory space: a database that does not hold it, such as a role session's, is refused with `factory_space_not_held` until the session reads its copies (NXS-639), as its `show` is. The key takes the ticket-key form from the proposer's tag and shares the tag's counter with the space's tickets; a ticket's key is minted among the proposals too, and a device without a tag is refused as at ticket creation. Only an open proposal changes: anything else is `factory_proposal_not_open`. A key that names none is `factory_proposal_not_found`. A withdrawal by anyone but the proposer is `not_the_proposer`. A decline needs a person's device, else `factory_change_needs_a_person`.
- Instead of: writing any proposal and finding its faults at accept, when the proposer has moved on; a key counter of its own for proposals, whose keys would then collide with the tickets' in the space's one key form.
- Topics: factory
