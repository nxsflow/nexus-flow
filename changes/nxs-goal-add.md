---
type: added
---
[en]
`nxs goal add --title <text>` adds a goal to the repository's coordination space, with a key such as `cb.1`, and `--description` or `--description-file`, `--reached-when` and `--owner`. A person's device adds it `later`, or in focus with `--focus`, last in the order or placed with `--before` or `--after` a goal in focus. A goal an agent such as pm adds is `proposed`, and `--focus` fails with `goal_change_needs_a_person`. Without a coordination space it fails with `no_coordination_space` and names `nxs space create-coordination`. It prints the goal as `nxs goal show` will.
[de]
`nxs goal add --title <Text>` legt ein Ziel im Koordinationsraum des Repositorys an, mit einem Schlüssel wie `cb.1`, und nimmt `--description` oder `--description-file`, `--reached-when` und `--owner`. Das Gerät einer Person legt es als `later` an, oder mit `--focus` im Fokus, zuletzt in der Reihenfolge oder mit `--before` oder `--after` neben ein Ziel im Fokus gesetzt. Ein Ziel, das ein Agent wie pm anlegt, ist `proposed`, und `--focus` scheitert mit `goal_change_needs_a_person`. Ohne Koordinationsraum scheitert es mit `no_coordination_space` und nennt `nxs space create-coordination`. Es gibt das Ziel so aus, wie `nxs goal show` es ausgeben wird.
