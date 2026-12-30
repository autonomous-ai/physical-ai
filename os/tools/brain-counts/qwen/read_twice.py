#!/usr/bin/env python3
"""Does the thinking's service read a long page anew each time, and what does that cost? By the lamp's journal a thought reads some 10,900 tokens and none of them "known from before" (prints 4097 and 4101).

    KEY=… [URL=…] [MODEL=…] python3 -B read_twice.py
    python3 -B read_twice.py --test

Twenty rounds of three, one after the other, no picture, all of it made up here: a *short* page; a *long* one of a thought's length that was never sent before, its first line is another each time; and that same long one *again* at once, only its last line another, as a thought has it. One word is asked back. The time is from the asking to the first letter; the tokens are the service's own count.
**Read, set before the run,** by the middle of the twenty pairs:
- *reading costs*: the long one 0.5 s and more behind the short one
- *it keeps what it has read*: the same one again 0.4 s and more before the first time, or half of its tokens told as known. Then a page whose beginning stays is read quickly, and the lamp's thoughts lose that somewhere
- *it doesn't*: under 0.1 s, and none told as known
- else *between*. Fewer than fifteen whole rounds: no verdict"""
import http.client, json, os, pathlib, random, re, sys, time, urllib.error, urllib.request  # noqa: E401

OS = pathlib.Path(__file__).resolve().parents[3]
ROUNDS, ENOUGH = 20, 15
LONG = 36_000
WHO = "a lamp|a cup|the cat|a neighbour|the window|a chair|the kettle|a book|the door|a plant".split("|")
DOES = "stands by|looks at|waits for|leans on|belongs to|is as old as|was moved nearer to|hides behind|is lighter than|is seldom without".split("|")
QUESTION = "Is there a cup in this list? Answer with one word: yes or no."


def page(dice, letters):
    out = [f"List number {dice.randrange(10**9)}, made up."]
    size = 0
    while size < letters:
        out.append(f"{len(out)}. {dice.choice(WHO)} {dice.choice(DOES)} {dice.choice(WHO)}, {dice.randrange(1_000)} times.")
        size += len(out[-1]) + 1
    return "\n".join(out)


def call(system, words, *, yes_or_no=False):
    """(ms to the first letter, tokens read, of them known)"""
    model, base = next(line.split()[1:3] for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    body = {"model": os.environ.get("MODEL") or model, "stream": True, "stream_options": {"include_usage": True}, "reasoning_effort": "none", "temperature": 0, "max_tokens": 5, "messages": [{"role": "system", "content": system}, {"role": "user", "content": words}]}
    request = urllib.request.Request((os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began, first, usage = time.monotonic(), None, {}
    answer = ""
    with urllib.request.urlopen(request, timeout=60) as response:
        for line in response:
            if not line.startswith(b"data:") or line[5:].strip() == b"[DONE]":
                continue
            chunk = json.loads(line[5:])
            delta = ((chunk.get("choices") or [{}])[0]).get("delta") or {}
            if yes_or_no:
                if delta.get("refusal") or any(c.get("finish_reason") == "content_filter" for c in chunk.get("choices") or []):
                    raise ValueError("refused")
                answer += delta.get("content") or ""
            if first is None and delta.get("content") and (not yes_or_no or delta["content"].strip()):
                first = (time.monotonic() - began) * 1000
            usage = chunk.get("usage") or usage
    if first is None:
        raise ValueError("no word of it came")
    if yes_or_no:
        # A word can span chunks. Read to the end for refusals and usage.
        word = re.search(r"\w+", answer)
        if not word or word[0].casefold() not in ("yes", "no"):
            raise ValueError("expected yes or no as the first word")
    return first, usage.get("prompt_tokens"), (usage.get("prompt_tokens_details") or {}).get("cached_tokens", usage.get("prompt_cache_hit_tokens"))


def middle(some):
    some = sorted(one for one in some if one is not None)
    return some[len(some) // 2] if some else None


def run(ask=call, rounds=ROUNDS, dice=None):
    dice = dice or random.Random()
    ask("You answer briefly.", "Good morning! One word, please.")     # one ordinary exchange first
    out, late = [], 0
    for _ in range(rounds):
        short, long = page(dice, 900), page(dice, LONG)
        try:
            out.append([ask(short, QUESTION), ask(long, QUESTION), ask(long, "Once more: " + QUESTION)])
            late = 0
        except (OSError, ValueError, KeyError, http.client.HTTPException) as why:
            late += 1
            print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
            if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                print("ended")
                break
            time.sleep(5)
    return tell(out)


def tell(found):
    print("| the page | rounds | tokens read | known from before | first letter, ms | from … to |\n|---|---:|---:|---:|---:|---|")
    for n, name in enumerate(("short", "long, never sent before", "the same again, its last line another")):
        its = [one[n] for one in found]
        if its:
            known = middle([one[2] for one in its])
            print(f"| {name} | {len(its)} | {middle([one[1] for one in its])} | {'not told' if known is None else known} | {middle([one[0] for one in its]):.0f} | {min(one[0] for one in its):.0f} to {max(one[0] for one in its):.0f} |")
    if len(found) < ENOUGH:
        print(f"\n- **{len(found)} whole rounds: no verdict**")
        return None
    reads = middle([long[0] - short[0] for short, long, _ in found])
    saves = middle([long[0] - again[0] for _, long, again in found])
    share = middle([again[2] / again[1] if again[2] is not None and again[1] else None for *_, again in found])
    tokens = middle([long[1] - short[1] if long[1] and short[1] else None for short, long, _ in found])
    keeps = "it keeps what it has read" if saves >= 400 or (share or 0) >= 0.5 else "it doesn't keep it" if saves < 100 and not share else "between"
    print(f"\n- the long one comes {reads:.0f} ms behind the short one" + (f", {1000 * reads / tokens:.0f} ms for each 1,000 tokens" if tokens else "") + f": **reading costs: {'yes' if reads >= 500 else 'no'}**\n- the same again {saves:.0f} ms sooner: **{keeps}**")
    return reads >= 500, keeps


def test():
    def service(a_token, keeps, tells=True):
        had, dice = set(), random.Random(3)

        def ask(system, words):
            tokens = len(system) // 4
            known = tokens if keeps and system in had else 0
            had.add(system)
            return 600 + a_token * (tokens - known) + dice.randrange(60), tokens, known if tells else None
        return ask
    assert run(service(0.1, True)) == (True, "it keeps what it has read")
    assert run(service(0.1, False)) == (True, "it doesn't keep it")
    assert run(service(0.1, True, tells=False)) == (True, "it keeps what it has read") and run(service(0.001, False, tells=False)) == (False, "it doesn't keep it")

    def fails(system, words):
        if system == "You answer briefly.":
            return 1, 1, 0
        raise OSError("gone")
    assert run(fails, rounds=3) is None
    one, other = page(random.Random(1), LONG), page(random.Random(2), LONG)
    assert one.split("\n")[0] != other.split("\n")[0] and LONG <= len(one) < LONG + 200
    print("\ntest: green")


if __name__ == "__main__":
    # The pause between two tries is for a real service.
    if "--test" in sys.argv:
        time.sleep = lambda _: None
        test()
    else:
        run()
