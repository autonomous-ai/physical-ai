# A spoken forget on a virtual lamp

This is a test checkout for #12992, based on 7-o. Do not install it on a lamp.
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

Run just this one conversation first. The separate `transport` mode exercises
the page socket and simulated person without a relay. It never counts as voice.
The last two arguments select the kind and number (0 through 19). The kinds
are all (yes), keep (withdraw or question), one (forget one fact), unknown
(the speaker has no memory id). Each run uses a fresh, private, short path.
Run serially. Never point this at somebody's memory. Do not share the folder.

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
