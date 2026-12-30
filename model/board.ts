// The board module (RFC 0014): what waits for the owner, in a coordination space. The command is
// `nxs needs-owner`; the collections keep the name of the view the owner reads (RFC 0014,
// "Commands"). Its collections are written into the coordination space only; the storage crate
// refuses them elsewhere (RFC 0014, "Where the board lives").
//
// Every index runs in one space (`scope: "space"`), the coordination space a record is read from.
import { nc } from "@nocentraldb/sdk";

const space = { scope: "space" } as const;

export const board = {
  // One object per entry (RFC 0014, "The entry"): pm names what the entry is about and says it in
  // one line; `nxs` derives or copies everything else. An entry is never deleted: a mistaken one
  // is closed.
  boardEntry: nc.collection(
    {
      // The readable id, `<tag>.<number>`, in the coordination space's one numbering per tag that
      // goals and requests share (RFC 0005, "Goal ids").
      key: nc.string(),
      // A pull request to merge, a ticket to answer, or anything else.
      kind: nc.oneOf(["pr", "ticket", "other"]),
      // The repository that posts it (RFC 0009, "Repositories in the space").
      repository: nc.link("requestsRepository"),
      // For `pr`: the pull request's number, in the posting repository.
      pr: nc.int(),
      // For `pr`: the head pm handed the owner, and the head when the entry was first checked;
      // both written by `nxs` (RFC 0014, "The head").
      head: nc.string(),
      firstHead: nc.string(),
      // The ticket the entry stands for or the PR serves, in the posting repository's space: the
      // source of the ticket's snapshot.
      ticketRef: nc.ref(["ticketsTicket"]),
      // The ticket's snapshot: its key, and its priority 0 to 4 or unset (RFC 0014, "Snapshots").
      ticket: nc.string(),
      ticketPriority: nc.int(),
      // The goal it serves, in the coordination space or the posting repository's space; unset
      // when it serves none.
      goalRef: nc.ref(["goalsGoal"]),
      // The goal's snapshot: its key, title, place among the goals in focus of its space (unset
      // when not in focus), target date, and the kind of space it lives in.
      goalKey: nc.string(),
      goalTitle: nc.string(),
      goalPosition: nc.int(),
      goalTargetDate: nc.string(),
      goalSpace: nc.oneOf(["coordination", "repository"]),
      // For `other`: a link, shown as plain text and never fetched.
      url: nc.string(),
      // What the owner is asked, in one line.
      summary: nc.string(),
      // The entry's own priority, 0 to 4 (`P0` to `P4`).
      priority: nc.int(),
      // Open; done once what it asked has happened; or closed without it.
      state: nc.oneOf(["open", "done", "closed"]),
      // When and by which member `state` last changed.
      stateAt: nc.string(),
      stateBy: nc.string(),
      // The member that last set `priority`.
      priorityBy: nc.string(),
      // Optional: a link to the posting pm's chat, readable by every member of the space.
      chat: nc.string(),
      // RFC 0001's author stop-gap, until R6.
      createdAt: nc.string(),
      createdBy: nc.string(),
    },
    {
      indexes: {
        byKey: nc.index(["key"], { equal: 1, ...space }),
        // The entries of one state, oldest first.
        byState: nc.index(["state", "createdAt"], { equal: 1, ...space }),
        // The entries of one state that name one ticket of one repository: a ticket card.
        byTicket: nc.index(["repository", "ticket", "state"], { equal: 3, ...space }),
        // A repository's entries of one state, oldest first: a pm's own entries.
        byRepository: nc.index(["repository", "state", "createdAt"], { equal: 2, ...space }),
      },
    },
  ),
  // One object per item of an entry's thread (RFC 0014, "The reply"): a reply, or the record of a
  // change of state, priority or head. It is never changed or deleted.
  boardReply: nc.collection(
    {
      // The entry.
      entry: nc.link("boardEntry"),
      // A reply, or the record of a change of state, priority or head.
      kind: nc.oneOf(["reply", "state"]),
      // The reply, or the new value and the reason for the change, Markdown.
      body: nc.string(),
      // On the record of a change of state: the new state. A reader takes what changed from these
      // two fields, never from the body.
      state: nc.oneOf(["open", "done", "closed"]),
      // On the record of a change of priority: the new priority, 0 to 4.
      priority: nc.int(),
      // Who wrote it: a person's device or a pm; written by `nxs` from the member's kind.
      side: nc.oneOf(["person", "pm"]),
      // The member and when: RFC 0001's author stop-gap.
      author: nc.string(),
      at: nc.string(),
    },
    {
      indexes: {
        // An entry's thread, in order.
        byEntry: nc.index(["entry", "at"], { equal: 1, ...space }),
      },
    },
  ),
};

// The account's default coordination (RFC 0014, "Where the board lives"): one record in the
// coordination space that the repositories in no group share, written once, by the person's device
// that creates it. Of two spaces with one, the default is the one created first, ties broken by the
// smaller space id.
export const coordination = {
  coordinationDefault: nc.collection(
    {
      // The member id of the device that wrote it: RFC 0001's author stop-gap.
      author: nc.string(),
      // When it was written, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
      createdAt: nc.string(),
    },
    {
      indexes: {
        byCreatedAt: nc.index(["createdAt"], { ...space }),
      },
    },
  ),
};
