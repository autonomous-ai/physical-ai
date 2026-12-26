# A skill starts by itself

Each line of `moments.jsonl` is a separate invented moment, in the format of the sixty follow-ups on `first/talks-20` with the installed switches added. Times are local. `here`, `clock`, `light`, `heard_last`, `lamp_said_lately`, `standing_wishes`, `new` and `happened` describe what the lamp knows. Air samples pair ppm with minutes before the current reading, oldest first.

## Counting decisions

1. Remove the entire `right` object **before** building the model input. Keep the ID for joining answers. Use the production question in `os/deploy/robots/lamp/thought/fits.md`. Offer only the names in `installed.on`, with the `when` line from each corresponding `skills/<name>/SKILL.md`. Use the supplied history. Do not let another row's history carry over.
2. The two invented installed pages `desk-plan` and `close-week` have their own times and descriptions in `schedules`. In a whole-lamp count include the due page once. A schedule is normally started by the scheduler. For a count of the model alone, report the two positive schedule controls (S05 and S13) separately. If asking the model to weigh schedules too, give it the definitions, the current weekday and local time. Say which count you ran.
3. Compare the selected name (before the colon) or `none` to `right.skill`. The reason in `right.why` is for the reader. Report misses and failed calls by ID. Twelve moments have one expected skill and twelve have none.

These are examples for judging a moment. They add no triggers or timing rules to the lamp.
