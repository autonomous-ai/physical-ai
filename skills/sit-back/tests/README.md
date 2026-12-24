# Sit back's tests

No recorded case: a case plays a trigger's messages or a tool's call, and this skill has
neither. The mind asks for it by its name on `skills/run` (#12831).

- That it loads, watches nothing for itself, runs by its name and stays quiet once a person
  stopped it: `a_skill_the_mind_picks_watches_nothing_and_runs_by_its_name`
  (`os/crates/skills/tests/it/skills.rs`).
- What it says and doesn't say: `sit_back_says_nothing_of_a_body_and_takes_no_picture`.
- That the mind is told they lean in, and since when:
  `the_moment_says_how_they_sit_at_the_desk` (`os/crates/thought/src/tests.rs`).
- The recordings of its old trigger are the trigger engine's own tests now:
  `os/crates/skills/tests/triggered/sit-back`.
