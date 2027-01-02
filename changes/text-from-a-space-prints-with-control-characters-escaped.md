---
type: security
tickets: [NXS-709]
---
In a terminal, text from a space prints with its control characters escaped, such as `\u{1b}`: titles, descriptions, notes, comments, names and the other text that members write. The same holds for bidirectional controls such as U+202E and U+061C. Line breaks, tabs, umlauts and emoji print as they are. `--md`, `--json` and output into a pipe or file keep the text as it was written.
