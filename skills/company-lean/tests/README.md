# Company lean's tests

No recorded case: a case plays a trigger's messages or a tool's call, and
this skill has neither. The choice starts it by name on `skills/run`.

- That it loads, runs only by name and makes its one move:
  `the_lean_and_the_look_for_company_run_only_when_asked_by_name`
  (`os/crates/skills/tests/it/skills.rs`).
- That the move is within what the body takes is checked as the skill loads
  (`pai_body::moves::check`).
- The whole way, from Mood's want to the outcome: the acceptance's scenes
  `company-unanswered` and `company-answered`
  (`os/docs/brain-v3-acceptance.md`).

How it reads to someone at the desk is for a lamp. It hasn't been seen on one
yet.
