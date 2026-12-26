# The real `pai-tasks`, a hundred jobs

`plays.py PAI_TASKS` runs the real program on a store and a bus of its own, beside `harness`, a scripted Harness that
starts nothing. No scene plays it: the virtual lamp has a stand-in for it. No model, no lamp, no person's words.

    cargo build --release -p pai-tasks
    python3 -B os/tools/brain-counts/tasks/plays.py os/target/release/pai-tasks

| Kind | What happens |
|---|---|
| `one` | a job, done after 0.5 to 2.5 s |
| `two` | two at once, each with its own answer |
| `refused` | its agent never took it |
| `twice` | the same yes given two times |
| `anew` | `pai-tasks` killed and started again while the agent works |
| `cut` | the same while the job is being handed to the agent |

A job is right when Harness was asked to start it once, `tasks/progress` said that it began and how it ended, with the
agent's own answer, and that word was owed to whoever asked until it was told, and not after. It ends with a `ROW` line
for the page, and with 1 when a job was wrong.

`last_answer.py BEFORE AFTER` is the one count here that asks a model: what the agent on the lamp writes at the end of
five tasks with a list, by the guidance of each revision. All of it in, free of markdown, how long, how it begins.
