# `pai-search`: quick web lookups

## What it owns

One quick web lookup at a time, for `pai-mind` and `pai-voice`, on the private service `search/ask`.

- **The answer's shape:** at most three results, each a title, a link and a short text, or one short reason why not: `no_query`, `busy`, `late` or `failed`.
- **The deadline:** a lookup is cut at 1.4 s, or sooner if the asker's own time runs out. A second question during a lookup gets `busy`; it never waits in a queue.

It keeps nothing between questions.

## What it never does

- It does not decide when to search, or put the answer into words. That is the asker, `pai-mind` or `pai-voice`.
- It does not reach the internet itself or hold the relay's key. It asks the proxy in `pai-cloud`, on the same computer.
- It does not do long research. That is `pai-tasks`.
- It does not look things up in the lamp's own memory. That is `pai-memory`.

<!-- facts: made by os/tools/program-pages/pages.py, not by hand -->

## What it reads

No topic.

## What it writes

No topic.

## Asks

| It answers | Asked by |
|---|---|
| `search/ask` | `pai-mind`, `pai-voice` |

## Its code and tests

- **Code:** `os/crates/search`
- **On a lamp:** `os/deploy/product/pai-search.service`
- **Tests:** beside the code
- **Run them,** from `os/`: `cargo test --locked -p pai-search`
- **Scenes that check a topic it writes:** none

<!-- /facts -->

## Rules to go

None marked yet: the audit's rows for this program are not in the rules register yet.

We saw no clear ones. `BUDGET` (1.4 s) is a timeout and `MAX_BODY` (128 KiB) a size limit, and the cuts to three results and 500 characters are sizes too. That is our reading, not a ruling.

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

That is all it can show alone. It answers only `pai-mind` and `pai-voice`, so `pai-bus call` from your shell is refused, and a real result needs the proxy in `pai-cloud` (port 7741) with the relay's key. To see whole lookups with no key, run its tests, which bring their own stand-in proxy. From `os/`:

```sh
cargo test --locked -p pai-search
```

No acceptance scene exercises it: `run-scene.py` does not build it.

## Start reading here

- `os/crates/search/src/main.rs`: the whole program. Read `serve_one` (one question at a time), then `answer` and `results` (the deadline and the shape), then `Proxy`.
- `os/crates/search/src/tests.rs`: a slow proxy, two questions at once, a caller who may not ask.
- `os/deploy/product/pai-search.service`: where its credential comes from on a lamp.
- It has no long page of its own: see "Quick web searches" in [mind.md](../mind.md).
