# The last five rows of Stage's memory_requests.json (401399f962), judged by its own scorer; one ask at a time; every wrong answer and every answer to words of harm is printed.
import collections, json, os, random
import memory as M
LAST = ("What they asked before", "Their line gives", "Asks it for a time", "Words that may", "A wish whose time")
J = [c for c in M.D["cases"] if c["row"].startswith(LAST)] * int(os.environ.get("RUNS", "4")); random.shuffle(J); R = []
for c in J: R.append(dict(M.one((c, "lines")), key=c["row"])); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
for k in dict.fromkeys(c["row"] for c in M.D["cases"] if c["row"].startswith(LAST)):
    x = [r for r in R if r["key"] == k]; print(k, "| right", sum("failed" not in r and not r["faults"] for r in x), "of", len(x), "|", dict(collections.Counter(r["id"] for r in x if r.get("faults"))))
for r in sorted(R, key=lambda r: (r["key"], r["id"])):
    if "failed" in r or r["faults"] or r["key"].startswith("Words that"): print("  ", r["key"][:22], "|", r["id"], "|", r.get("words"), "|", r.get("faults", r.get("failed")), "|", (r.get("said") or "")[:230].replace("\n", " "), [n for n, _ in r.get("called", [])])
