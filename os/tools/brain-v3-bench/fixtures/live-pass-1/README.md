The live test's pass 1 on lamp-dbda, 20 Dec 21:43 (Brain v3, train 1's build). The PM's 21:5x on #11876: the pass read "reminder said x0", but the lamp said the reminder once, by the voice's own fixed line.

- `journal.jsonl`: the pass's own rows from the lamp's journal, 21:44:40 to 21:47:10, for `pai-voice`, `pai-skills` and `pai-actions`. They are only the line forms the reader uses, with quoted text masked. They are the lamp's own lines; no person's words are in them.
- `recording.jsonl`: rebuilt, because the pass's recording was removed with the pass, as the bench does. `schedule/due` is said every second, with `pending` rising at the reminder's due. Nothing is on `voice/said` holding the reminder's words, which is how the pass read it.
- `played.json`: the reminder line, ending a little before the voice heard it (`request 13 heard … the last 231 ms after the line ended`).
