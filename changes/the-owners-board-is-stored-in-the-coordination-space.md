---
type: feature
tickets: [NXS-651]
facade: breaking
---
The coordination space now stores the owner's board: entries waiting on the owner, their replies, and the record that marks an account's default coordination. A goal can carry a target date, and a repository's record can carry a ticket link.

## Problem
A question or a PR that waited on the owner had no place in the database: pm handed it to the coordinator by hand, and nothing kept it until the owner answered. A goal had no date it was due by, and a repository in no coordination had nowhere to put such an entry.

## Use
The model gains the collections `boardEntry`, `boardReply` and `coordinationDefault`, `targetDate` on `goalsGoal` (a calendar day, `YYYY-MM-DD`) and `ticketLink` on `requestsRepository` (an `https://` URL template with `{ticket}`). Older versions ignore the new fields. The commands that write them come with the next changes of NXS-651. On the seam, `NewGoal`, `GoalEdit` and `Goal` gain the field `target_date: Option<String>`, and `Repository` gains `ticket_link: Option<String>`, so a struct literal of one of them must now name the field or end with `..Default::default()` where the type has a default; `GoalError` gains the variant `TargetDateInvalid`. `CoordinationError` gains the variant `NotACoordination { space, kind }`: the space `nexus-flow.toml` names as the coordination space is held as a space of another kind, and the message now says so instead of saying that the file names none. `nxs` gives it the same error kind as before, `validation`. `Opened` gains `named_as(kind)`.
