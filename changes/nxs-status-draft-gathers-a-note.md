---
type: added
---
[en]
`nxs status draft` gathers the facts of the repository's status note from the local copy: the period (from `--since`, else the end of the newest note no note corrects, else 24 hours), the day in the time zone, the tickets closed and changed in the period, the decisions dated in it, the owner's queue, the flagged tickets, the computed health with the goals it went by, and where the note template is. The same copy, period and options print the same bytes. For now the day is counted in UTC only (`UTC` or `Etc/UTC`); other zones are refused.
[de]
`nxs status draft` sammelt die Fakten für die Statusnotiz des Repositorys aus der lokalen Kopie: den Zeitraum (aus `--since`, sonst das Ende der neuesten Notiz, die keine Notiz korrigiert, sonst 24 Stunden), den Tag in der Zeitzone, die im Zeitraum geschlossenen und geänderten Tickets, die darin datierten Entscheidungen, die Warteschlange des Owners, die markierten Tickets, die berechnete Gesundheit mit den Zielen, nach denen sie berechnet wurde, und wo die Vorlage der Notiz liegt. Dieselbe Kopie, derselbe Zeitraum und dieselben Optionen geben dieselben Bytes aus. Vorerst wird der Tag nur in UTC gezählt (`UTC` oder `Etc/UTC`); andere Zonen werden abgelehnt.
