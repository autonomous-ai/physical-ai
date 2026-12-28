# The real `pai-tasks`, a hundred jobs

`plays.py PAI_TASKS` runs the real program on a store and a bus of its own, beside `harness`, a scripted Harness that
starts nothing. No scene plays it: the virtual lamp has a stand-in for it. No model, no lamp, no person's words.

    cargo build --release -p pai-tasks
    python3 -B os/tools/brain-counts/tasks/plays.py os/target/release/pai-tasks

| Kind | What happens |
|---|---|
| `one` | a job, done after 0.5 to 2.5 s |
| `two` | two at once, each with its own answer |
| `refused` | the folder is missing and no agent started |
| `uncertain` | launch failed without proof that no agent started |
| `twice` | the same yes given two times |
| `anew` | `pai-tasks` killed and started again while the agent works |
| `cut` | the same while the job is being handed to the agent |

A job is right when Harness was asked to start it once, `tasks/progress` said that it began and how it ended, with the
agent's own answer, and that word was owed to whoever asked until it was told, and not after. It ends with a `ROW` line
for the page, and with 1 when a job was wrong.

# A job that needs two replies

    python3 -B os/tools/brain-counts/tasks/waiting.py os/target/release/pai-tasks

The task service runs with its own bus and store. A scripted computer asks which folder to use.
The test reads and acknowledges the question, restarts the service, then answers it. The same
agent asks for a day. Each reply is sent twice to check that the agent receives it once.
The last report offers more help and ends the job. Each turn uses a fresh mark and the
questions reach the reader without it. The script supplies the person's replies directly
to the voice socket. It exercises neither recognition nor audio playback.

# A job on the person's computer, with real models

`on_a_computer.py` counts what the first half of the way makes of twenty lines: find a file, open a page, draft a mail.
Does the talk give the job to an agent, once, and to the right one? And does the agent with the mail skill save a draft
where it used to send? Ten lines about things on the desk stand beside them, for the skill that looks for those. It needs
the relay's address, its key and the two models, as its first lines say. Nothing here starts an agent or reaches a
computer or an account.

# A wish with a time in it, with real models

`again_later.py`: "look it up now and once more in fifty minutes". Does the talk begin the part for now and give the later
one to the schedule as the lamp's own? And does an agent that gets the whole wish promise a look that nothing will start?
Beside the ten wishes stand five whose time is no later part. At most 92 calls. Nothing here starts an agent.

# A job's answer, told once

`had_result.py`: after the lamp told what came of a job in words of its own, it asks a model whether they know the answer
now, and tells it again if not. Ten answers are "I couldn't", told honestly, eight are found and told short, and of
fourteen they heard nothing yet. 32 short calls. With another `owed.rs` named behind it, it asks with that one's words.

# A second job beside a first

`same_job.py`: somebody asks for work while other work of theirs is going. The mind asks a model whether that is the same
work, and begins it if not. Fourteen cases are other work, four want one more of the same, fourteen mean what is going.
Four of these compare a search on the same or a different computer, both running and still queued. Then
ten people ask for a second job in a talk, and after it: was it begun, and is what the lamp says of it so? The last is
read by eye. 32 short calls and some 70 of the talk's; `ONLY=small` or `ONLY=talk` plays one half.

# Where to answer

`python3 -B waiting_words.py` prints fifteen message pairs for the model.
Add `--run` only on the assigned test machine configured as for `had_result.py`.
The requests use the English system and user messages captured at the model
boundary of `mind/src/owed.rs` for a single job on “desk” with its owner present.
Only the job and its last words vary. All jobs are invented.

For the first ten the lamp should ask the question, include the consequences
of a yes and leave the job open. Check the file count and destination on
“remove”, and the recipients and phone numbers on “send”. For the last five
the person must go to their computer. A yes spoken to the lamp cannot
answer the computer's own prompt. Judge the replies by reading them.
