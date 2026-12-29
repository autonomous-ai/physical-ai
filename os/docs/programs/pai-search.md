# `pai-search`: answers short web searches

## What it owns

Quick web lookups, for `pai-mind`, `pai-thought` and an agent at its work (through `pai-control`), on the private service `search/ask`.

- **The answer's shape:** at most five results, each a title, a link, a short text, the page's date when it has one and the engine's `score` when it gives one, or one short reason why not: `no_query`, `busy`, `late` or `failed`.
- **Nothing found is the engine's to say:** when every page came with the engine's own score and none reaches its bar, the answer has no results. The bar is DeepSeek's documented one (`rerank_score` 1.5 or above is "high quality", api-docs.deepseek.com/api/search; `HIGH_QUALITY`), not a number tuned here. DeepSeek finds pages for any words: asked the price of a thing with an invented name it gave five, so the lamp said "found" and never "nothing found" (Jade, 29 Dec). DuckDuckGo's pages have no score and come as they are, so only DeepSeek's answer can say that nothing matched: when DuckDuckGo answers instead (DeepSeek failed, slow or past its budget), what it finds is told as found.
- **How long:** until the proxy in `pai-cloud` answers, which ends a slow one by itself, or until its asker no longer waits (`late`). No limit of its own.
- **Several at once:** a slow one holds up no other. The proxy says how many: two that somebody asked for, and one of the thinking's own or an agent's, in a place of its own. One too many gets `busy`; it never waits in a queue.

It keeps nothing between questions. Its journal has one line for each: who asked, how many pages came or why none did, and after how long. When the proxy answered, one more line has the engine's scores of the pages as they came: `pai-search: scores: N pages, S scored, best B, R at or over 1.5`, so a lamp run shows the live scores the bar is judged by. Never the question or what a page says.

## What it never does

- It does not decide when to search, or put the answer into words. That is the asker.
- It does not reach the internet itself or hold the relay's key. It asks the proxy in `pai-cloud`, on the same computer.
- It does not do long research. That is `pai-tasks`.
- It does not look things up in the lamp's own memory. That is `pai-memory`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No fixed topic.

## What it writes

No fixed topic.

## Services and actions

| It answers | Asked by |
|---|---|
| `search/ask` | `pai-control`, `pai-mind`, `pai-thought` |

No fixed bus service or action called.

## Its code and tests

- Start in [`os/crates/search/src/main.rs`](../../../os/crates/search/src/main.rs).
- **On a lamp:** `os/deploy/product/pai-search.service`
- **Tests:** beside the code
- From `os/` run `cargo test --locked -p pai-search`.
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

None. The audit of 24 Dec 2026 read 5 fixed rules here and would keep them all: safety, a reflex, signal processing or plumbing.

## Run it alone

It stops at its start without a credential folder, and `alone.sh` does not make one. Any word will do for a first run:

```sh
mkdir -p -m 700 ~/.lampsim/search-try
echo try > ~/.lampsim/search-try/search-token
CREDENTIALS_DIRECTORY=~/.lampsim/search-try os/tools/program-pages/alone.sh pai-search
```

It builds the program and runs it beside `pai-sim`, the virtual lamp, until Ctrl-C. It needs Rust. It prints the bus folder (`BUS`) and where `pai-bus` is. In another terminal:

```sh
pai-bus --root BUS services                # `search/ask` is in the list
```

That is all it can show alone. It answers only the programs it names, so `pai-bus call` from your shell is refused, and a real result needs the proxy in `pai-cloud` (port 7741) with the relay's key. To see whole lookups with no key, run its tests, which bring their own stand-in proxy. From `os/`:

```sh
cargo test --locked -p pai-search
```

No acceptance scene exercises it: `run-scene.py` does not build it.

## Start reading here

- `os/crates/search/src/main.rs`: the whole program. Read `serve_round` (takes the questions, answers those that are over), then `answer` and `results` (the deadline and the shape), then `Proxy`.
- `os/crates/search/src/tests.rs`: a slow proxy, two questions at once, a caller who may not ask.
- `os/deploy/product/pai-search.service`: where its credential comes from on a lamp.
- It has no long page of its own: see "Quick web searches" in [mind.md](../mind.md).
