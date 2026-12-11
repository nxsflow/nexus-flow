// The genesis module's copy of GENESIS in the repository space (RFC 0004, "GENESIS in the
// repository space"; NXS-426): one object per repository space, written into the repository space
// only; the storage crate refuses it elsewhere. Its body is rich text, written from the base
// branch's factory/GENESIS.md as the smallest edits of the blocks a change touches, never as a
// second full copy; manufakt.io reads it, and edits it through NoCentralDB's editor binding.
import { nc } from "@nocentraldb/sdk";

const space = { scope: "space" } as const;

export const genesis = {
  genesisText: nc.collection(
    {
      // GENESIS, as rich text. The vocabulary declares the node that carries the mark of the rules
      // on what comes back to the owner, `<!-- nexus-flow: owner-rules -->` in the file (RFC 0004,
      // "The mark in the space"; NOC-902).
      body: nc.richText({ vocabulary: { nodes: ["nexusFlowOwnerRules"] } }),
      // The full object id of the base branch's commit whose GENESIS the body last took changes
      // from.
      commit: nc.string(),
      // That commit's committer date, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
      committedAt: nc.string(),
      // That commit's title, as git's `%s` writes it.
      subject: nc.string(),
      // The base branch it was read from, such as `main`.
      base: nc.string(),
      // When nexus-flow last wrote a change from git into the body, in UTC, by the writer's clock.
      copiedAt: nc.string(),
      // The member id of the member that wrote that change: RFC 0001's author stop-gap.
      author: nc.string(),
      // When the object was created, in UTC; written once.
      createdAt: nc.string(),
    },
    {
      indexes: {
        // The space's GENESIS is the object created first, ties broken by the smaller object id.
        byCreatedAt: nc.index(["createdAt"], space),
      },
    },
  ),
};
