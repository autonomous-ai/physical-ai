#!/usr/bin/env python3
"""Can a picture request prime the text prefix? #13196, 8216419115.

PM only: python3 -B picture_first.py --run (same settings as read_twice).
Offline: python3 -B picture_first.py --test

One greeting, then two independent triples. Send a synthetic page with one
image, then twice with text only. Vary only the last question within each
triple. No concurrent calls. First content time is not a cache measurement.
"""
import argparse
import base64
import http.client
import random
import struct
import time
import zlib
from functools import partial

from read_twice import LONG, QUESTION, call, page


def tile(rgb):
    """A 224 px RGB test tile, unrelated to anything from a lamp."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", 224, 224, 8, 2, 0, 0, 0)
    pixels = (b"\x00" + rgb * 224) * 224
    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
           + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b""))
    return "data:image/png;base64," + base64.b64encode(png).decode("ascii")


def run(ask, sleep=time.sleep, now=time.monotonic):
    ask("You answer briefly.", "Good morning! Is a cup a container? Answer yes or no.")
    results = []
    last = None
    for group, color in (("A", b"\x32\x71\xa3"), ("B", b"\xd7\xaa\x31")):
        system = group + ". " + page(random.SystemRandom(), LONG)
        image = [{"type": "text", "text": "1. " + QUESTION},
                 {"type": "image_url", "image_url": {"url": tile(color)}}]
        for name, user in (("picture", image), ("text 1", "2. " + QUESTION), ("text 2", "3. " + QUESTION)):
            if last is not None:
                sleep(max(0, 4 - (now() - last)))
            start = now()
            ms, total, cached = ask(system, user)
            gap = None if last is None else start - last
            results.append((group, name, gap, ms, total, cached))
            last = start
    return results


def tell(results):
    print("| page | request | start gap s | first text ms | input tokens | cached tokens |")
    print("|---|---|---:|---:|---:|---:|")
    for group, name, gap, ms, total, cached in results:
        elapsed = "-" if gap is None else f"{gap:.2f}"
        print("", group, name, elapsed, round(ms), total if total else "unknown",
              cached if cached is not None else "unknown", "", sep=" | ")
    print("Time alone cannot show reuse. Routing and eviction can change between requests.")


def test():
    import contextlib
    import io
    import json
    from unittest.mock import patch

    clock = 0
    sent = []

    def delay(seconds):
        nonlocal clock
        clock += seconds

    def service(request, timeout):
        body = json.loads(request.data)
        assert body["max_tokens"] == 5 and body["stream_options"]["include_usage"]
        sent.append(body["messages"])
        usage = {"prompt_tokens": 11046}
        if len(sent) % 3 == 0:
            usage["prompt_tokens_details"] = {"cached_tokens": 0}
        if len(sent) % 3 == 1:
            usage["prompt_cache_hit_tokens"] = 11008
        delay(5 if len(sent) == 3 else 1)
        return io.BytesIO(b'data: {"choices":[{"delta":{"content":"Yes, there is."}}]}\n'
                          + b'data: ' + json.dumps({"usage": usage}).encode() + b'\n')

    with patch.dict("os.environ", KEY="fixture", URL="https://example.invalid"), \
            patch("urllib.request.urlopen", side_effect=service):
        rows = run(partial(call, yes_or_no=True), delay, lambda: clock)
    assert len(sent) == 7 and [r[2] for r in rows] == [None, 4, 5, 4, 4, 4]
    assert [r[-1] for r in rows] == [None, 0, 11008] * 2
    assert sent[1][0] != sent[4][0]
    for i in (1, 4):
        assert sent[i][0] == sent[i+1][0] == sent[i+2][0]
        pic, one, two = [s[1]["content"] for s in sent[i:i+3]]
        assert pic[0]["text"][3:] == one[3:] == two[3:] and one != two
        assert pic[1]["image_url"]["url"].startswith("data:image/png;base64,iVBOR")
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(rows)
    assert "unknown" in out.getvalue() and " | 0 |" in out.getvalue()
    assert QUESTION not in out.getvalue() and "base64" not in out.getvalue()
    print("Picture first fixture passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--test", action="store_true")
    mode.add_argument("--run", action="store_true")
    if parser.parse_args().test:
        test()
    else:
        try:
            tell(run(partial(call, yes_or_no=True)))
        except (OSError, ValueError, KeyError, http.client.HTTPException) as error:
            raise SystemExit(f"Stopped at {type(error).__name__}. No verdict.") from None
