#!/usr/bin/env python3
"""How soon the first piece of an answer comes, from where this runs (#12964, 26 Dec: 1.31 s on a lamp, 0.6 s from a Mac).

    python3 first.py --url URL --key-file FILE [--times 10] [--every 5]

URL is the chat's whole address (.../chat/completions), FILE holds the key alone. Neither is printed. It sends
request.json beside it: a made-up line of a virtual lamp, 41 KB, nobody's words. One at a time, over one kept
connection, as the lamp asks. Python alone, nothing is written.

With --kb N the ask is made N KB long with made-up lines of what was said, by turns in the part that stays the same from
one ask to the next (`same`) and new in each ask (`new`): the service knows the first from before and reads the second.

A row per call, in ms from the ask: `sent` the last byte handed to the network, `head` the answer's headers,
`first` its first piece, `end` its end; `cached` is how many tokens the service had from before."""
import argparse, http.client, json, os, random, re, statistics, sys, time, urllib.parse

MOMENT = "\n\nThe moment, from the lamp"

def lines(size, seed):
    """Made-up lines, `size` characters of them; another seed gives others."""
    r = random.Random(seed); out = ""
    things = "cup lamp window book chair plant table door pen bowl clock shelf coat bag box".split()
    looks = "green old small round heavy blue wooden broken clean tall empty red warm".split()
    while len(out) < size:
        out += f"\n- {r.randrange(24):02}:{r.randrange(60):02} voice {r.randrange(1, 5)}: the {r.choice(looks)} {r.choice(things)} stands by the {r.choice(looks)} {r.choice(things)}, number {r.randrange(10000)}."
    return out[:size]

def main():
    a = argparse.ArgumentParser()
    a.add_argument("--url", required=True); a.add_argument("--key-file", required=True)
    a.add_argument("--times", type=int, default=10); a.add_argument("--every", type=float, default=5)
    a.add_argument("--kb", type=int, default=0)
    a = a.parse_args()
    key = open(a.key_file).read().strip()
    ask = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "request.json")))
    to = urllib.parse.urlsplit(a.url); line = None; rows = []; start = int(time.time()) % 100000
    print("way\tKB\tconnect\tsent\thead\tfirst\tend\tcached\tload")
    for n in range(a.times):
        # The moment is new each time, as on a lamp.
        ask["messages"][0]["content"] = re.sub(r'"at_ms":\d+', f'"at_ms":{start + n * 41237}', ask["messages"][0]["content"], count=1)
        plain, way = ask["messages"][0]["content"], "-"
        if a.kb:
            way = "same" if n % 2 == 0 else "new"
            more = lines(a.kb * 1000 - len(json.dumps(ask)) - 1000, 0 if way == "same" else start + n)
            before, after = plain.split(MOMENT, 1)
            ask["messages"][0]["content"] = before + more + MOMENT + after if way == "same" else before + MOMENT + after + more
        body = json.dumps(ask).encode(); ask["messages"][0]["content"] = plain; t = time.monotonic(); ms = lambda: round((time.monotonic() - t) * 1000)
        connect = 0
        try:
            if line is None:
                line = http.client.HTTPSConnection(to.netloc, timeout=30); line.connect(); connect = ms(); t = time.monotonic()
            line.request("POST", to.path, body, {"content-type": "application/json", "authorization": "Bearer " + key, "user-agent": "curl/8"})
            sent = ms(); got = line.getresponse(); head = ms(); first = cached = None
            for piece in got:
                if not piece.startswith(b"data: {"): continue
                piece = json.loads(piece[6:]); cached = (piece.get("usage") or {}).get("prompt_cache_hit_tokens", cached)
                for choice in piece.get("choices") or []:
                    if first is None and ((choice.get("delta") or {}).get("content") or (choice.get("delta") or {}).get("tool_calls")): first = ms()
            if got.status != 200 or first is None: print(f"no answer (status {got.status})"); line = None; continue
        except (OSError, http.client.HTTPException, ValueError) as why:
            print("failed:", type(why).__name__); line = None; continue
        rows.append((connect, sent, head, first, ms(), cached)); print(way, len(body) // 1000, *rows[-1], round(os.getloadavg()[0], 1), sep="\t", flush=True)
        time.sleep(a.every)
    if rows: print("middle of", len(rows), "first:", statistics.median(r[3] for r in rows), "ms; head:", statistics.median(r[2] for r in rows), "ms")
    return 0 if rows else 1

if __name__ == "__main__": sys.exit(main())
