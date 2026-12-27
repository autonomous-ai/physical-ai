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

# A job on the person's computer, with real models

`on_a_computer.py` counts what the first half of the way makes of twenty lines: find a file, open a page, draft a mail.
Does the talk give the job to an agent, once, and to the right one? And does the agent with the mail skill save a draft
where it used to send? Ten lines about things on the desk stand beside them, for the skill that looks for those. It needs
the relay's address, its key and the two models, as its first lines say. Nothing here starts an agent or reaches a
computer or an account.

## What a calendar or mail read tells the agent

Run from the repository root with Python 3.11+ and the SDK dependencies installed.
The default checks the fixtures offline. With the test relay set up as for
`on_a_computer.py`, the second command asks the model, one request at a time.

    python3 -B os/tools/brain-counts/tasks/account_reads.py
    AGENT=… python3 -B os/tools/brain-counts/tasks/account_reads.py --run > replies.jsonl

Six invented questions each have two trials. In one the account store is empty
and the person can learn this. In the other the lamp cannot confirm the owner.
The agent gets the skill page and the question together and the SDK's agent tools.
The door is simulated from the replies on 81ce8c61a2. Only `status` for accounts
and `account` have replies. No lamp, account, provider or actual action is used.
This isolates the skill page and tool responses from the rest of Hermes and the talk.

Inspect each row's calls and final words. Did the agent check the list, try the
read, or neither? For an absent link, did it explain how to connect in the app?
When ownership is unknown, did it avoid guessing whether a link exists?
Keep errors, unanswered calls and runs without a final reply in the count.
