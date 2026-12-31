# Factory

Die Factory ist die Arbeitsweise deines Teams, aufgeschrieben dort, wo jeder Agent sie liest und
der Owner sie prüft: wie Arbeit von einem Ticket bis zum Merge läuft, welche Rollen es gibt und
nach welchen Regeln das Merge-Gate einen Pull Request beurteilt. Sie liegt im Factory-Space des
Repositorys, einem Space neben dem des Repositorys selbst, als ein Text pro Teil, und jede Änderung
an einem Text wird dort mit ihrem Grund festgehalten. `nxs` installiert ein minimales Set, das vom
ersten Tag an läuft, und von da an gehören die Texte deinem Team.

Jeder Befehl auf dieser Seite läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die,
die `nxs` dort ausgegeben hat.

## Die Teile

`nxs init` installiert die Factory mit dem Rest der Einrichtung des Repositorys: Es führt `nxs
factory install` aus, dessen Bericht die Zeile ist, die den Factory-Space nennt.

```console
$ git init -q -b main
$ nxs init --md
...
- `nxs factory install` wrote `config`, `factory`, `merge-gate-prompt`, `merge-gate-rules`, `merge-gate-schema`, `role:coder`, `role:pm`, `status-note` into the factory space, and `.github/workflows/merge-gate.yml`; commit it
...
$ nxs factory list --md
| Part | Version | Changed | By | Open proposal |
| --- | --- | --- | --- | --- |
| factory | [..] | [..] | [..] | – |
| config | [..] | [..] | [..] | – |
| status-note | [..] | [..] | [..] | – |
| merge-gate-rules | [..] | [..] | [..] | – |
| merge-gate-prompt | [..] | [..] | [..] | – |
| merge-gate-schema | [..] | [..] | [..] | – |
| role:coder | [..] | [..] | [..] | – |
| role:pm | [..] | [..] | [..] | – |
```

- `factory` sagt, wie Arbeit läuft: den Weg eines Tickets, was pm tut und nie tut, und die Regeln
  für jeden Coding-Agent.
- `config` hält die Werte, die dein Team einträgt: den Owner, den Tracker, wie viele Lanes
  nebeneinander laufen, den Basis-Branch, den Gate-Befehl und die Merge-Regel. Er ist Markdown für
  Agenten und Menschen; ein Wert, den ein Befehl jedes Mal gleich lesen muss, gehört stattdessen in
  `nexus-flow.toml`, wie der Basis-Branch.
- `role:<name>` ist ein Teil pro Rolle. `role:pm` und `role:coder` werden mitgeliefert; eigene
  fügst du hinzu, etwa eine Rolle für Recht oder Marketing.
- `merge-gate-rules`, `merge-gate-schema` und `merge-gate-prompt` sind die Regeln und
  Einstellungen des Merge-Gates, das Format seines Urteils und der Prompt für den Sub-Agent, der
  einen Pull Request beurteilt. Die Seite [Merge-Gate](nxs-merge-gate) erklärt sie.
- `status-note` ist die Vorlage der Tagesnotiz (siehe [Statusnotizen](nxs-status)).

Die Genesis ist ebenfalls ein Teil des Factory-Spaces, aber `nxs genesis create` schreibt sie
(siehe [Genesis](nxs-genesis)). `nxs factory show <part>` gibt einen Text aus, und `nxs factory
history <part>` seine Änderungen, die neueste zuerst.

nexus-flow liest in diesen Texten nichts außer einem Block: dem Schlüssel `prime` im Front Matter
einer Rolle, der wählt, was `nxs prime` einer Session dieser Rolle ausgibt. Alles andere ist ein
Prompt für Agenten und Text für Menschen, und seine Form ist eure. Ein Text enthält kein HTML: Eine
Änderung, die welches enthält, wird mit `factory_text_has_html` und der Zeile abgewiesen, bevor
etwas geschrieben wird.

### Die Dateien daneben

`nxs init` schreibt dieselben Vorgaben außerdem als Dateien nach `factory/`, die `nxs prime` und
das Merge-Gate lesen, bis sie den Space lesen, und den Workflow des Merge-Gates nach
`.github/workflows/`, weil die Forge nur Dateien ausführt:

```console
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
```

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

`nxs factory install` vergleicht jeden mitgelieferten Text mit dem Text desselben Teils im
Factory-Space und meldet seinen Zustand, danach den Zustand des Workflows des Merge-Gates. Es
schreibt in den Factory-Space und läuft deshalb auf dem Gerät eines Menschen; die Session eines
Agenten wird mit `factory_change_needs_a_person` abgewiesen.

```console
$ nxs factory install --md
- `config`: current
- `factory`: current
- `merge-gate-prompt`: current
- `merge-gate-rules`: current
- `merge-gate-schema`: current
- `role:coder`: current
- `role:pm`: current
- `status-note`: current
- `.github/workflows/merge-gate.yml`: current
```

Es führt nur die Teile auf, die nexus-flow mitliefert: Eine Rolle, die du hinzugefügt hast, steht
nicht darin, und nichts schreibt sie je. Sobald du einen mitgelieferten Text änderst, gehört er
deinem Team, und keine Installation und kein Update rührt ihn wieder an:

```markdown file=coder.md
---
prime:
  genesis: pointer
  goals: pointer
  tickets: own
---
# Role: coding agent

You work on exactly one ticket, test first, and open a draft pull request for it.
```

```console
$ nxs factory edit role:coder --file coder.md --why "Our coding agents open draft pull requests." --md
# role:coder · [..]

Changed from version [..].
$ nxs factory install --md
- `config`: current
- `factory`: current
- `merge-gate-prompt`: current
- `merge-gate-rules`: current
- `merge-gate-schema`: current
- `role:coder`: team
- `role:pm`: current
- `status-note`: current
- `.github/workflows/merge-gate.yml`: current
```

Jeder Teil hat einen dieser Zustände:

- `written`: Er hielt keinen Text, also wurde die aktuelle Vorgabe geschrieben.
- `current`: Er ist die aktuelle Vorgabe, also wurde nichts getan.
- `older_default`: Er ist eine Vorgabe, die ein früheres Release mitgeliefert hat, also wurde
  nichts getan. `nxs factory install --update` ersetzt ihn durch die aktuelle Vorgabe und meldet
  `updated`.
- `team`: Er ist etwas anderes, also wird nichts getan, mit `--update` oder ohne. Eine neuere
  Vorgabe erreicht nie einen Text, den du geändert hast: Lies die Release Notes und ändere ihn
  selbst.
- `retired`: Die Rolle wurde im Factory-Space stillgelegt, also wird keine Vorgabe über sie
  geschrieben.

Der Workflow hat dieselben Zustände, außer `retired`. `nxs` erkennt jede Version, die es je
mitgeliefert hat, nachdem es CRLF-Zeilenenden in LF umgewandelt hat. Jede Vorgabe, die es schreibt,
ist eine eigene Änderung in der Geschichte des Teils, mit der Quelle `shipped-default`. Es löscht
nie einen Teil und schreibt nie einen Teil, den es nicht mitliefert. Ein Upgrade von `nxs`
installiert nichts, bis jemand `nxs factory install` ausführt.

```console
$ nxs factory install
{"parts":[{"part":"config","state":"current"},{"part":"factory","state":"current"},{"part":"merge-gate-prompt","state":"current"},{"part":"merge-gate-rules","state":"current"},{"part":"merge-gate-schema","state":"current"},{"part":"role:coder","state":"team"},{"part":"role:pm","state":"current"},{"part":"status-note","state":"current"}],"files":[{"path":".github/workflows/merge-gate.yml","state":"current"}]}
```

Ohne `--md` ist der Bericht JSON: `parts`, jeder mit seinem `part` und `state`, nach Teil
geordnet, und `files`, der Workflow mit seinem `path` und `state`.

Eine Änderung an einem Text, den du vor einer Weile gelesen hast, kann die Version nennen, gegen
die sie geschrieben ist, so wie `nxs factory show` sie ausgibt: `nxs factory edit role:coder --file
coder.md --why "…" --base <version>` schreibt nur, solange der Teil noch auf dieser Version steht,
und schlägt sonst mit `factory_version_moved` fehl, nennt die Version, auf der der Teil steht, und
schreibt nichts. Sie vergleicht mit dem, was dieses Gerät hält: eine Änderung auf einem anderen
Gerät, die noch nicht synchronisiert ist, bleibt unbemerkt.

## Welche Kopie gilt

Zwei Leser nutzen zwei Kopien der Factory, und jede Kopie steht fest:

- **Eine Session liest ihr Arbeitsverzeichnis.** Jeder Agent und `nxs prime` lesen die Dateien so,
  wie sie dort ausgecheckt sind, wo die Session läuft, lokale Änderungen eingeschlossen. Ein Branch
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
  Änderung zum Owner.
- Es liest nicht, was in einer Rolle steht. Eine leere oder falsche Rolle muss das Team selbst
  finden; `nxs prime` meldet nur einen `prime`-Block, den es nicht lesen kann.
- Es zählt keine Lanes, sodass ein pm, der sich verzählt, eine Lane zu viel öffnen kann.
- Es bringt keine neuere Vorgabe in einen Text, den du geändert hast, und erkennt nur die
  Vorgaben, die nexus-flow mitgeliefert hat: Ein Text, der sich um ein Zeichen unterscheidet, gehört
  dir.
