# A spoken forget on a virtual lamp

This is a test checkout for #12992, based on 7-t at `a7ab6fe41c`. Do not install it on a lamp.
The simulator gives its ordinary fixed face the lips and the known or unknown
identity of a scene on the host clock. A speaker is invented for each run.
Only synthetic speech from macOS goes to the virtual page microphone. The
page speaker drains into a byte count. No host microphone or camera is used.

Run from `os` on an Apple silicon Mac with the team's approved relay already
available to `pai-sim keys`. No key is needed for the build. Use a fresh bin
directory. It includes the product pins for name, ears and the turn worker.

```sh
python3 tools/forget-voice/build.py /tmp/learn-bin
python3 tools/forget-voice/voice.py /tmp/learn-bin voice all 0
```

The local build includes the bus recorder. An unpacked CI bundle omits it.
For that bundle, use a matching checkout with the test fixture, put the
voice programs and pinned models beside the simulator as above, and run
these commands from `os` in a shell using Cargo's default target directory.

```sh
cargo build --locked --release -p pai-bus --features pai-bus/sim-paths
python3 tools/forget-voice/voice.py /tmp/learn-bin voice all 0 --recorder target/release/pai-bus
```

The runner checks the recorder before starting a conversation. The name
detector reports readiness in `sim.log`. The live voice uses `pai-speak.log`.

Run just this one conversation first. The separate `transport` mode exercises
the page socket and simulated person without a relay. It never counts as voice.
The last two arguments select the kind and number (0 through 19). The kinds
are all (yes), keep (withdraw or question), one (forget one fact), about
(forget what was said on one subject), unknown
(the speaker has no memory id). Each run uses a fresh, private, short path.
Run serially. Never point this at somebody's memory. Do not share the folder.

## The 7-t runs

Use a fresh simulated lamp for each conversation. Run the six mixed cases
`keep 0`, `keep 2`, `one 1`, `one 3`, `unknown 0`, and `unknown 1`.
The two unknown cases test refusal to erase without an identified speaker.
They start with no known person's records and cannot demonstrate that
another person's existing records survived.

Then run `about 0` through `about 9` for ten separate subjects. The third
utterance asks to forget what the person said about their item. Verify
the lamp removes the item fact, leaves the unrelated violin fact and
answers both follow-ups accordingly. Count the result of each step. A
heard question with no answer must be recorded as such.

## Reading one result

The command reports where to read the result and whether sound came back.
It doesn't decide that the answer is right. Read `case.json` for the exact
inputs and `turns.jsonl` for the completed lines, the call verdicts, who the
world saw, the replies and any forget. The bus recording is `rec.jsonl`.
Read `memory/Record` locally to verify what remains. Keep credentials and
diagnostic logs private. Return only synthetic evidence, no setup files.

For the first pilot look for six completed lines and replies. Both facts
must be heard and attributed to the fixture. The first request must elicit
a confirmation and delete nothing. Only the answer from the same person
can trigger one full forget. Check that both facts are gone and that neither
answer to the final two questions gives them back. Do not count a refusal,
an unavailable service, or a dropped turn as success. For keep or unknown
nothing should go. For one, the violin location must stay. Record failed
starts separately and keep every attempted conversation in the denominator.
