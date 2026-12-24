# Welcome back's tests

No recorded case: a case plays a trigger's messages or a tool's call, and this
skill has neither. The mind asks for it by its name on `skills/run` (#12831).

- That it loads, watches nothing for itself and runs by its name:
  `a_skill_the_mind_picks_watches_nothing_and_runs_by_its_name`
  (`os/crates/skills/tests/it/skills.rs`).
- The hello on a return, from the mind's pick to the words: the acceptance's scene
  `thought-welcome` (`os/docs/brain-v3-acceptance.md`).
- The recordings of its old trigger are the trigger engine's own tests now:
  `os/crates/skills/tests/triggered/welcome-back`.
