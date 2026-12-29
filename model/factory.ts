// The factory module (RFC 0013, "The factory lives in the spaces"): a repository's or a
// coordination's rules in a factory space of their own, where no agent is a writer, and the
// proposals to change them in the space the proposer can write. The storage crate accepts
// `factoryText`, `factoryRole` and `factoryChange` only in a factory space, `factoryProposal` only
// in a repository or coordination space, and `factoryCopy` only in an ad-hoc space.
//
// Every index runs in one space (`scope: "space"`).
import { nc } from "@nocentraldb/sdk";

const space = { scope: "space" } as const;

export const factory = {
  // One text per part (RFC 0013, "The factory texts"). Should two objects of one part exist, the
  // one created first is the text, as for GENESIS.
  factoryText: nc.collection(
    {
      // Which text.
      part: nc.oneOf([
        "factory",
        "config",
        "status-note",
        "merge-gate-rules",
        "merge-gate-prompt",
        "merge-gate-schema",
      ]),
      // The text, as rich text.
      body: nc.richText(),
      // The first 16 hex digits of the SHA-256 of the body rendered as Markdown with LF line
      // endings.
      version: nc.string(),
      // When the object was created, in UTC.
      createdAt: nc.string(),
    },
    {
      indexes: {
        // The text of a part: the object created first, ties broken by the smaller object id.
        byPart: nc.index(["part", "createdAt"], { equal: 1, ...space }),
      },
    },
  ),
  // One role (RFC 0013, "The factory texts"). A role exists when its record exists and is not
  // retired.
  factoryRole: nc.collection(
    {
      // The role's name, matching `^[a-z][a-z0-9-]{0,62}$`, and never a frame role.
      name: nc.string(),
      // The role's instructions, without front matter.
      body: nc.richText(),
      // The role's `prime` block as YAML; unset for none.
      prime: nc.string(),
      // Set when the role is retired; a retired role starts no new session.
      retired: nc.boolean(),
      // As for `factoryText`, computed from `prime` and the body together.
      version: nc.string(),
      // When the object was created, in UTC.
      createdAt: nc.string(),
    },
    {
      indexes: {
        // A role by its name: the object created first, ties broken by the smaller object id.
        byName: nc.index(["name", "createdAt"], { equal: 1, ...space }),
        // Every role of the space, oldest first: what a list of every part and the check that a
        // space holds only what `nxs init` wrote read (beyond RFC 0013's one index, NXS-635).
        byCreatedAt: nc.index(["createdAt"], space),
      },
    },
  ),
  // A proposed change to a rule (RFC 0013, "Changing a rule"), in the space the proposer can
  // write: the repository space, or the coordination space for the coordination's rules. Never
  // deleted.
  factoryProposal: nc.collection(
    {
      // Its readable id, in the form of a ticket key, from the proposer's tag.
      key: nc.string(),
      // What it changes: `factory`, `config`, `status-note`, `merge-gate-rules`,
      // `merge-gate-prompt`, `merge-gate-schema`, `genesis`, `role:<name>` or `retire-role:<name>`.
      target: nc.string(),
      // The `version` of the target it was written against; unset for a new role.
      baseVersion: nc.string(),
      // The whole proposed text as Markdown, a role's `prime` block as front matter before it.
      body: nc.string(),
      // Why, in one paragraph.
      why: nc.string(),
      // The ticket it comes from, if any.
      ticket: nc.ref(["ticketsTicket"]),
      // Where it stands.
      status: nc.oneOf(["open", "accepted", "declined", "withdrawn"]),
      // When, by which member and why the status last changed.
      statusAt: nc.string(),
      statusBy: nc.string(),
      statusComment: nc.string(),
      // RFC 0001's author stop-gap.
      createdAt: nc.string(),
      createdBy: nc.string(),
    },
    {
      indexes: {
        byKey: nc.index(["key"], { equal: 1, ...space }),
        // The proposals of one status, oldest first: `nxs factory proposals --status` and the open
        // proposal `nxs factory list` names for each part. Beyond the RFC, as the list indexes of
        // the roles and the changes are (NXS-637).
        byStatus: nc.index(["status", "createdAt"], { equal: 1, ...space }),
        // Every proposal, oldest first: `nxs factory proposals` without `--status`.
        byCreatedAt: nc.index(["createdAt"], space),
      },
    },
  ),
  // The history of a factory space (RFC 0013, "Changing a rule"): one record per change of a
  // text, written in the same change as the text, and never changed after it.
  factoryChange: nc.collection(
    {
      // As on the proposal.
      target: nc.string(),
      // The target's `version` before the change; unset for the first text.
      previous: nc.string(),
      // Its `version` after.
      version: nc.string(),
      // The unified diff of the Markdown from `previous` to `version`, with three lines of context.
      diff: nc.string(),
      // The reason, the proposal's or the editor's.
      why: nc.string(),
      // The proposal it accepts, if any.
      proposal: nc.ref(["factoryProposal"]),
      // The ticket, the proposal's or the editor's, if any.
      ticket: nc.ref(["ticketsTicket"]),
      // Whether a person wrote it, `nxs factory install` wrote a shipped default, or
      // `nxs factory import` brought it from a file.
      source: nc.oneOf(["person", "shipped-default", "import"]),
      // The member id of the person's device, and when: RFC 0001's author stop-gap.
      by: nc.string(),
      at: nc.string(),
    },
    {
      indexes: {
        // The changes of one part, oldest first.
        byTarget: nc.index(["target", "at"], { equal: 1, ...space }),
        // Every change of the space, oldest first, for the same readers (NXS-635).
        byAt: nc.index(["at"], space),
      },
    },
  ),
  // A copy of a rule pm writes into a role's ad-hoc space (RFC 0013, "How a role session reads
  // its rules"): one object per version, readers take the newest by `copiedAt`.
  factoryCopy: nc.collection(
    {
      // `factory`, `config`, `genesis` or `role:<name>`, the session's own role.
      target: nc.string(),
      // The factory space's id.
      source: nc.string(),
      // The `version` of the text it copies.
      version: nc.string(),
      // The text as Markdown, a role's `prime` block as front matter.
      body: nc.string(),
      // When pm wrote it.
      copiedAt: nc.string(),
    },
    {
      indexes: {
        // The copies of one target, oldest first.
        byTarget: nc.index(["target", "copiedAt"], { equal: 1, ...space }),
      },
    },
  ),
};
