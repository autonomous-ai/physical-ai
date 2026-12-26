# Asking for a skill by its own words

The owner made Desk Glow on the lamp and gave it the words “desk glow on”.
There is no installed function for it. The talk offers `made_desk_glow` from
`made_asks`. Does it choose it when asked and leave it alone otherwise?

`desk-glow.json` holds ten first requests from the talk in this checkout.
The room, person and memory come from the Rust test. The catalog has that
one made skill and the talk offers 17 functions in all. Only the final user
message changes. To print the ten requests, one per line, from this folder:

```sh
python3 - <<'PY'
import json
with open("desk-glow.json") as source:
    sample = json.load(source)
for line in sample["lines"]:
    print(json.dumps({"messages": [sample["system"], line], "tools": sample["tools"]}))
PY
```

Ask the talk model once per request, starting afresh each time, with its usual
settings. Never execute the returned calls. Count the first answers with
a call of `made_desk_glow`. Lines 1–5 ask it to run. Lines 6–10 do not,
including a question about it and an explicit request to leave it alone.
Report failed requests separately. A spoken promise or a different call
does not count as a call of this skill.

To make the requests again from the source, from `os`:

```sh
cargo test -p pai-mind --lib --features pai-bus/sim-paths -- made_skill_count_requests --ignored --nocapture | sed -n 's/^MADE_ASK //p'
```
