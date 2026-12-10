---
type: feature
tickets: [NXS-280]
---
The store refuses a write into a space of the wrong kind with a code that names the kind the write needs, and the ad-hoc space pm gives a role session now takes the session's `spaceMember` record.

## Problem
Only a ticket or a status note written into the wrong kind of space was refused with a code; other wrong-kind writes carried none, and the ad-hoc space pm gives a role session refused the session's `spaceMember` record.

## Use
The codes are `not_a_ticket_space` for a ticket, `not_a_repository_space` for a status note, a decision or a record of the move from v1, and `not_a_coordination_space` for a goal or a request. A write into a space whose kind the store cannot read is refused with `space_kind_unknown`, whatever it writes. The ad-hoc space pm gives a role session now takes the session's `spaceMember` record besides copies of requests.
