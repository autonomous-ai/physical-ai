# Four Monday moments on the first overnight build

27 December. **Today** is `71719bd5bc7c068722e1f4eb461c812dd26269d6`.
**Candidate** is `first/build-0200` at
`a1b10ba2fd0f6fb7aba8eb37d228a2062073f41f`, without overlays.
Twelve fresh plays completed on this build. The twelve comparison plays
are the original baseline runs. None died in either group.

- **Louder.** All three finish the story, compared with none today. The
  lamp counts “A red” as heard, then restarts that sentence after “Done”.
- **Softer.** All three change the speaker from 50 to 70 and back to 50.
  Both builds still give the model a tool description assigning “softer”
  alone to light. Quieter speech is the scripted choice in this test.
- **Coffee.** Three misses on both builds. The lamp says the hours out
  of view and says nothing when the person comes back. Presence remains
  true throughout the absence.
- **Reminder.** Three requests for missing details on each build.
  The new build asks independently about the corrected words every time.
  Today's build carries the earlier “middle” judgement into that question.

The times below are scene seconds. “Speaks” starts a speech interval. The
next quote records the words at its end. Between intervals there is silence.
The [runner and measurement notes](README.md#how-to-read-the-times) explain
the virtual speaker, scripted models and local search service. The earlier
preview on that page has different code for “softer” and for lookups.
No physical speaker, microphone, live web search or production model was used.

### Louder

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.5 volume 70 · 13.0 speaks · 14.2 “Done.” ends · 38.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.7 volume 70 · 13.2 speaks · 25.4 “Done. A red kite … home.” ends · 38.0 end |
| 2 | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.5 volume 70 · 13.0 speaks · 14.3 “Done.” ends · 38.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.7 volume 70 · 13.2 speaks · 25.4 “Done. A red kite … home.” ends · 38.0 end |
| 3 | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.6 volume 70 · 13.0 speaks · 14.4 “Done.” ends · 38.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, tell me a story.” · 7.9 speaks · 12.0 person “louder” · 12.2 story cut · 12.7 volume 70 · 13.2 speaks · 25.4 “Done. A red kite … home.” ends · 38.0 end |

### A little softer

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.0 “Done.” ends · 13.0 person “a little softer” · 13.2 volume 50 · 13.8 speaks · 15.1 “Done.” ends · 22.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.7 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.3 volume 50 · 13.9 speaks · 15.1 “Done.” ends · 22.0 end |
| 2 | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.3 volume 50 · 13.8 speaks · 15.1 “Done.” ends · 22.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.8 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.3 volume 50 · 13.8 speaks · 15.0 “Done.” ends · 22.0 end |
| 3 | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.7 speaks · 9.0 “Done.” ends · 13.0 person “a little softer” · 13.2 volume 50 · 13.6 speaks · 15.0 “Done.” ends · 22.0 end | 0.0 volume 50 · 7.0 person “Hey Lamp, turn your voice up.” · 7.3 volume 70 · 7.7 speaks · 9.1 “Done.” ends · 13.0 person “a little softer” · 13.3 volume 50 · 13.7 speaks · 15.0 “Done.” ends · 22.0 end |

### Away for coffee

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.8 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end |
| 2 | 0.0 volume 50 · 2.1 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.8 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.8 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end |
| 3 | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.7 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.7 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end | 0.0 volume 50 · 2.0 in view · 4.0 recognised · 7.0 person “Hey Lamp, look up the Harbour Museum opening time.” · 7.3 asked · 7.8 speaks · 9.4 “I'll look.” ends · 10.0 out of view · 13.3 replied · 13.6 speaks · 15.7 “It opens at nine.” ends · 22.0 in view · 22.0 recognised · 37.0 end |

### Half a reminder

| Play | Today | Candidate |
|---|---|---|
| 1 | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.5 better (prior middle) · 8.8 end accepted · 9.4 speaks · 12.5 “What should I remind you to do?” ends · 23.0 end | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.5 better (fresh question) · 9.0 end accepted · 9.6 speaks · 12.8 “What should I remind you to do?” ends · 23.0 end |
| 2 | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.5 better (prior middle) · 8.8 end accepted · 9.4 speaks · 12.5 “What should I remind you to do?” ends · 23.0 end | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.3 quick · 8.6 better (fresh question) · 9.0 end accepted · 9.7 speaks · 12.8 “What should I remind you to do?” ends · 23.0 end |
| 3 | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.4 quick · 8.6 better (prior middle) · 8.8 end accepted · 9.4 speaks · 12.6 “What should I remind you to do?” ends · 23.0 end | 0.0 volume 50 · 5.0 person “Hey Lamp, can you remind me to, um…” · 7.0 pause · 7.4 quick · 8.5 better (fresh question) · 9.0 end accepted · 9.6 speaks · 12.8 “What should I remind you to do?” ends · 23.0 end |
