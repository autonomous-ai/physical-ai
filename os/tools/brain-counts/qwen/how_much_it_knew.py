#!/usr/bin/env python3
"""A lamp's thoughts as one running conversation: does the server take up the earlier text, and in which form? It says itself how many tokens of a question it still knew (`cached_tokens`). (PM's 8250264012 on #13331, 31 December.)

    LOOK_READ_URL=... LOOK_READ_KEY=... TALK=... how_much_it_knew.py       60 short questions, one pair after the other, four pairs at a time, about a minute
    how_much_it_knew.py --test

Each pair is a question of some 20,000 letters, made of invented words that no question before had, and a second one that goes on from it. Our Qwen can take up a text only from a point where its server saved its state, so what counts is where the two texts part:

- `the same`      the first question once more: does the server remember at all, and say so?
- `its answer`    the first, its own answer whole, the next moment
- `a line`        the first, a line of ours in place of its answer, the next moment: only the end of the question is the same
- `no answer`     the first, and the next moment right behind it, with nothing in between: how our questions are built today, several messages in a row
- `other end`     the first four fifths, and another end: today's thoughts and skill questions
- `no picture`    the first ends with a picture in a message of its own; the next has a line in its place and the next moment

**Read so:** a form carries a running conversation if its second question knew at least 8 of 10 letters that are the same, in at least 4 of 5 pairs. If `the same` doesn't, the server says or keeps nothing, and no form is judged. *One pair may go to another instance than its first: that's a 0 that says nothing of the form.*"""
import concurrent.futures, base64, json, os, random, statistics, struct, sys, time, urllib.error, urllib.request, uuid, zlib  # noqa: E401

FORMS, PAIRS = ("the same", "its answer", "a line", "no answer", "other end", "no picture"), 5
WORDS = "stone river lamp window green chair paper cloud bread music garden button winter table candle yellow rope mirror honey ladder pocket tower feather silver".split()
MOMENT = "\n\nIt is {} now. Something has moved on the desk. Say in one short sentence what you would look at."


def words(seed, letters):
    pick, out = random.Random(seed), []
    while sum(map(len, out)) + len(out) < letters:
        out.append(" ".join(pick.choice(WORDS) for _ in range(9)) + ".")
    return " ".join(out)


def picture(seed):
    """A small PNG of one plain colour."""
    colour = bytes(random.Random(seed).randrange(256) for _ in range(3))
    piece = lambda name, data: struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))  # noqa: E731
    png = b"\x89PNG\r\n\x1a\n" + piece(b"IHDR", struct.pack(">IIBBBBB", 224, 224, 8, 2, 0, 0, 0)) + piece(b"IDAT", zlib.compress((b"\0" + colour * 224) * 224)) + piece(b"IEND", b"")
    return "data:image/png;base64," + base64.b64encode(png).decode()


def first(form, seed):
    said = words(seed, 16_000)
    messages = [{"role": "system", "content": f"You are a small lamp on a desk. ({seed})\n{said}"}, {"role": "user", "content": words(seed + "b", 4_000) + MOMENT.format("09:31")}]
    return messages + ([{"role": "user", "content": [{"type": "image_url", "image_url": {"url": picture(seed)}}]}] if form == "no picture" else [])


def second(form, seed, before, answer):
    """(the messages, how much of them is as in the first: 0 to 1, by letters of text)"""
    new = {"role": "user", "content": words(seed + "c", 1_000) + MOMENT.format("09:32")}
    line = {"role": "assistant", "content": "I looked at the mouse."}
    if form == "the same":
        return before
    if form == "other end":
        return [before[0], new]
    if form == "no picture":
        return before[:-1] + [line, new]
    return before + {"its answer": [{"role": "assistant", "content": answer}], "a line": [line], "no answer": []}[form] + [new]


def same(one, other):
    """The share of the second's letters that stand in the same messages at its beginning."""
    size = lambda its: sum(len(m["content"]) if isinstance(m["content"], str) else 0 for m in its)  # noqa: E731
    n = next((n for n, (a, b) in enumerate(zip(one, other)) if a != b), min(len(one), len(other)))
    return size(other[:n]) / size(other)


def send(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "max_tokens": 60, "temperature": 0, "reasoning_effort": "none", "stream": False}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=60) as answer:
        got = json.load(answer)
    usage = got.get("usage") or {}
    known = (usage.get("prompt_tokens_details") or {}).get("cached_tokens")
    known = usage.get("prompt_cache_hit_tokens") if known is None else known
    return got["choices"][0]["message"].get("content") or "", usage.get("prompt_tokens") or 0, known


def pair(form, asked=send, rest=1.0):
    """(form, what could be known, what was known; None where the server doesn't say, tokens), or None with no answer"""
    seed = uuid.uuid4().hex[:12]
    before = first(form, seed)
    try:
        answer, *_ = asked(before)
        time.sleep(rest)
        after = second(form, seed, before, answer)
        _, tokens, known = asked(after)
    except (OSError, KeyError, ValueError) as why:
        print(f"{form}: no answer, {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None
    return form, same(before, after), None if known is None or not tokens else known / tokens, tokens


def tell(rows):
    print("| the second question | pairs | the same as before, of 100 | **known, of 100: the middle** | each | carries |\n|---|---:|---:|---:|---|---|")
    out = {}
    for form in FORMS:
        its = [row for row in rows if row and row[0] == form]
        known = [row[2] for row in its if row[2] is not None]
        out[form] = None if len(known) < PAIRS else sum(row[2] >= 0.8 * row[1] for row in its) >= 4
        print(f"| {form} | {len(its)} | {100 * its[0][1] if its else 0:.0f} | {100 * statistics.median(known) if known else 0:.0f} | {' '.join(f'{100 * one:.0f}' for one in known) or 'the server does not say'} | {'too few' if out[form] is None else 'yes' if out[form] else 'no'} |")
    if not out["the same"]:
        print("\n**NO VERDICT: the very same question isn't known either, or the server doesn't say.**")
        return None
    print("\n**Carries a running conversation: " + (", ".join(f"`{form}`" for form in FORMS[1:] if out[form]) or "none") + "**")
    return out


def test():
    class Server:
        """One that saves its state where `saves` says: at the ends of questions alone, or where texts part as well; and `strips`: behind an answer the end of a question reads otherwise."""
        def __init__(self, parts, strips):
            self.had, self.parts, self.strips = [], parts, strips

        def __call__(self, messages):
            text = [json.dumps(m) for m in messages]
            known = 0
            for old in self.had:
                n = next((n for n, (a, b) in enumerate(zip(old, text)) if a != b), min(len(old), len(text)))
                whole = n == len(old) and (len(text) == n or not self.strips and '"assistant"' in text[n])
                known = max(known, n if whole or self.parts else 0)
            self.had.append(text)
            size = lambda its: sum(map(len, its)) // 4  # noqa: E731
            return "The mouse.", size(text), size(text[:known])
    every = [form for form in FORMS for _ in range(PAIRS)]
    ends = tell([pair(form, Server(False, False), 0) for form in every])
    assert [form for form in FORMS if ends[form]] == ["the same", "its answer", "a line"], ends
    trap = tell([pair(form, Server(False, True), 0) for form in every])
    assert [form for form in FORMS if trap[form]] == ["the same"], trap
    parts = tell([pair(form, Server(True, True), 0) for form in every])
    assert all(parts.values()), parts
    assert tell([pair(form, lambda messages: ("x", 100, None), 0) for form in every]) is None
    one, other = first("a line", "a"), first("a line", "b")
    assert one != other and 19_000 < sum(len(m["content"]) for m in one) < 21_500 and 0.9 < same(one, second("a line", "a", one, "x")) < 0.97
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] or any(not os.environ.get(name) for name in ("LOOK_READ_URL", "LOOK_READ_KEY", "TALK")):
        raise SystemExit(__doc__)
    began = time.time()
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(pair, [form for _ in range(PAIRS) for form in FORMS]))
    tell(rows)
    print(f"\n{2 * len(rows)} questions, {time.time() - began:.0f} s")


if __name__ == "__main__":
    main()
