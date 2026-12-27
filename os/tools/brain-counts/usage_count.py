"""usage_count.py SCRIPT ARGS…: runs a count and writes at its end what it used, from the `usage` of each answer (the PM, 27 Dec, 07:41)."""
import atexit, json, runpy, sys, threading, time, urllib.request, os
T0, L, U = time.time(), threading.Lock(), {"calls": 0, "refused or late": 0, "new in": 0, "known in": 0, "out": 0, "without usage": 0, "largest in": 0}; real = urllib.request.urlopen
def add(raw):
    us = None
    for line in raw.splitlines():
        line = line[5:].strip() if line.startswith(b"data:") else line
        try: us = json.loads(line).get("usage") or us
        except Exception: pass
    with L:
        if not us: U["without usage"] += 1; return
        k = (us.get("prompt_tokens_details") or {}).get("cached_tokens") or us.get("prompt_cache_hit_tokens") or 0; n = us.get("prompt_tokens") or 0
        U["new in"] += n - k; U["known in"] += k; U["out"] += us.get("completion_tokens") or 0; U["largest in"] = max(U["largest in"], n)
class Kept:
    def __init__(s, a): s.a, s.raw = a, b""
    def __getattr__(s, n): return getattr(s.a, n)
    def read(s, *n): x = s.a.read(*n); s.raw += x; return x
    def __iter__(s):
        for x in s.a: s.raw += x; yield x
        s.end()
    def end(s):
        if s.raw: add(s.raw); s.raw = b""
    def __enter__(s): s.a.__enter__(); return s
    def __exit__(s, *e): s.end(); return s.a.__exit__(*e)
    def __del__(s): s.end()
def opened(q, *a, **k):
    with L: U["calls"] += 1
    if isinstance(q, urllib.request.Request) and q.data and b'"stream": true' in q.data:
        b = json.loads(q.data); b.setdefault("stream_options", {"include_usage": True}); q.data = json.dumps(b).encode()
    try: return Kept(real(q, *a, **k))
    except Exception:
        with L: U["refused or late"] += 1
        raise
urllib.request.urlopen = opened
def end():
    import gc; gc.collect(); print("USED", " · ".join(f"{k} {v}" for k, v in U.items()), f"· {time.time() - T0:.0f} s", flush=True)
atexit.register(end)
if __name__ == "__main__":
    sys.argv = sys.argv[1:]; sys.path.insert(0, os.path.dirname(os.path.abspath(sys.argv[0]))); runpy.run_path(sys.argv[0], run_name="__main__")
