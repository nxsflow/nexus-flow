---
type: added
---
[en]
`nxs factory install` also installs the merge gate's defaults under `factory/merge-gate/`: `gate.toml` (`default = "owner"`, the `owners` and `verdict_authors` lists to fill in, and one `pm` rule for a pull request that only carries out the owner's decisions), `verdict.schema.json` (the verdict's format 1), `prompt.md` (the instructions for the sub-agent that writes the verdict) and `github-workflow.yml` (the workflow to copy into `.github/workflows/merge-gate.yml`). Until `owners` and `verdict_authors` are filled in, the gate sends every pull request to the owner.
[de]
`nxs factory install` installiert auch die Vorgaben des Merge-Gates unter `factory/merge-gate/`: `gate.toml` (`default = "owner"`, die auszufüllenden Listen `owners` und `verdict_authors` und eine `pm`-Regel für einen Pull Request, der nur Entscheidungen des Owners umsetzt), `verdict.schema.json` (das Format 1 des Verdikts), `prompt.md` (die Anweisungen für den Sub-Agenten, der das Verdikt schreibt) und `github-workflow.yml` (den Workflow zum Kopieren nach `.github/workflows/merge-gate.yml`). Solange `owners` und `verdict_authors` leer sind, schickt das Gate jeden Pull Request zum Owner.
