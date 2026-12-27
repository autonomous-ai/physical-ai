# pai-model-standin

Brain v3's test rig, part 3 ([`docs/brain-v3.md`](../../docs/brain-v3.md), "The test rig"): a scripted stand-in for the fast model, for the mind's tests. No part of a lamp uses it.

It answers the OpenAI-compatible `POST {base}/chat/completions` the voice's second route calls today (`crates/voice/src/second_provider/net/chat.rs`), streamed (server-sent events ending `data: [DONE]`) or whole, and `GET {base}/models` for a client's warm. What it says comes from a script, so a test knows the words, the tool calls and their timing in advance, and every request is kept in order of arrival, so a test can check what the mind sent.

The second route's own chat client is tested against it (`the_scripted_model_is_read_by_the_second_routes_own_chat_client` in `crates/voice/src/second_provider/services.rs`): its words arrive as text, its call whole with its arguments, and a scripted 503 as the client's error.

## In a Rust test

```rust
use pai_model_standin::{Script, Standin};

let standin = Standin::start(Script::parse(r#"{"turns": [
    {"when": "timer", "first_ms": 600, "say": "One minute.",
     "calls": [{"name": "set_timer", "arguments": {"text": "timer", "seconds": 60}}]}]}"#)?)?;
// Point the client at standin.base_url(), with standin.token() as its key.
// ... run the turn ...
assert_eq!(standin.asked()[0].turn, Some(0)); // the request, as sent
assert!(standin.unused().is_empty());          // every turn was used
```

## Beside a virtual lamp

`pai-sim model DIR --script FILE [--listen 127.0.0.1:7735] [--scene-clock DIR/scene-clock]`: its token in `DIR/model.token` (0600), every request in `DIR/model.asked.jsonl`. An example script is [`scripts/desk.json`](scripts/desk.json).

## On a desk played fast

A scene played by `pai-sim scene` (the rig's part 1) moves its own clock, kept in `DIR/scene-clock`, much faster than real time. With `--scene-clock` (in a Rust test, `standin.follow_clock(path)`), every wait of the script is the scene's: a turn's `first_ms` is that much of the scene, so a mind on the scene's clock sees the timing the script names, not a model stalled for minutes. A wait is never longer than the same span of real time, so a scene that has ended, and its clock with it, hangs nothing. Each request is kept with the scene's time it came at (`scene_us`), the time the rig's recording stamps.

## The script

```json
{"model": "lamp-mind", "turns": [
  {"when": "timer", "role": "user", "again": true, "first_ms": 900, "every_ms": 60, "say": "One minute, starting now.",
   "calls": [{"name": "set_timer", "arguments": {"text": "timer", "seconds": 60}}]},
  {"role": "tool", "when": "\"ok\":false", "say": "I couldn't set it."},
  {"role": "tool", "again": true, "say": "It's set."},
  {"when": "think", "first_ms": 3500, "say": "Past three seconds, on purpose."},
  {"when": "relay down", "status": 503},
  {"again": true, "say": "Sorry, could you say that again?"}
]}
```

Each request takes the first turn that fits it.

| Field | Meaning | Default |
|---|---|---|
| `model` | the name it answers as | `lamp-mind` |
| `when` | the turn fits a request whose last message's text holds these words (any case) | any text |
| `role` | and whose last message is from this role (`user`, `tool`, ...) | any role |
| `again` | the turn fits every time; otherwise it is used once, so a script reads as the conversation in order | `false` |
| `first_ms` | how long until its first word or call | 300 |
| `every_ms` | then between one word and the next | 30 |
| `say` | the words, sent a word at a time | none |
| `calls` | the tools it asks for, each `{"name", "arguments"}`, after the words | none |
| `status` | in place of an answer: this HTTP error (400 to 599), after `first_ms` | none |
| `cut_after` | the stream ends after this many chunks, with no `[DONE]`, as a dropped connection does | none |
| `silent` | it never answers: the caller's own time limit is what is tested | `false` |

A request no turn fits is answered 500, "no scripted turn answers", and kept with no turn. A script that can't be played (no turns, a turn with nothing to say and no failure, more than one failure, an unknown field) is refused when it is read, with why.

Loopback only, and only for a caller holding the stand-in's token as its `Authorization: Bearer` key. A compressed or chunked request body is refused (400).

## Not yet

- It answers OpenAI-compatible chat only. If the mind settles on another wire, the stand-in follows it.
