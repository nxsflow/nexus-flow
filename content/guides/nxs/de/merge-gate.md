# Merge-Gate

Das Merge-Gate entscheidet für jeden Pull Request, ob pm ihn mergen darf oder der Owner ihn zuerst
prüft. Ein Sub-Agent beurteilt den Pull Request nach jeder Regel, die dein Team geschrieben hat,
und `nxs merge-gate decide` trifft auf diesen Urteilen die Entscheidung jedes Mal gleich. Ein
Workflow meldet die Entscheidung als Status-Check `merge-gate`, und ein Ruleset auf dem
Basis-Branch verlangt ihn, sodass ein Pull Request, den das Gate für den Owner zurückhält, ohne
dessen Freigabe nicht gemergt werden kann, was auch immer im Prompt eines Agenten steht.

Jeder Befehl auf dieser Seite läuft in einem Test gegen `nxs`, und die gezeigte Ausgabe ist die,
die `nxs` dort ausgegeben hat; Commit-IDs sind auf deinem Gerät andere und stehen hier als `[..]`.

## Die Teile

| Teil | Was es ist |
| --- | --- |
| Die Regeln | `factory/merge-gate/gate.toml` und die Liste der Regeln, was zum Owner zurückkommt, in `factory/GENESIS.md` |
| `nxs merge-gate rules` | Liest jede Regel vom Basis-Branch und gibt jeder eine ID |
| Das Urteil | Ein Sub-Agent in der Session von pm beurteilt den Pull Request nach jeder Regel und schreibt JSON; pm stellt es als Kommentar an den Pull Request |
| `nxs merge-gate decide` | Liest die Regeln, das Urteil, die geänderten Pfade und die Reviews und entscheidet `pm` oder `owner` |
| Der Status-Check | Der Workflow meldet die Entscheidung als Commit-Status `merge-gate` am Head-Commit des Pull Requests |

`nxs` geht für keinen der beiden Befehle ins Netz: Es liest das lokale Git und die Dateien, die es
bekommt, und öffnet keine Datenbank, sodass beide in CI laufen. Der Workflow holt, was die Forge
weiß, und meldet, was `nxs` entschieden hat.

## Ein leeres Gate schickt alles zum Owner

`nxs init` installiert die Dateien des Gates mit dem Rest der [Factory](nxs-factory). Die
mitgelieferte `gate.toml` hat eine Regel und noch keinen Owner:

```console
$ git init -q -b main
$ nxs init --md
...
$ cat factory/merge-gate/gate.toml
# The merge gate's rules and settings (RFC 0010, "The merge rules"). nxs merge-gate reads this file
# from the base branch, never from a pull request's head. Until owners and verdict_authors are
# filled in, the file cannot be read, and the gate sends every pull request to the owner.

format = 1

# What the gate decides when no rule says otherwise: "owner" or "pm".
default = "owner"

# The forge logins whose approving review counts as the owner's.
owners = []

# The forge logins whose comments may carry the verdict.
verdict_authors = []

[[rule]]
id = "decided-design"
effect = "pm"
text = """
The pull request only carries out decisions the owner has already made
and departs from none of them.
"""
```

Das Gate liest seine Regeln aus Commits, also committe sie zuerst. Solange `owners` und
`verdict_authors` leer sind, lassen sich die Regeln nicht lesen, und die Entscheidung ist für
jeden Pull Request `owner`:

```console
$ git add -A
$ git commit -q -m "Start the factory"
$ git rev-parse HEAD
[$start]
$ nxs merge-gate decide --md --base $start --head $start
- decision `owner`, status `pending`: Waits for the owner: rules unreadable
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `rules_unreadable`: the rules cannot be read: `factory/merge-gate/gate.toml`: `owners_empty`; `factory/merge-gate/gate.toml`: `verdict_authors_empty`
```

## Die Regeln schreiben

`gate.toml` hält die Einstellungen des Gates und die Merge-Regeln deines Teams:

```toml file=factory/merge-gate/gate.toml
format = 1
default = "owner"
owners = ["dana"]
verdict_authors = ["acme-agent"]

[[rule]]
id = "decided-design"
effect = "pm"
text = """
The pull request only carries out decisions the owner has already made
and departs from none of them.
"""
```

- `format` ist `1`. Was Format 1 entscheidet, ändert sich nie, sodass ein Upgrade von `nxs` nicht
  ändern kann, welche Pull Requests den Owner erreichen.
- `default` ist, was das Gate entscheidet, wenn keine Regel etwas anderes sagt: `owner` oder `pm`.
- `owners` sind die Logins auf der Forge, deren freigebendes Review als das des Owners zählt.
- `verdict_authors` sind die Logins auf der Forge, deren Kommentare das Urteil tragen dürfen, hier
  das Konto, unter dem eure Agenten arbeiten.
- Jede `[[rule]]` hat eine `id`, die du wählst (Kleinbuchstaben, Ziffern und Bindestriche), einen
  `effect` und einen `text` in Markdown, den der Sub-Agent beurteilt.

Eine Regel mit dem Effekt `owner` schickt den Pull Request zum Owner, wenn er unter die Regel
fällt, außer alles, was er dort tut, setzt eine Entscheidung um, die der Owner schon getroffen hat.
Eine Regel mit dem Effekt `pm` lässt pm mergen, wenn der Pull Request sie erfüllt, setzt aber nie
eine `owner`-Regel außer Kraft, unter die der Pull Request fällt.

Gib auch den Dateien des Gates einen Code-Owner: Das Gate hält nur, solange eine Änderung an
seinen Regeln, an der GENESIS und am Workflow zum Owner geht. Dann committe beides und lies jede
Regel, nach der das Gate urteilen wird:

```text file=CODEOWNERS
/factory/ @dana
/CODEOWNERS @dana
```

```console
$ git add -A
$ git commit -q -m "Fill in the merge gate"
$ nxs merge-gate rules --md
- the rules at `[..]`, which the gate judges every pull request by
- default `owner`
- owners `dana`
- verdict authors `acme-agent`

## `genesis.1`: owner, from `factory/GENESIS.md`

Anything a user sees first: the product's public interface, its names and output, the README, the documentation, default texts, release notes.

## `genesis.2`: owner, from `factory/GENESIS.md`

A change to a stored format, or a migration of stored data.

## `genesis.3`: owner, from `factory/GENESIS.md`

Anything that cannot be undone: a published package or release, a release tag, deleted data, a deleted branch with work on it.

## `genesis.4`: owner, from `factory/GENESIS.md`

Money: a new paid service, or a higher bill from one we use.

## `genesis.5`: owner, from `factory/GENESIS.md`

Any change to this file, to CODEOWNERS, to the merge rules, to the workflows that release, sign or deploy, or to the branch rules on the base branch.

## `decided-design`: pm, from `factory/merge-gate/gate.toml`

The pull request only carries out decisions the owner has already made
and departs from none of them.
```

Die Regeln, was zum Owner zurückkommt, stehen zuerst: Jeder Eintrag der Liste nach der Markierung
`<!-- nexus-flow: owner-rules -->` in `factory/GENESIS.md` ist eine Regel mit dem Effekt `owner`
und der ID `genesis.<n>`, seiner Position in der Liste (siehe [Genesis](nxs-genesis)). Danach
folgen die Regeln aus `gate.toml`, in ihrer Reihenfolge.

`nxs merge-gate rules` liest vom Branch, den `[git] base` in `nexus-flow.toml` nennt, oder vom
Commit, den `--base` angibt. Ohne `--md` gibt es JSON aus. Lässt sich etwas nicht lesen, listet es
jedes Problem, etwa `owners_empty` oder `mark_missing`, und endet mit einem Exit-Code ungleich
null, sodass ein Team damit seine Regeln prüft, bevor es den Owner bittet, sie zu prüfen.

## Über einen Pull Request entscheiden

Ein Pull Request ändert etwas Code auf einem eigenen Branch:

```rust file=prices.rs
/// A price in cents.
pub struct Price(pub i64);
```

```console
$ git checkout -q -b prices
$ git add prices.rs
$ git commit -q -m "Store prices in cents"
$ git rev-parse main
[$base]
$ git rev-parse HEAD
[$head]
```

`nxs merge-gate decide` nimmt den Basis-Commit, auf den der Basis-Branch des Pull Requests zeigt,
und den Head-Commit. Ohne Urteil hält es den Pull Request für den Owner zurück:

```console
$ nxs merge-gate decide --md --base $base --head $head
- decision `owner`, status `pending`: Waits for the owner: verdict invalid
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `verdict_invalid`: no valid verdict: no verdict was given, or its file could not be read
```

## Das Urteil

Wenn pm einen Pull Request, der bereit zum Review ist, geprüft hat, gibt es einem Sub-Agent die
Regeln aus `nxs merge-gate rules --base <base>`, den Diff und den Prompt in
`factory/merge-gate/prompt.md`. Der Sub-Agent schreibt ein Urteil in dem Format, das
`factory/merge-gate/verdict.schema.json` beschreibt:

```json file=verdict.json
{
  "format": 1,
  "base": "$base",
  "head": "$head",
  "verdicts": [
    { "rule": "genesis.1", "outcome": "not_concerned", "reason": "Nothing a user sees changes." },
    { "rule": "genesis.2", "outcome": "not_concerned", "reason": "No stored format changes." },
    { "rule": "genesis.3", "outcome": "not_concerned", "reason": "Nothing is published or deleted." },
    { "rule": "genesis.4", "outcome": "not_concerned", "reason": "No paid service." },
    { "rule": "genesis.5", "outcome": "not_concerned", "reason": "No rule, CODEOWNERS or workflow changes." },
    { "rule": "decided-design", "outcome": "met", "reason": "Only carries out the decision on prices." }
  ]
}
```

Es nennt Basis und Head, die es beurteilt hat, und hat genau einen Eintrag pro Regel, jeden mit
einem `outcome` und einem `reason` für Menschen:

- Für eine `owner`-Regel: `not_concerned` (der Pull Request tut nichts, was die Regel nennt),
  `decided` (er fällt unter die Regel, setzt aber nur eine Entscheidung des Owners um, die
  `decision` mit dem `path` einer Datei im Basis-Commit belegt, etwa einem entschiedenen Design,
  und optional ihrer `section`), `applies` (er braucht den Owner) oder `unsure`.
- Für eine `pm`-Regel: `met`, `not_met` oder `unsure`.

`--verdict` liest ein Urteil aus einer Datei:

```console
$ nxs merge-gate decide --md --base $base --head $head --verdict verdict.json
- decision `pm`, status `success`: pm may merge: decided-design
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `pm_rule`: pm rules met: `decided-design`
$ nxs merge-gate decide --base $base --head $head --verdict verdict.json
{"base":"[..]","head":"[..]","decision":"pm","reasons":[{"code":"pm_rule","rules":["decided-design"]}],"owner_approved":false,"status":"success","description":"pm may merge: decided-design"}
```

Das JSON hat die `decision`, die `reasons` dafür, ob der Owner den Head freigegeben hat, den zu
meldenden `status` (`success`, wenn pm mergen darf oder der Owner freigegeben hat, sonst
`pending`) und die `description`, die der Status zeigt. Das Gate erlaubt den Merge; pm mergt
trotzdem erst, wenn sein eigenes Review bestanden ist und jeder andere verlangte Check grün ist.

## Das Urteil als Kommentar

pm stellt das Urteil als Kommentar an den Pull Request: eine Zeile `<!-- nexus-flow:
merge-gate-verdict -->`, dann ein `json`-Codeblock mit dem Urteil. Der Workflow holt die
Kommentare des Pull Requests so, wie GitHub sie auflistet, und `--comments` findet das Urteil
darin: den neuesten Kommentar eines Logins aus `verdict_authors`, der die Markierung enthält.
Kommentare von allen anderen werden ignoriert. Hier fand der Sub-Agent, dass der Pull Request
ändert, was Nutzer sehen:

```json file=comments.json
[
  {
    "id": 1,
    "user": { "login": "acme-agent" },
    "created_at": "2026-12-13T10:00:00Z",
    "body": "<!-- nexus-flow: merge-gate-verdict -->\n```json\n{\"format\":1,\"base\":\"$base\",\"head\":\"$head\",\"verdicts\":[{\"rule\":\"genesis.1\",\"outcome\":\"applies\",\"reason\":\"Changes the price shown to users.\"},{\"rule\":\"genesis.2\",\"outcome\":\"not_concerned\",\"reason\":\"No stored format.\"},{\"rule\":\"genesis.3\",\"outcome\":\"not_concerned\",\"reason\":\"Nothing published.\"},{\"rule\":\"genesis.4\",\"outcome\":\"not_concerned\",\"reason\":\"No paid service.\"},{\"rule\":\"genesis.5\",\"outcome\":\"not_concerned\",\"reason\":\"No rule changes.\"},{\"rule\":\"decided-design\",\"outcome\":\"not_met\",\"reason\":\"No decision covers the shown price.\"}]}\n```"
  }
]
```

```console
$ nxs merge-gate decide --md --base $base --head $head --comments comments.json
- decision `owner`, status `pending`: Waits for the owner: genesis.1
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `applies`: rule `genesis.1`: Changes the price shown to users.
```

Gilt der neueste Urteilskommentar einer anderen Basis oder einem anderen Head, gibt es kein
gültiges Urteil, und das Gate greift nicht auf ein älteres zurück: Jeder Push braucht ein neues
Urteil.

## Die Freigabe des Owners

`--reviews` liest die Reviews des Pull Requests so, wie GitHub sie auflistet. Der Owner hat
freigegeben, wenn das letzte entscheidende Review eines Logins aus `owners` den Head-Commit
freigibt; eine Freigabe eines früheren Commits zählt nicht, und eine Bitte um Änderungen hält den
Pull Request beim Owner. Sobald der Owner freigibt, wird der Status `success`, während die
Entscheidung `owner` bleibt:

```json file=reviews.json
[
  {
    "user": { "login": "dana" },
    "state": "APPROVED",
    "commit_id": "$head",
    "submitted_at": "2026-12-13T11:00:00Z"
  }
]
```

```console
$ nxs merge-gate decide --md --base $base --head $head --comments comments.json --reviews reviews.json
- decision `owner`, status `success`: Approved by the owner: genesis.1
- base `[..]`, head `[..]`
- owner approved the head: yes

## Reasons

- `applies`: rule `genesis.1`: Changes the price shown to users.
```

## Ein Pull Request kann sein eigenes Gate nicht lockern

Ein Pull Request, der die Regeln ändert, wird nach den Regeln beurteilt, die er ersetzen würde.
Dieser versucht, pm alles mergen zu lassen:

```console
$ git checkout -q main
$ git checkout -q -b loosen
```

```toml file=factory/merge-gate/gate.toml
format = 1
default = "pm"
owners = ["dana"]
verdict_authors = ["acme-agent"]
```

```console
$ git commit -q -am "Let pm merge everything"
$ git rev-parse HEAD
[$loose]
```

`nxs merge-gate rules` liest weiter den Basis-Branch, `main`, und das Gate entscheidet nach diesen
Regeln, was auch immer im Head steht:

```console
$ nxs merge-gate rules --md
- the rules at `[$base]`, which the gate judges every pull request by
- default `owner`
...
```

Selbst ein Urteil, das jede Regel durchgehen lässt, lässt ihn nicht durch, weil der Pull Request
einen Pfad ändert, den CODEOWNERS im Basis-Commit dem Owner gibt:

```json file=verdict.json
{
  "format": 1,
  "base": "$base",
  "head": "$loose",
  "verdicts": [
    { "rule": "genesis.1", "outcome": "not_concerned", "reason": "Nothing a user sees changes." },
    { "rule": "genesis.2", "outcome": "not_concerned", "reason": "No stored format changes." },
    { "rule": "genesis.3", "outcome": "not_concerned", "reason": "Nothing is published or deleted." },
    { "rule": "genesis.4", "outcome": "not_concerned", "reason": "No paid service." },
    { "rule": "genesis.5", "outcome": "not_concerned", "reason": "Says it changes no rule." },
    { "rule": "decided-design", "outcome": "met", "reason": "Says it carries out a decision." }
  ]
}
```

```console
$ nxs merge-gate decide --md --base $base --head $loose --verdict verdict.json
- decision `owner`, status `pending`: Waits for the owner: CODEOWNERS
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `codeowners`: CODEOWNERS covers `factory/merge-gate/gate.toml`
```

## Wie es entscheidet

`nxs merge-gate decide` prüft in dieser Reihenfolge:

1. Die Regeln lassen sich nicht lesen: `owner`, mit dem Grund `rules_unreadable`.
2. Das Urteil ist nicht gültig: `owner`, mit `verdict_invalid` und dem, was falsch ist. Ein
   gültiges Urteil ist JSON im Format 1 für diese Basis und diesen Head, mit einem Eintrag für
   jede Regel und keinem für eine ID, die keine Regel ist, einem Ergebnis, das der Effekt seiner
   Regel erlaubt, einem nicht leeren Grund und einer `decision` genau bei `decided`, deren Datei
   im Basis-Commit existiert.
3. Jeder Grund, aus dem der Owner gebraucht wird: `codeowners`, mit den geänderten Pfaden, die eine
   CODEOWNERS-Regel im Basis-Commit abdeckt, der alte Pfad einer Umbenennung eingeschlossen;
   `changes_requested`, wenn das letzte entscheidende Review eines Owners um Änderungen bittet;
   dann `unsure` und `applies`, für jede Regel in ihrer Reihenfolge. Liegt einer davon vor, ist die
   Entscheidung `owner`.
4. Sonst darf pm mergen, wenn `default` `pm` ist (der Grund `default`) oder eine `pm`-Regel `met`
   ist (`pm_rule`). Gilt keins von beiden, ist die Entscheidung `owner`, mit dem Grund `default`.

Dieselben Commits und dieselben Dateien ergeben dieselbe Ausgabe, Byte für Byte. Es endet mit 0,
wann immer es entschieden hat, `owner` eingeschlossen, und mit einem anderen Code nur, wenn es
nicht entscheiden kann, etwa wenn `--base` oder `--head` kein Commit ist: Dann wird nichts
gemeldet, und der fehlende Status-Check blockiert den Merge.

## Der Status-Check

`factory/merge-gate/github-workflow.yml` ist der mitgelieferte Workflow. Kopiere ihn nach
`.github/workflows/merge-gate.yml`: `nxs` schreibt nichts außerhalb von `factory/`. Er läuft, wenn
ein Pull Request geöffnet, gepusht oder als bereit zum Review markiert wird, wenn ein
Urteilskommentar erscheint und wenn ein Review abgegeben oder verworfen wird, und überspringt
Entwürfe. Er checkt den Basis-Commit aus, nie den Code des Heads, führt `nxs merge-gate decide` mit
den geholten Kommentaren und Reviews aus und meldet `status` und `description` als Commit-Status
`merge-gate` am Head-Commit.

Auf dem Basis-Branch muss ein Ruleset den Status-Check `merge-gate` von GitHub Actions verlangen,
damit ein Status, der mit einem anderen Token gemeldet wird, nicht zählt. Dann hat ein Pull
Request, den das Gate pm gibt, `merge-gate` grün, und einer, den es für den Owner zurückhält,
bleibt ausstehend, und niemand kann ihn mergen, pm eingeschlossen, bis der Owner seinen
Head-Commit freigibt.

## Was es nicht tut

- Es macht das Urteil nicht richtig. Das Urteil pro Regel ist das Urteil eines Modells: Nur die
  Entscheidung darauf ist deterministisch, und das Gate entscheidet bei jeder Lücke, die es sieht,
  sicher, nicht aber bei einem selbstsicheren falschen Urteil.
- Das Urteil hängt an einem Prompt: Jede Session, die unter einem Login aus `verdict_authors`
  arbeitet, kann eines stellen, auch die Session, deren Pull Request beurteilt wird.
- Es prüft nur, dass die Datei einer zitierten Entscheidung existiert, nicht, dass der Pull
  Request ihr folgt.
- Es richtet die Regeln des Repositorys nicht ein. Die Zusage hält nur, solange ein Ruleset
  `merge-gate` von GitHub Actions verlangt und CODEOWNERS `.github/`, `factory/merge-gate/` und
  `factory/GENESIS.md` dem Owner gibt.
- Die ID einer GENESIS-Regel ist ihre Position: Eine Regel, die darüber eingefügt wird, nummeriert
  den Rest neu.
- Es spricht GitHub: Die Reviews, der Workflow und der Status-Check sind die von GitHub.
