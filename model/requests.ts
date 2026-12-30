// The requests module (RFC 0009): the work a group of repositories asks of each other, in its
// coordination space. Its collections are written into the coordination space, and copies of
// requests into a role session's ad-hoc space; the storage crate refuses them elsewhere (RFC 0009,
// "The coordination space", "Members and roles").
//
// Every index runs in one space (`scope: "space"`), the coordination space a record is read from.
import { nc } from "@nocentraldb/sdk";

const space = { scope: "space" } as const;

export const requests = {
  // One object per repository of the group (RFC 0009, "Repositories in the space"), so that a
  // request can be addressed to it by name. A record is never deleted: a repository that leaves
  // the group sets `left`, and requests to and from it stay readable.
  requestsRepository: nc.collection(
    {
      // The repository's short name, such as `central-infra`; by default the last path segment
      // of the git remote `origin`, without `.git`.
      name: nc.string(),
      // The repository space's id, as `nexus-flow.toml` names it.
      space: nc.string(),
      // Set when the repository has left the group; unset otherwise.
      left: nc.boolean(),
      // A link template with the placeholder `{ticket}`, for a repository whose tickets live
      // outside nexus-flow; unset otherwise (RFC 0014, "The ticket link").
      ticketLink: nc.string(),
    },
    {
      indexes: {
        // Every record in name order: `nxs repository list`, and the records that hold a name.
        byName: nc.index(["name", "space"], { equal: 0, ...space }),
        // A repository's own records, found by its space when it joins again or leaves.
        bySpace: nc.index(["space"], { equal: 1, ...space }),
      },
    },
  ),
  // One object per request (RFC 0009, "The request"): work one repository of the group asks of
  // another. A copy in a role session's ad-hoc space is a `requestsRequest` too, which names the
  // request it copies by `source` (RFC 0009, "Members and roles").
  requestsRequest: nc.collection(
    {
      // The readable id, the creating member's tag in the coordination space, a dot and a
      // number, such as `ka.7`, counted with the goals' keys; set once, when the request is
      // created (RFC 0009, "Request ids").
      key: nc.string(),
      // What is asked, in one line.
      title: nc.string(),
      // The request in full, Markdown.
      body: nc.string(),
      // The repository that asks.
      from: nc.link("requestsRepository"),
      // The repository asked.
      to: nc.link("requestsRepository"),
      // Where the request stands (RFC 0009, "Status").
      status: nc.oneOf(["open", "accepted", "declined", "done"]),
      // The goal the request serves, if any (RFC 0009, "Goals and ranking").
      goal: nc.link("goalsGoal"),
      // The member id of the member that opened it, and when, as RFC 3339 UTC: RFC 0001's
      // author stop-gap.
      openedBy: nc.string(),
      openedAt: nc.string(),
      // RFC 3339 UTC instant `status` last changed.
      statusAt: nc.string(),
      // Only on a copy in a role session's ad-hoc space: the request it copies.
      source: nc.ref(["requestsRequest"]),
    },
    {
      indexes: {
        // A repository's incoming requests of one status, oldest first.
        byTo: nc.index(["to", "status", "openedAt"], { equal: 2, ...space }),
        // A repository's outgoing requests of one status, oldest first.
        byFrom: nc.index(["from", "status", "openedAt"], { equal: 2, ...space }),
        // A goal's requests of one status.
        byGoal: nc.index(["goal", "status"], { equal: 2, ...space }),
        // The copy of a request in a session's ad-hoc space.
        bySource: nc.index(["source"], { equal: 1, ...space }),
        byKey: nc.index(["key"], { equal: 1, ...space }),
      },
    },
  ),
  // One object per entry of a request's thread (RFC 0009, "The thread"): a comment, or the record
  // of a status change. An entry is never changed after it is written.
  requestsComment: nc.collection(
    {
      // The request.
      request: nc.link("requestsRequest"),
      // A comment, or the record of a status change.
      kind: nc.oneOf(["comment", "status"]),
      // For `kind: status`, the new status.
      status: nc.oneOf(["open", "accepted", "declined", "done"]),
      // The comment, or the reason for a status change, Markdown.
      body: nc.string(),
      // The member id of the member that wrote it, and when, as RFC 3339 UTC: RFC 0001's author
      // stop-gap.
      author: nc.string(),
      at: nc.string(),
    },
    {
      indexes: {
        // A request's thread, in order.
        byRequest: nc.index(["request", "at"], { equal: 1, ...space }),
      },
    },
  ),
};
