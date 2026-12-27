#!/usr/bin/env python3
"""on_the_way.py (Builder 4, 27 Dec). A question of 65,000 bytes has its headers 0.38 s later than one of 800, however much of it the service knew from
before (the mind's journal, 12:57 to 15:51). Is that the way there, or the model's reading?
The same one-word question four ways, in turn, over one kept connection as the mind keeps one:
small   as it is.                            blank   with 65,000 bytes of blanks between two fields of its JSON: bytes, and no token more.
short   with 32,000 bytes of blanks.         words   with 65,000 bytes of words in front, the same each time: bytes and tokens.
blank as late as words: the way there. blank as soon as small: the reading. Printed: the time to the headers, middle and nine in ten.
HTTP/1.1, where the mind has HTTP/2: what comes of its window isn't seen here.
The first call may take 60 s, every later one 20 s. A refusal or two late in a row end it. URL, KEY, MODEL, TIMES (8). Without URL only the sizes are shown."""
import http.client, json, os, statistics, sys, time, urllib.parse
E = os.environ; TIMES = int(E.get("TIMES", 8))
ASK = "Somebody says to a small lamp: \"Could you turn your light down a bit?\" Is that said to the lamp? Answer with one word: yes or no."
WORDS = ("The lamp stands on a desk beside a window, and it is a quiet afternoon. " * 1000)[:65000]
def body(way):
    text = json.dumps({"model": E.get("MODEL", "m"), "max_tokens": 100, "temperature": 0, "reasoning_effort": "none", "stream": True, "stream_options": {"include_usage": True},
                       "messages": ([{"role": "system", "content": WORDS}] if way == "words" else []) + [{"role": "user", "content": ASK}]})
    return ("{" + " " * {"blank": 65000, "short": 32000}.get(way, 0) + text[1:]).encode()
WAYS = ["small", "blank", "short", "words"]
for way in WAYS: json.loads(body(way)); print(way, len(body(way)), "bytes")
if not E.get("URL"): sys.exit()
u = urllib.parse.urlsplit(E["URL"]); C = (http.client.HTTPSConnection if u.scheme == "https" else http.client.HTTPConnection)(u.netloc, timeout=60)
used = {"calls": 0, "in": 0, "known": 0, "out": 0}; T = {w: [] for w in WAYS}; S = {w: [] for w in WAYS}; late = 0
for n in range(TIMES + 1):
    for way in WAYS:
        data = body(way); began = time.monotonic(); used["calls"] += 1
        try:
            C.request("POST", u.path, data, {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
            sent = time.monotonic() - began; r = C.getresponse(); heads = time.monotonic() - began; told = r.read().decode()
        except Exception as why:
            late += 1; C.close(); C.timeout = 20; print("late or broken:", type(why).__name__)
            if late == 2: print("two in a row", used); sys.exit(3)
            time.sleep(60); continue
        if r.status != 200: print("refused:", r.status, used); sys.exit(3)
        late = 0; C.timeout = 20; C.sock and C.sock.settimeout(20)
        for row in told.splitlines():
            if row.startswith("data:") and "[DONE]" not in row and (g := json.loads(row[5:]).get("usage")):
                used["in"] += g.get("prompt_tokens", 0); used["out"] += g.get("completion_tokens", 0); used["known"] += (g.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
        if n: T[way].append(heads); S[way].append(sent)  # the first round opens the connection and lets the words be known
for way in WAYS:
    if T[way]: t = sorted(T[way]); print(f"ROW | {way} | {len(body(way))} bytes | headers, middle {statistics.median(t):.3f} s, nine in ten {t[int(len(t) * .9)]:.3f} | handed to the system after {statistics.median(S[way]):.3f} | n {len(t)}")
print("used", used)
