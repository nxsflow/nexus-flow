// The goals module (RFC 0005, RFC 0013 "Goals"): the goals a repository settles alone, in its
// repository space, and those a group of repositories focuses on, in its coordination space. One
// collection, written into those two kinds of space only; the storage crate refuses it elsewhere.
//
// Every index runs in one space (`scope: "space"`), the space a goal is read from.
import { nc } from "@nocentraldb/sdk";

const space = { scope: "space" } as const;

export const goals = {
  // One object per goal (RFC 0005, "The goal"). A goal is never deleted: one that no longer
  // matters is `dropped`. It holds no list of the tickets that serve it; each ticket names the
  // goal through a `ticketsReference` in its repository space.
  goalsGoal: nc.collection(
    {
      // The readable id, the creating member's tag in the goal's space, a dot and a number, such
      // as `cb.3`; set once, when the goal is created (RFC 0005, "Goal ids"). In a repository
      // space it shares one numbering per tag with the space's tickets.
      key: nc.string(),
      // The goal in one line.
      title: nc.string(),
      // Why it matters, Markdown; optional.
      description: nc.string(),
      // What "reached" means, as a check a person can make; optional.
      reachedWhen: nc.string(),
      // Where the goal stands; `nxs` reads a goal with no status as `later` (RFC 0005, "Status").
      // `moved`: the goal moved to the coordination space, where `movedTo` names it (RFC 0013,
      // "Moving a goal to the coordination").
      status: nc.oneOf(["proposed", "focus", "later", "reached", "dropped", "moved"]),
      // Its place among the goals in focus, compared by its bytes; unset for a goal not in focus
      // (RFC 0005, "The order of the goals in focus").
      rank: nc.string(),
      // RFC 3339 UTC instant since which it has had this status.
      statusAt: nc.string(),
      // Why the status last changed, if a reason was given.
      statusComment: nc.string(),
      // Who answers for the goal: `account:<fingerprint>` or `member:<member id>`, as RFC 0002's
      // `assignee`; optional.
      owner: nc.string(),
      // RFC 3339 instant of the create.
      createdAt: nc.string(),
      // The member id of the member that created the goal: RFC 0001's author stop-gap.
      createdBy: nc.string(),
      // The member id of the member that set the status and the rank.
      statusBy: nc.string(),
      // The date the goal is to be reached by, `YYYY-MM-DD`, a calendar day without a time zone;
      // unset for none (RFC 0014, "A goal's target date").
      targetDate: nc.string(),
      // For a goal of the coordination space, the repository it serves, its consumer; unset for a
      // repository goal, and for a coordination goal added before goals named one (RFC 0013,
      // "Goals").
      consumer: nc.link("requestsRepository"),
      // On a repository goal that moved: the coordination goal it became. Set once, by the move;
      // the storage crate refuses it on a coordination goal (`goal_move_is_one_way`).
      movedTo: nc.ref(["goalsGoal"]),
      // On a coordination goal a move created: the repository goal it came from. The storage
      // crate refuses it on a repository goal (`goal_move_is_one_way`).
      movedFrom: nc.ref(["goalsGoal"]),
    },
    {
      indexes: {
        // The goals of one status: those in focus in their order, the others longest-standing
        // first, since only a goal in focus has a rank.
        byStatus: nc.index(["status", "rank", "statusAt"], { equal: 1, ...space }),
        byKey: nc.index(["key"], { equal: 1, ...space }),
      },
    },
  ),
  // A repository that contributes to a coordination goal (RFC 0013, "Goals"): one object each,
  // since NoCentralDB has no field of many references. Added and never removed.
  goalsContributor: nc.collection(
    {
      // The coordination goal.
      goal: nc.link("goalsGoal"),
      // The `requestsRepository` record of the contributing repository.
      repository: nc.link("requestsRepository"),
      // RFC 3339 instant of the add.
      addedAt: nc.string(),
      // The member id of the member that added it.
      addedBy: nc.string(),
    },
    {
      indexes: {
        // The contributors of one goal, in the order they were added.
        byGoal: nc.index(["goal", "addedAt"], { equal: 1, ...space }),
      },
    },
  ),
};
