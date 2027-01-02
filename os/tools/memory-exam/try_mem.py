"""Made-up lines only: does the unchanged memory live through three days, and find what was said and noted?"""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mem
run = tempfile.mkdtemp(prefix="xm", dir="/private/tmp")
D = 86400000; day1 = 1798450000000
m = mem.Memory(os.path.join(run, "d"), run, day1)
try:
    for at, heard, said in ((day1, "I keep my spare key under the blue pot", "Got it."), (day1 + D, "my sister Hanna plays the violin", "Lovely.")):
        m.at(at); print("append", m.remember({"op": "append", "at_unix_ms": at, "heard": heard, "said": said}))
    print("keep", m.remember({"op": "remember", "at_unix_ms": day1 + D, "text": "the kettle is red"}))
    m.at(day1 + 5000); print("note", m.note({"id": "a-1", "cause": "s-1", "what": "a green cup stood by the lamp"}))
    m.at(day1 + 2 * D); print("note", m.note({"id": "a-2", "cause": "s-2", "what": "somebody waved"}))
    got = m.find("where is the spare key?", None, day1 + 2 * D + 1000); raw = got.pop("raw", None)
    print(json.dumps(got, indent=1)); print("raw entries", len((raw or {}).get("entries", [])))
finally:
    m.end()
print(open(os.path.join(run, "memory.log")).read()[-1500:])
