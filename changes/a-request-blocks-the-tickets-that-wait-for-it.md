---
type: added
---
[en]
A ticket linked to a request addressed to another repository is now blocked, with the flag `waits_for_request`, until that request is `done`. A ticket that serves its request is never blocked by it. A reader that does not hold the request reads its status from a copy of it in an ad-hoc space, and with neither sees the ticket blocked.
[de]
Ein Ticket, das mit einer Anfrage an ein anderes Repository verknüpft ist, ist jetzt blockiert, mit dem Flag `waits_for_request`, bis diese Anfrage `done` ist. Ein Ticket, das seine Anfrage bedient, wird von ihr nie blockiert. Wer die Anfrage nicht hält, liest ihren Status aus einer Kopie in einem Ad-hoc-Space und sieht das Ticket ohne beides blockiert.
