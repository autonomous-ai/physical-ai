# now-count: sixty questions about right now

Whether the talk answers right about the moment: who is here and since when, what was just said and by whom, what
the lamp did last and why, what that sound was, whether it is dark, whether anybody was here before.

- `questions.json`: the sixty, on ten made pages of `world/state`, each with its true answer and `told`, the patterns
  that find that fact in the request.
- `asks.jsonl`: for each page the first request `pai-mind` sends. `asks-before.jsonl`: the same before the talk was
  told what happened lately (`os/crates/mind/src/lately.rs`).
  `asks-next.jsonl`: with how long somebody was away, how long a mute was and that a face has gone.
- `count.py --told`: which facts are in the request at all. No model, no key.
- `count.py --first-word N --base URL --key-file FILE --model NAME`: how long the first word takes, with the list of
  what happened as it is and with all 64 things in it.
- `count.py OUT.jsonl --base URL --key-file FILE --model NAME`: asks the model, two at a time. A person reads whether
  each answer is right. A wrong one is then one of three: not in the world, not told (`told` is false), or told and
  not used by the model.

Making the requests again, from `os/`:

    NOW_PAGES=/tmp/pages.jsonl cargo test -p pai-world --lib the_pages_for_the_now_count -- --ignored
    NOW_PAGES=/tmp/pages.jsonl NOW_ASKS=/tmp/asks.jsonl cargo test -p pai-mind --test program the_requests_for_the_now_count -- --ignored

The pages are played through the real `pai-world` crate, the requests taken from the real `pai-mind` program. The
lines before the question are played with a scripted model, so the lamp's own words in them are ours.
