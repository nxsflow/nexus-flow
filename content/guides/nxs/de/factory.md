# Factory

Die Factory ist die Arbeitsweise deines Teams, aufgeschrieben dort, wo jeder Agent sie liest und
der Owner sie prüft: wie Arbeit von einem Ticket bis zum Merge läuft, welche Rollen es gibt und
nach welchen Regeln das Merge-Gate einen Pull Request beurteilt. Sie liegt in Dateien im
Repository, in `factory/`, und die Dateien sind die Wahrheit: nexus-flow hält nirgends sonst eine
Kopie davon. `nxs` installiert ein minimales Set, das vom ersten Tag an läuft, und von da an
gehören die Dateien deinem Team.

Jeder Befehl auf dieser Seite läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die,
die `nxs` dort ausgegeben hat.

## Die Dateien

`nxs init` installiert die Factory mit dem Rest der Einrichtung des Repositorys: Es führt `nxs
factory install` aus, dessen Bericht die Zeile vor der Genesis-Zeile ist.

```console
$ git init -q -b main
$ nxs init --md
...
- `nxs factory install` wrote `factory/CONFIG.md`, `factory/FACTORY.md`, `factory/merge-gate/gate.toml`, `factory/merge-gate/github-workflow.yml`, `factory/merge-gate/prompt.md`, `factory/merge-gate/verdict.schema.json`, `factory/roles/coder.md`, `factory/roles/pm.md`, `factory/status-note.md`; commit them; there is no CODEOWNERS file, so no code owner reviews a change to the factory's files
...
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
$ ls factory/roles factory/merge-gate
factory/merge-gate:
gate.toml
github-workflow.yml
prompt.md
verdict.schema.json

factory/roles:
coder.md
pm.md
```

- `FACTORY.md` sagt, wie Arbeit läuft: den Weg eines Tickets, was pm tut und nie tut, und die
  Regeln für jeden Coding-Agent.
- `CONFIG.md` hält die Werte, die dein Team einträgt: den Owner, den Tracker, wie viele Lanes
  nebeneinander laufen, den Basis-Branch, den Gate-Befehl und die Merge-Regel. Sie ist Markdown
  für Agenten und Menschen; ein Wert, den ein Befehl jedes Mal gleich lesen muss, gehört
  stattdessen in `nexus-flow.toml`, wie der Basis-Branch.
- `roles/` hält eine Datei pro Rolle. `pm.md` und `coder.md` werden mitgeliefert; eigene fügst du
  hinzu, etwa eine Rolle für Recht oder Marketing.
- `merge-gate/` hält die Regeln und Einstellungen des Merge-Gates, das Format seines Urteils, den
  Prompt für den Sub-Agent, der einen Pull Request beurteilt, und den Workflow, der seine
  Entscheidung meldet. Die Seite [Merge-Gate](nxs-merge-gate) erklärt sie.
- `status-note.md` ist die Vorlage der Tagesnotiz (siehe [Statusnotizen](nxs-status)).

`GENESIS.md` und `genesis-guide.md` liegen daneben, gehören aber zur [Genesis](nxs-genesis), die
`nxs genesis create` schreibt.

nexus-flow liest in diesen Dateien nichts außer einem Block: dem Schlüssel `prime` im Front Matter
einer Rollendatei, der wählt, was `nxs prime` einer Session dieser Rolle ausgibt. Alles andere ist
ein Prompt für Agenten und Text für Menschen, und seine Form ist eure.

## Eine Rolle ist eine Datei

Eine Rolle gibt es, wenn ihre Datei existiert, und ihr Name ist der Dateiname ohne `.md`:
Kleinbuchstaben, Ziffern und Bindestriche, beginnend mit einem Buchstaben. Eine Session, die dem
Space für eine Rolle beitritt (`nxs member add <invitation> --role <role>`), wird abgewiesen, wenn
`factory/roles/<role>.md` nicht im Arbeitsverzeichnis liegt, sodass keine Session eine Rolle hat,
die niemand aufgeschrieben hat. `owner`, `developer`, `app` und `migration` sind die Rollen des
Spaces selbst und können keine Rollendateien sein.

Eine Rolle fügst du hinzu, indem du ihre Datei schreibst:

```markdown file=factory/roles/legal.md
# Role: legal

You review the contracts and the legal texts on your ticket, and nothing else.
```

## Die Vorgaben erneut installieren

`nxs factory install` vergleicht jede mitgelieferte Datei mit der Datei am selben Pfad und meldet
ihren Zustand. Es öffnet keine Datenbank und läuft deshalb auch in einer Cloud-Session oder in CI
ohne Schlüsselspeicher:

```console
$ nxs factory install --md
- `factory/CONFIG.md`: current
- `factory/FACTORY.md`: current
- `factory/merge-gate/gate.toml`: current
- `factory/merge-gate/github-workflow.yml`: current
- `factory/merge-gate/prompt.md`: current
- `factory/merge-gate/verdict.schema.json`: current
- `factory/roles/coder.md`: current
- `factory/roles/pm.md`: current
- `factory/status-note.md`: current

No CODEOWNERS file: no code owner reviews a change to the factory's files.
```

Es listet nur die Dateien, die nexus-flow mitliefert: Die Rolle `legal`, die du hinzugefügt hast,
steht nicht darin, und nichts schreibt sie je. Sobald du eine mitgelieferte Datei änderst, gehört
sie deinem Team, und keine Installation und kein Update rührt sie wieder an:

```markdown file=factory/roles/coder.md
# Role: coding agent

You work on exactly one ticket, test first, and open a draft pull request for it.
```

```console
$ nxs factory install --md
- `factory/CONFIG.md`: current
- `factory/FACTORY.md`: current
- `factory/merge-gate/gate.toml`: current
- `factory/merge-gate/github-workflow.yml`: current
- `factory/merge-gate/prompt.md`: current
- `factory/merge-gate/verdict.schema.json`: current
- `factory/roles/coder.md`: team
- `factory/roles/pm.md`: current
- `factory/status-note.md`: current

No CODEOWNERS file: no code owner reviews a change to the factory's files.
```

Jede Datei hat einen dieser Zustände:

- `written`: Sie fehlte, also wurde die aktuelle Vorgabe geschrieben.
- `current`: Sie ist die aktuelle Vorgabe, also wurde nichts getan.
- `older_default`: Sie ist eine Vorgabe, die ein früheres Release mitgeliefert hat, also wurde
  nichts getan. `nxs factory install --update` ersetzt sie durch die aktuelle Vorgabe und meldet
  `updated`.
- `team`: Sie ist etwas anderes, also wird nichts getan, mit `--update` oder ohne. Eine neuere
  Vorgabe erreicht nie eine Datei, die du geändert hast: Lies die Release Notes und ändere sie
  selbst.
- `retired`: nexus-flow liefert sie nicht mehr mit, und sie liegt noch da, damit du sie behältst
  oder löschst.

`nxs` erkennt jede Version, die es je mitgeliefert hat, nachdem es CRLF-Zeilenenden in LF
umgewandelt hat, sodass eine unter Windows ausgecheckte Vorgabe weiter als unverändert gilt. Es
löscht nie eine Datei, schreibt nie einen Pfad, den es nicht mitliefert, und committet nie: Was es
schreibt, landet in deinem Arbeitsverzeichnis und erreicht den Basis-Branch über einen Pull
Request. Ein Upgrade von `nxs` installiert nichts, bis jemand `nxs factory install` ausführt.

## Der Factory einen Code-Owner geben

Die Rollen und die Regeln des Merge-Gates entscheiden, was Agenten dürfen und wann der Owner
gefragt wird, also muss eine Änderung daran durch die Prüfung des Owners. Auf GitHub sorgt
CODEOWNERS dafür. `nxs factory install` liest die CODEOWNERS-Datei dort, wo GitHub sie sucht
(`.github/CODEOWNERS`, `CODEOWNERS`, dann `docs/CODEOWNERS`), und nennt jede Datei der Factory,
die keine Regel darin abdeckt:

```text file=CODEOWNERS
/factory/roles/ @dana
```

```console
$ nxs factory install --md
- `factory/CONFIG.md`: current
- `factory/FACTORY.md`: current
- `factory/merge-gate/gate.toml`: current
- `factory/merge-gate/github-workflow.yml`: current
- `factory/merge-gate/prompt.md`: current
- `factory/merge-gate/verdict.schema.json`: current
- `factory/roles/coder.md`: team
- `factory/roles/pm.md`: current
- `factory/status-note.md`: current

`CODEOWNERS` gives no code owner to:

- `factory/CONFIG.md`
- `factory/FACTORY.md`
- `factory/merge-gate/gate.toml`
- `factory/merge-gate/github-workflow.yml`
- `factory/merge-gate/prompt.md`
- `factory/merge-gate/verdict.schema.json`
- `factory/status-note.md`
```

Es meldet und schreibt CODEOWNERS nie: Die Datei gehört euch, und eine Änderung daran kommt zum
Owner zurück. Eine Regel für den ganzen Ordner deckt jede Datei ab:

```text file=CODEOWNERS
/factory/ @dana
```

```console
$ nxs factory install
{"files":[{"path":"factory/CONFIG.md","state":"current"},{"path":"factory/FACTORY.md","state":"current"},{"path":"factory/merge-gate/gate.toml","state":"current"},{"path":"factory/merge-gate/github-workflow.yml","state":"current"},{"path":"factory/merge-gate/prompt.md","state":"current"},{"path":"factory/merge-gate/verdict.schema.json","state":"current"},{"path":"factory/roles/coder.md","state":"team"},{"path":"factory/roles/pm.md","state":"current"},{"path":"factory/status-note.md","state":"current"}],"codeowners":{"file":"CODEOWNERS","uncovered":[]}}
```

Ohne `--md` ist der Bericht JSON: `files`, jede mit ihrem `path` und `state`, nach Pfad sortiert,
und `codeowners`, mit der gelesenen `file` und den Pfaden, die sie `uncovered` lässt, oder `null`,
wenn das Repository keine CODEOWNERS-Datei hat.

## Welche Kopie gilt

Zwei Leser nutzen zwei Kopien der Factory, und jede Kopie steht fest:

- **Eine Session liest ihr Arbeitsverzeichnis.** Jeder Agent und `nxs` lesen die Dateien so, wie
  sie dort ausgecheckt sind, wo die Session läuft, lokale Änderungen eingeschlossen. Ein Branch
  kann eine geänderte Rolle ausprobieren, bevor er gemergt wird.
- **Was einen Pull Request beurteilt, liest den Basis-Branch.** Das [Merge-Gate](nxs-merge-gate)
  liest die Regeln aus dem Commit, auf den der Basis-Branch zeigt, nie aus dem Head des Pull
  Requests, sodass ein Pull Request, der eine Regel lockert, nach der Regel beurteilt wird, die er
  ersetzen würde.

## Lanes und Sessions

Eine Lane ist eine Session, die für eine Rolle an einem Ticket arbeitet. nexus-flow speichert keine
Lanes: Welche Session welche Rolle an welchem Ticket hat, steht in ihrem Mitgliedseintrag (`nxs
member list`), und ob ihre Lane noch belegt ist, folgt aus dem Zustand ihres Tickets und der Regel
in eurer CONFIG.md. pm wendet diese Regel und die Grenze der Lanes selbst an. Wenn pm eine Session
startet, schreibt es das Handle des Agent-Frameworks darauf, etwa eine Session-ID, als Kommentar an
das Ticket der Session, damit es und ein späterer pm diese Session anschreiben oder beenden können.

## Was es nicht tut

- Es hindert eine Session nicht daran, ihre eigenen Regeln in ihrem Arbeitsverzeichnis zu ändern.
  Der Schutz liegt beim Merge: Das Merge-Gate liest den Basis-Branch, und CODEOWNERS schickt die
  Änderung zum Owner. Ein Repository ohne CODEOWNERS hat diesen Schutz nicht; `nxs factory
  install` sagt es, kann ihn aber nicht schaffen.
- Es liest nicht, was in einer Rolle steht. Eine leere oder falsche Rollendatei muss das Team
  selbst finden; `nxs prime` meldet nur einen `prime`-Block, den es nicht lesen kann.
- Es zählt keine Lanes, sodass ein pm, der sich verzählt, eine Lane zu viel öffnen kann.
- Es bringt keine neuere Vorgabe in eine Datei, die du geändert hast, und erkennt nur die Vorgaben,
  die nexus-flow mitgeliefert hat: Eine Datei, die sich um ein Zeichen unterscheidet, gehört dir.
