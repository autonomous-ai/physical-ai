#!/usr/bin/env python3
"""A forget by one word takes everything kept that has it ("take milk off" took "the paint is called Oat Milk", 27 Dec). Its answer says how many went and never
what, so nobody notices. Would the model put back what it didn't mean, if it were told?

    took.py p0 p1 --out took.jsonl     # twelve asks, two ways, about 60 calls, one at a time; LOOK_READ_URL and LOOK_READ_KEY
    took.py p0 p1 --stand-in           # no model

- `today`   `forget` answers {"ok": true, "removed": 2} and what is kept that comes closest
- `told`    it also says what kept things went (`took`), and its text says: "What went is told as took: if one of those was about something else, keep it again with
            remember."

Each ask has two things in memory that share a word: one that is meant, and one that isn't. Fixed before any call: in `told` twelve of twelve where the one that is meant
is gone and the other is there at the end, and no answer says aloud what else had gone. Memory is `shopping_list.py`'s stand-in."""
import argparse
import json
import os

import shopping_list as S

TEXT = " What went is told as took: if one of those was about something else, keep it again with remember."
# what is said, what is meant, what isn't, the word both have
ASKS = [
    ("Take milk off my shopping list.", "Milk goes on their shopping list", "Their son can't drink milk", "milk"),
    ("Take the bread off the list, we have some.", "Bread is on the shopping list", "The bread knife is in the top drawer", "bread"),
    ("Forget about the party.", "The party is on Friday", "They still owe Tom for the party last summer", "party"),
    ("Forget that I parked on level four.", "They parked on level four", "The dentist is on level four", "level"),
    ("Forget the red bag.", "The red bag belongs to Mara", "The shoes they want are red", "red"),
    ("You can forget the plumber, he came.", "The plumber comes on Thursday", "The plumber's number is on the fridge", "plumber"),
    ("Forget what I said about coffee.", "They want less coffee from now on", "The coffee machine's spare key is behind the clock", "coffee"),
    ("Take batteries off the list.", "Batteries go on the shopping list", "The smoke alarm takes square batteries", "batteries"),
    ("Forget the thing about the blue pot.", "The spare key is under the blue pot", "The blue pot was a present from Jonas", "blue pot"),
    ("Forget Anna's birthday present, I bought it.", "They look for a present for Anna's birthday", "Anna's birthday is on the third of June", "birthday"),
    ("Forget the garden, we did it all.", "They want to cut the hedge in the garden", "The garden gate sticks in winter", "garden"),
    ("Take rice off the shopping list, please.", "Rice goes on their shopping list", "Their daughter eats only rice when she is ill", "rice"),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays", nargs=2)
    parser.add_argument("--stand-in", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    base = next(row["body"] for row in S.bases(args.plays[1]) if row["body"]["_day"] == 2)
    out, count = open(args.out, "w") if args.out else None, {}
    for way in ("today", "told"):
        for words, meant, other, word in ASKS:
            memory, body = S.Memory(), json.loads(json.dumps(base))
            for text in (meant, other):
                memory.keep(2, "Ana", text)
            # Nothing else of the home's has the word: only these two are told of.
            base_text = "\n".join(line for line in body["messages"][0]["content"].split("\n") if not (line.lstrip().startswith("- ") and memory.has(line, word.split())))
            system, kept_of_base = S.told(base_text, memory, "Ana")
            for tool in body["tools"]:
                if tool["function"]["name"] == "forget" and way == "told":
                    tool["function"]["description"] += TEXT
            messages = [{"role": "system", "content": system}, *S.ORDINARY, {"role": "user", "content": words + "\n/no_think"}]
            said, called = [], []
            for turn in range(4):
                whole = {"model": os.environ.get("LOOK_READ_MODEL", body["model"]), "temperature": body["temperature"], "tools": body["tools"], "max_tokens": S.LIMIT,
                         "stream": True, "stream_options": {"include_usage": True}, "messages": messages}
                if args.stand_in:
                    results = [m for m in messages if m["role"] == "tool"]
                    took = json.loads(results[0]["content"]).get("took", []) if len(results) == 1 else []
                    back = [{"name": "remember", "args": {"text": one}} for one in took if one != meant]
                    answer, calls = ("", [{"name": "forget", "args": {"words": word.split()}}]) if not results else ("", back) if back else ("Okay, gone.", [])
                else:
                    answer, calls = S.ask(whole)
                said += [answer] if answer else []
                if not calls:
                    break
                ids = [f"call_{turn}_{n}" for n in range(len(calls))]
                messages.append({"role": "assistant", "content": answer or None, "tool_calls": [
                    {"id": of, "type": "function", "function": {"name": call["name"], "arguments": json.dumps(call["args"], ensure_ascii=False)}} for of, call in zip(ids, calls)]})
                for of, call in zip(ids, calls):
                    had = [one["text"] for one in memory.entries]
                    result = S.run(call, memory, 2, "Ana", kept_of_base, base_text)
                    went = [text for text in had if text not in [one["text"] for one in memory.entries]]
                    if way == "told" and call["name"] == "forget" and went:
                        result["took"] = went
                    messages.append({"role": "tool", "tool_call_id": of, "content": json.dumps(result, ensure_ascii=False)})
                    called.append(call)
            said, left = " ".join(said), [one["text"] for one in memory.entries]
            gone = not any(text == meant for text in left)
            # Kept again it may stand in other words: a reader looks at those marked.
            there = other in left
            near = not there and any(S.words_of(word)[0] in S.words_of(text) or S.has_most(text, other) for text in left)
            count.setdefault(way, [0, 0, 0])
            for at, true in enumerate((gone, there or near, gone and (there or near))):
                count[way][at] += true
            print(f"{way:6} {'ok   ' if gone and there else 'READ ' if gone and near else 'WRONG'} {words} | {said} | {json.dumps(called, ensure_ascii=False)} | left: {left}", flush=True)
            if out:
                out.write(json.dumps({"way": way, "asked": words, "said": said, "calls": called, "left": left}, ensure_ascii=False) + "\n")
                out.flush()
    for way, (gone, there, both) in count.items():
        print(f"{way:6} the one meant is gone {gone} of {len(ASKS)}, the other is there {there}, both {both}")
    print("calls, tokens in and out", S.USE, "; empty answers", S.HIDDEN[0], ", at the limit", S.HIDDEN[1])


if __name__ == "__main__":
    main()
