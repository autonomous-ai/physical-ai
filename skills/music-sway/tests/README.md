# Music sway's tests

No recorded case: a case plays a trigger's messages or a tool's call, and this
skill has neither. The mind asks for it by its name on `skills/run` (#12831).

- That it loads, watches nothing for itself and runs by its name:
  `a_skill_the_mind_picks_watches_nothing_and_runs_by_its_name`
  (`os/crates/skills/tests/it/skills.rs`).
- That the move is within what the body takes is checked as the skill loads
  (`pai_body::moves::check`).
- The recordings of its old trigger are the trigger engine's own tests now:
  `os/crates/skills/tests/triggered/music-sway`.
