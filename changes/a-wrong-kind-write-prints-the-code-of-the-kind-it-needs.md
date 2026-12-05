---
type: changed
---
[en]
`nxs` now prints the code of the kind of space a write needs when it writes into the wrong kind: `not_a_repository_space` for a decision written into a coordination space, `not_a_coordination_space` for a repository space joined as the coordination space, and `space_kind_unknown` for a space whose kind cannot be read. These refusals printed `validation` before.
[de]
`nxs` gibt jetzt den Code der Art von Space aus, die ein Schreibvorgang braucht, wenn er in die falsche Art schreibt: `not_a_repository_space` für eine Entscheidung in einem Koordinations-Space, `not_a_coordination_space` für einen Repository-Space, der als Koordinations-Space beigetreten wird, und `space_kind_unknown` für einen Space, dessen Art sich nicht lesen lässt. Bisher meldeten diese Ablehnungen `validation`.
