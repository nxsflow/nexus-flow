// nexus-flow's NoCentralDB model (RFC 0001, "The model"): one model for the whole app, with
// every collection of every module. `ncdb model build` writes model.lock.json from it, and the
// Rust code reads only that lock, so building nxs needs neither Node nor ncdb.
//
// A collection's name is its module's name in lower case followed by the collection's own name
// in upper camel case; the frame's own collections use the prefix `space`. The model only grows:
// a field or collection, once on v2, is never renamed or removed.
import { nc } from "@nocentraldb/sdk";

import { board, coordination } from "./board.ts";
import { decisions } from "./decisions.ts";
import { factory } from "./factory.ts";
import { genesis } from "./genesis.ts";
import { goals } from "./goals.ts";
import { migration } from "./migration.ts";
import { requests } from "./requests.ts";
import { status } from "./status.ts";
import { tickets } from "./tickets.ts";

export const model = nc.model({
  // The role record (RFC 0001, "The role record"): one record per member nexus-flow added to a
  // space, written by the member that adds it.
  spaceMember: nc.collection({
    // The NoCentralDB member id.
    member: nc.string(),
    // `owner`, `developer`, `pm`, `app`, `migration`, or the role of a session (`coder`, ...).
    role: nc.string(),
    // For a session: the ticket it was started on, if any.
    ticket: nc.ref(["ticketsTicket"]),
    // The member's ticket tag, two characters such as `ka`, which starts the keys of the
    // tickets it creates; unset for a member that has none (RFC 0002, "Ticket ids").
    tag: nc.string(),
    // For a session: when the member that added it wrote this record, in UTC,
    // `YYYY-MM-DDTHH:MM:SSZ` (RFC 0011, "The role record").
    added: nc.string(),
    // For a session: RFC 0011's `session_name`, the name its sign-in showed on the broker's
    // page, such as `nxs session pm on runner-7f3a`; unset when the member that added it did not
    // know it. A field name takes letters and digits only.
    sessionName: nc.string(),
  }, {
    indexes: {
      // A member's record in one space: `nxs member list` reads the role of each current member
      // by it, and `nxs member add` finds the record of a member it adds again.
      byMember: nc.index(["member"], { equal: 1, scope: "space" }),
      // Every record in one space, in tag order: `nxs member add` and `nxs member retag` read the
      // tags in use by it, and `nxs member list` finds the tags two current members share.
      byTag: nc.index(["tag", "member"], { equal: 0, scope: "space" }),
    },
  }),
  // The space's kind (RFC 0001, "The model", **One model, both kinds of space.**): one object,
  // written in the change after the space is created, which every reader reads, a caller that
  // opens the space by id alone included. The storage crate writes it only when it creates the
  // space, and refuses every later write of it.
  spaceKind: nc.collection({
    kind: nc.oneOf(["repository", "coordination", "ad-hoc", "factory"]),
  }, {
    indexes: {
      // Every marker of one space: the storage crate reads the kind by it when it opens the space.
      byKind: nc.index(["kind"], { equal: 0, scope: "space" }),
    },
  }),
  // The repository's origin (RFC 0012, "The repository's origin in the space"; NXS-553): one
  // object per repository space, the git remote `origin` cut into host, org and repo, never the URL,
  // which can carry a token. Written once, by a device of the person's account at `nxs init` or at
  // the first `nxs sync` of a space that holds none; the storage crate refuses it elsewhere and
  // refuses every write of it through its write path.
  spaceOrigin: nc.collection({
    // The host, in lower case, without a scheme, user or port, such as `github.com`.
    host: nc.string(),
    // Every path segment but the last, joined by `/`: `nxsflow`, or `group/subgroup`.
    org: nc.string(),
    // The last path segment, without a trailing `.git`.
    repo: nc.string(),
    // The member id of the member that wrote it: RFC 0001's author stop-gap.
    author: nc.string(),
    // When it was written, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    createdAt: nc.string(),
  }, {
    indexes: {
      // The space's origin is the object created first, ties broken by the smaller object id.
      byCreatedAt: nc.index(["createdAt"], { scope: "space" }),
    },
  }),
  // The factory space a repository or coordination space owns (RFC 0013, "The factory space",
  // **Finding it.**): one object in the space it belongs to, written once, by the device that
  // creates the factory space. The space's factory space is the object created first, ties broken
  // by the smaller object id; the storage crate refuses every write of it through its write path.
  spaceFactory: nc.collection({
    // The factory space's id.
    space: nc.string(),
    // The member id of the device that wrote it: RFC 0001's author stop-gap.
    author: nc.string(),
    // When it was written, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    createdAt: nc.string(),
  }, {
    indexes: {
      byCreatedAt: nc.index(["createdAt"], { scope: "space" }),
    },
  }),
  // The repository's side of its join to a coordination (RFC 0013, "The coordination join lives
  // in the spaces"), in the repository space. The repository's coordination is the newest record
  // whose `left` is unset, ordered by `at`, then by object id.
  spaceCoordination: nc.collection({
    // The coordination space's id.
    space: nc.string(),
    // Set when the repository left that coordination.
    left: nc.boolean(),
    // The member id of the member that wrote it: RFC 0001's author stop-gap.
    author: nc.string(),
    // When it was written, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    at: nc.string(),
  }, {
    indexes: {
      byAt: nc.index(["at"], { scope: "space" }),
    },
  }),
  // The merge of a second copy of the project into the account's space (RFC 0012, "When a second
  // copy of the project merges"; NXS-554): one object per merge, in the space merged into. Only
  // the merge writes it, through the store's write path for the merge; its state changes as it
  // goes on.
  spaceMerge: nc.collection({
    // The copy's space id.
    from: nc.string(),
    // The member id of the device that merges, in this space.
    member: nc.string(),
    // RFC 3339.
    startedAt: nc.string(),
    endedAt: nc.string(),
    state: nc.oneOf(["copying", "linking", "complete"]),
    // How many objects the merge copies.
    objects: nc.int(),
  }, {
    indexes: {
      // A copy's merges, oldest first: the next `nxs sync` finds a merge that stopped by it.
      byFrom: nc.index(["from", "startedAt"], { equal: 1, scope: "space" }),
    },
  }),
  // One record per object a merge copied, written in the change that creates the object, and
  // never changed after it. Only the merge writes it.
  spaceMergeRecord: nc.collection({
    // The merge that wrote it.
    merge: nc.link("spaceMerge"),
    // The copied object's collection.
    collection: nc.string(),
    // The object's id in the copy.
    source: nc.string(),
    // The new object's id, as text, since a link names one collection.
    target: nc.string(),
  }, {
    indexes: {
      // A merge's records by the copy's id: a merge that stopped rebuilds its map by it.
      bySource: nc.index(["merge", "source"], { equal: 1, scope: "space" }),
      // The record of a copied object: `nxs ticket history` reads it.
      byTarget: nc.index(["target"], { equal: 1, scope: "space" }),
    },
  }),
  ...tickets,
  ...decisions,
  ...goals,
  ...requests,
  ...migration,
  ...status,
  ...genesis,
  ...factory,
  ...board,
  ...coordination,
});
