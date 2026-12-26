# Faces in an empty room, one lamp, 26 December 2026, 06:00 to 09:15 (+07)

Numbers only: no picture, no person, no word. The room was empty in every picture a person's Mac took of it (06:27 to
07:09, 07:55, 08:56, 09:05 to 09:38); the lamp moved, looked about and heard computer voices.

- `frames.jsonl`: every message of `humans/faces/tracked`, in order, the empty ones too. `t` is Unix ms, `age` the
  message's `age_ms`, a face is `[id, xmin, ymin, xmax, ymax, confidence]`, and `true` after it if the lamp said `facing`.
- `events.jsonl`: `arrived`, `left` and `face_came` of `world/events`, each once.

The lamp restarted its programs at 07:13 and 07:25 (builds 3, 4-m, 4-o) and at 08:50, 08:52 and 09:14: ids begin anew there.
Not in it: the detector's own faces before the tracker (nothing recorded them), 07:03:40 to 07:09 (between two parts),
and 08:52:19 to 09:14:09, when the eyes said nothing (another build was on trial, the camera was closed). A face is said about every 0.6 s.
