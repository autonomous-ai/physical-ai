# Cognee 1.6.21, written before its first run in the comparison of 2 January 2027

The newest version on PyPI that day. Its stores are its own, inside the program: a graph (Ladybug), vectors (LanceDB), SQLite. One setting, tried on
made-up lines alone with a stand-in for the model.

Its makers measured long talk twice. LoCoMo, revised in November 2026, is the nearer and newer one, so its main way is taken: `REPORT.md` A.2, `ingest.py`,
`preprocess.py` and `configs/locomo_hybrid_20_20_20.json` in [`cognee/eval_framework/locomo`](https://github.com/topoteretes/cognee/tree/main/cognee/eval_framework/locomo).

| what | as it runs here | its makers, over LoCoMo |
|---|---|---|
| a document | six lines of one talk; a single line left over joins the six before | the same |
| its head line | the day, the time, who speaks in it; with a line of the camera among them: "A line from 'camera' was said by nobody: it tells what was seen at that time."; with one of the lamp's log: "A line from 'log' was said by nobody: it tells what the lamp did or noticed itself." Neither counts as a speaker | the talk's number, its time and its two speakers. The two sentences are the same for every system that has a place for them |
| each line | `[date time] who: words`, as every system gets it | who and words |
| a list of all talks, as a document of its own | left out: on Monday it would know of Friday | given |
| how it's given | all since the last question in one `remember`, which runs its `improve` behind it | all in one `remember` |
| size of a piece | 4,096 asked for; its embedding at home takes 512 tokens, so a longer document is cut by itself. How many were stands at the end of the run | 4,096 |
| user | one, its default, for the whole record | one for each talk of two |
| search | `HYBRID_COMPLETION`: 20 passages, 20 entities with 10 ties each at most, 20 facts | the same |
| what it hands over | `only_context`: the prompt it would give its own model, question included | its own page for LoCoMo, left out |
| model calls | `custom`, `hosted_vllm/…`, replies as JSON, [their page for vLLM](https://docs.cognee.ai/setup-configuration/llm-providers) | OpenAI |
| embedding | `perplexity-ai/pplx-embed-v1-0.6b`, 1,024 numbers, 8 bits, on the processor: what it takes by itself at home when nothing is configured | OpenAI's large one |
| reports to its maker | off | on |

Its second way over LoCoMo (5 / 5 / 5, with pages written for that test) isn't taken. One document that fails after all its own tries stops the others of
the same `remember`, and the finished ones stay. `cognify` is then asked for the rest again until no more get in; a talk it has no facts of counts in `talks_that_left_no_memory`.

**What differs on an Intel Mac.** It needs macOS 15 or newer. Three packages have no build for it in the version Cognee asks for, so `overrides.in` takes the last
one that has: `lancedb` 0.25.3 (0.39), `pylance` 0.39.0 (12.0), `onnxruntime` 1.23.2 (1.24 and newer). With them LanceDB doesn't tidy its files, so the size on the
disk is an upper bound. Over 500 made-up lines, given a talk at a time, both sets found the same text, letter for letter, on a Mac with Apple's chip.

    ./fetch.sh FOLDER
    BENCH_CACHE=FOLDER/models SANDBOX=shut.sb BENCH_MODEL_URL=http://127.0.0.1:PORT/cognee/v1 \
      python3 -B ../bench.py RECORD OUT -- FOLDER/venv/bin/python -I ../arms/cognee_graph.py

`shut.sb` lets it reach this machine alone and look up no name outside. The arm's error output says at each `settle` how many documents went in and what `improve` did, and at the end it has no facts of how
many, by its own mark, and how many were cut; their text can be found all the same. Its size on the disk is that of `OUT/arm`.
