# Cognee 1.6.21, written before its first run in the comparison of 2 January 2027

The newest version on PyPI that day. Its stores are its own, inside the program: a graph (Ladybug), vectors (LanceDB), SQLite. One setting, tried on
made-up lines alone with a stand-in for the model.

| what | as it runs here | its makers |
|---|---|---|
| how a talk is given | `remember`, one document a talk, `[date time] who: words` a row; for the outside test the twenty lines `bench.py` gives at a time | the default way in ([remember](https://docs.cognee.ai/core-concepts/main-operations/remember)). Times stay in the text, and it makes dates in a text part of the graph by itself |
| user | one, its default, for the whole record | default |
| what it makes of it behind (`improve`: conflicting facts, an index over all) | once, over all that is new, before a question is asked and waited for | default is after every `remember`. Here `self_improvement=False` and then `improve()`, both in [their guide](https://docs.cognee.ai/core-concepts/main-operations/improve): after each talk it goes over the whole record again, and a talk took 3.5 s at the beginning and 7.5 s after 45 |
| search | `HYBRID_COMPLETION`, 20 chunks and 20 entities | the default kind of search; 20 and 20 is what they took for a long conversation in [their own report](https://github.com/topoteretes/cognee/blob/main/cognee/eval_framework/beam/REPORT.md) (BEAM, fixed retrieval). The default is 15 |
| what it hands over | `only_context`: the prompt it would give its own model, question included | its own way to let another model answer |
| model calls | `custom`, `hosted_vllm/…`, replies as JSON | [their page for vLLM](https://docs.cognee.ai/setup-configuration/llm-providers) |
| embedding | `perplexity-ai/pplx-embed-v1-0.6b`, 1,024 numbers, 8 bits, on the processor, chunks of 512 tokens | what it takes by itself when nothing is configured and it runs at home, with the same 512 |
| reports to its maker | off | on |

**What differs on an Intel Mac.** It needs macOS 15 or newer. Three packages have no build for it in the version Cognee asks for, so `overrides.in` takes the last
one that has: `lancedb` 0.25.3 (0.39), `pylance` 0.39.0 (12.0), `onnxruntime` 1.23.2 (1.24 and newer). With them LanceDB doesn't tidy its files, so the size on the
disk is an upper bound. Over 500 made-up lines both sets found the same text, letter for letter, on a Mac with Apple's chip.

**What was left out of their report,** as it was made for that test alone: a prompt for each kind of question, each line a chunk of its own, and sessions.

    ./fetch.sh FOLDER
    BENCH_CACHE=FOLDER/models SANDBOX=shut.sb BENCH_MODEL_URL=http://127.0.0.1:PORT/cognee/v1 \
      python3 -B ../bench.py RECORD OUT -- FOLDER/venv/bin/python -I ../arms/cognee_graph.py

`shut.sb` lets it reach this machine alone and look up no name outside. `talks_that_left_no_memory` are those it failed on. Its size on the disk is that of `OUT/arm`.
