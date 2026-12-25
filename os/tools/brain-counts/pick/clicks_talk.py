"""The clicks of clicks.py, once the judge has taken them: does the talk itself (deepseek-flash) leave them when it is told of the sound and may stay quiet?
Sides: `today`; `sound` (held.rs's words on the sound, after who said the line); `quiet` (that, and SAY). Kinds as in clicks.py; for all but the clicks `[quiet]` alone is a loss.
RUNS (1), FROM, SHOW, AT_ONCE (1), OUT, DRY=1. Written on 25 Dec at 19:24, before any run. Invented lines."""
import concurrent.futures as cf, json, os, random, re
from clicks import KINDS, scene
from how_it_came import SEEN
SAY = " A click, a knock or a creak in the room can be read as a word too. If that is all it was, nobody spoke: write only [quiet]."
SIDES = os.environ.get("SHOW", "today,sound,quiet").split(",")
words = lambda r: re.sub(r"\[[^\]]*\]", "", r["text"]).strip()
def told(R):
    for k in KINDS:
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if q: print(f"{k:10}{s:7} left alone {sum(not words(r) and not r['calls'] for r in q):2} of {len(q)}", "|", sorted({r["line"] for r in q if (not words(r) and not r["calls"]) != (k == "click")}))
if __name__ == "__main__":
    f = int(os.environ.get("FROM", "0")); J = [(k, n, g, s, r) for r in range(f, f + int(os.environ.get("RUNS", "1"))) for k, (m, gaps) in KINDS.items() for n in range(m) for g in gaps for s in SIDES]; random.shuffle(J)
    def parts(j):
        text, line = scene(j[0], j[1], j[2], "sound", j[4]); past = [l.replace("somebody said", "they said") for l in text.split("\n") if l.startswith("- ")]; sound = text.split("\n")[-1]
        return "\n\nWhat was said in the last 10 minutes, oldest first:\n" + "\n".join(past), line, {"today": "", "sound": "\n\n" + sound, "quiet": "\n\n" + sound + SAY}[j[3]]
    if os.environ.get("DRY"): print(len(J)); print(*parts(("click", 1, 30, "quiet", 0)), sep="\n=>"); raise SystemExit
    import face_test as F, pick16 as K, built_work as B
    def one(j):
        past, line, sound = parts(j); sy = F.KNOWN.replace(B.SAW, SEEN + sound).replace(F.AWARE, past + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
        a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": F.LEAVE})
        return a and dict(kind=j[0], n=j[1], gap=j[2], side=j[3], line=line, text=(a[0] or "").strip(), calls=[(c["name"], K.load(c["args"])) for c in a[1]])
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J)); told(R)
    for r in [r for r in R if r["kind"] == "click"][:8]: print("  ", r["side"], r["line"], "->", r["text"][:110].replace("\n", " "))
