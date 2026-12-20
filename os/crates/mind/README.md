# pai-mind

Brain v3's mind, first version ([brain-v3.md](../../docs/brain-v3.md), piece 6;
[the contract](../../docs/brain-v3-contract.md), `mind/hear` and `mind/decision`).

One handler, `Mind::hear`, serves two doors:

- **The voice's hand-over** ([second-voice.md](../../docs/second-voice.md), "Local agent as the
  mind"): a loopback chat-completions endpoint, `POST /v1/chat/completions` on `--listen`
  (default `127.0.0.1:18454`). The voice sends the final line as one user message with model
  `lamp-mind`, streaming on, and speaks the answer as it streams back. Point the voice at it with
  `PAI_SECOND_CHAT=agent` and `PAI_SECOND_AGENT_URL=http://127.0.0.1:18454/v1`.
- **The bus ask `mind/hear`** (private): `{line, words, who, called{open, why}, start_us}`. In this
  version the reply comes once, when the answer has ended: `{accepted, clauses: [..], decision,
  said, quiet}`. Streaming back over the bus waits for the voice to move to this ask.

For each line it reads the kept `world/state`, asks `memory/recall` (at most 400 ms, answered
without it after that), calls the fast model once with no tools, sends the answer out clause by
clause as each is whole, and publishes `mind/decision`
(`{id, cause: "line", cause_id, acts: [], said, quiet}`, names and codes only, no words). A newer
line from either door stops an older answer at its next piece (`quiet: "superseded"`); a caller
that stops reading cuts it (`"cut"`). On the chat door, an answer that ends whole ends with
`[DONE]`; a cut one doesn't, and a line with nothing said gets a 502, so the voice knows.

## The model

The fast model the voice's second route asks, from the same settings file (`--second-config`, the
voice's `second.json`): DeepSeek through the relay, thinking off, at temperature 0.3, when the
settings name the relay; otherwise the configured `llm_*` chat. A small streamed chat client of
its own (reqwest, rustls with ring): no dependency on pai-voice. Plain `http` only to a loopback
literal, for the scripted model on the same machine. Without `--second-config` it runs, and every
line fails at once, saying so.

## Running it

    pai-mind --bus-root /run/pai-bus [--listen 127.0.0.1:18454] [--second-config FILE]

`pai-mind.service` here is its unit. It stays beside the crate, not in `deploy/product`, until the
mind joins the product build. `pai-sim run DIR` starts it when the binary is beside pai-sim, with
`DIR/mind/second.json` as its settings when that file is there.

## Not yet

- Memory takes `memory/recall` from the voice's unit alone today, so on a lamp the mind's recall is
  refused and it answers without memory until memory names `pai-mind.service`.
- No tools and no acts: `acts` is empty, and `mind/thread` and `mind/moment` come later.
- The contract's mind types are local (`Line`, `Decision`) until they are in `pai_msgs`.
