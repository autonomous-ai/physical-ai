# Startle checks

No lamp recording has been collected for this skill, and this directory is
not evidence of a lamp run. `crates/expression/tests/it/sudden_engine.rs`
reads this skill's `skill.toml` as Expression reads it and plays a sudden
sound through the planner: the head ducks far enough for its servos to
follow and comes back, and a catalogue's own sudden clip is never played.
`crates/skills/tests/it/skills.rs` loads the folder as pai-skills loads it.
The lamp check is a played clap with someone at the arm.
