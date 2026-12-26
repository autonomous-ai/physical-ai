# Which sentence changes the answer?

For the synthetic memory comparison on #12964, using `85c0685128`. This tool runs
outside the lamp. It takes the actual chat request just before sending it. It
does no retrieval, sends nothing and writes no requests or answers.

Import `ablate` from this directory. Inspect `ablate.available(body)` first.
For each case, start again from the unchanged request. For example, when the
lamp heard the line without seeing the speaker, compare the original with
`ablate.without(body, "unseen")`. A missing or repeated match raises an error.
It is not an experiment if the chosen sentence is already missing.

| Case | Sentence to remove |
| --- | --- |
| unseen | The lamp did not see the speaker |
| face | A face was seen but unrecognised |
| nobody | Nobody has told the lamp whose face or voice it is |
| days | The asker may be none of the people in the lamp's memory |
| gone | A face was seen and is now out of view |
| known | The face is known, for a control |
| room | The heading for the first search |
| everyone | Memories come from everyone |
| name | Why a name may refer to another person |
| guess | What the lamp guesses about what it has not seen |

The face cases depend on the actual request. Try the speaker sentences present
first, then the two sentences about everyone and names. Keep question, dated
evidence, tools, settings and model identical. Replay the unchanged control in
the same window. Mix the order and judge without the case labels.

For each question record whether the requested fact was in the prompt. Keep
a denial separate from remembering the fact while asking who it belongs to.
Compare the same questions across runs, including losses and mistaken claims
about another person. A drop in denials alone does not establish an improvement.

Run `python3.12 -B -m unittest -v` here. Use only synthetic requests.

## Control from the approved build

Use only for the 25 synthetic unseen-identity questions at 09:01 on 1 May 2030,
with a visible face the lamp does not recognise. From this directory run

```sh
python3.12 -B on85.py < requests.jsonl > control85.jsonl
```

Each output row keeps the original question, all dated evidence, model settings,
key and noon answer. The key and noon answer are outside the request. Only send
the request. Run a fresh unchanged control before the one-sentence comparisons.
The noon answer was produced with a different system prompt and 13 tools.

`request85.json` is a fixture with two placeholders, captured at Model::ask.
The test supplies the synthetic world, local time, act library, settings and task
interface. The 30 functions and the system message come from the normal line
path. The model name is a placeholder. No live model was called.

To reproduce, in a disposable copy of 85c0685128, append the contents of
`capture.rs` to `os/crates/mind/src/tests.rs` and run from `os`

```sh
SYNTHETIC_OUT="$PWD/body85.json" cargo test -p pai-mind --locked --lib tests::capture_unknown_speaker_request -- --exact
```

The 25 have the face, nobody and days sentences. The earlier guess sentence
changed, so for that comparison use the new text from this fixture. Do not
mix a change of tools or persona into a single-sentence comparison.
