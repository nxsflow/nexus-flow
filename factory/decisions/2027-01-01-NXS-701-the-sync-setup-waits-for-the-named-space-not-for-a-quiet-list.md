# 2027-01-01 · NXS-701 · The sync setup waits for the named space, not for a quiet list of spaces

- Decided by: coder, on the ticket's request to propose the wait
- Why: a new device gets the space `nexus-flow.toml` names once a device of the account that holds the space adds it, and a device that did not pair it does so only at its next sync. The setup took the account's spaces as complete after 2 quiet seconds and answered `conflict`, though the account held the space. It now catches up again until the named space is there. When `[sync] account` is the account the device joined, that account holds the space: the setup waits as long as it waits for the browser (10 minutes, `connect::WAIT`) and ends in `timeout`. Otherwise it waits 30 seconds, as long as the setup waits for the account's other devices in a moved space (NXS-672), and then ends in `conflict`, with the file's space id kept (NXS-670).
- Instead of: a wait of minutes for a file without `[sync] account`, which makes a person who signed in with the wrong account wait that long for the `conflict`; or no wait beyond the catch-up, which is the defect.
- Topics: sync, setup
