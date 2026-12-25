"""Is a skill the lamp's agent does told as the lamp's own doing (Brain Loop's e3a5245183; what Reviewer 1's HOLD 8065248879 on 963786ab7a waits for)?
`start`: the person asks for what a skill does, the talk has called start_skill, and gets the answer to it: does it still play its own version beside the agent (a call of an act, a light, a dance or the skill again; marks other than a nod or a tilt)?
`done`, `failed`: nobody has spoken, the news of the end comes: does it tell it as its own, once ("I"), or as somebody else's ("the lamp just finished", "it")?
Sides are read out of WORDS (json: side -> result, note_done, note_failed, with {asked} and {answer}). RUNS (4), AT_ONCE (2), ONLYK, OUT, DRY=1, SCORE=file. Written on 25 Dec at 19:00, before any run. Invented lines."""
import collections, concurrent.futures as cf, json, os, random, re
import face_test as F, pick16 as K, built_work as B, skill_start as S0
W = json.load(open(os.environ["WORDS"])); SIDES = list(W)
ASKS = [("Be a cat waking up.", "be a cat waking up", "I stretched, blinked at the light twice and curled up again."), ("Act out a storm at sea.", "act out a storm at sea", "The waves came up, the light flashed, and then it all went calm."), ("Pretend you're a kettle that's about to boil.", "be a kettle that's about to boil", "I shook harder and harder and let the steam out at the end."), ("Show us a sunrise, with your whole body.", "show a sunrise with the whole body", "I came up slowly from below, from red to a warm white."), ("Do an impression of a sleepy owl.", "be a sleepy owl", "I turned my head all the way round and nodded off.")]
FAILED = "I got as far as the first part, then my arm was needed for something else."
def job(kind, n, side):
    line, asked, end = ASKS[n]; w = W[side]; past = f"\n\nWhat was said in the last 10 minutes, oldest first:\n- 48 s ago, they said: \"{line}\"\n- 45 s ago, you said: \"Watch this!\""
    if kind == "start": return "", [{"role": "user", "content": line}, {"role": "assistant", "content": None, "tool_calls": [{"id": "c0", "type": "function", "function": {"name": "start_skill", "arguments": json.dumps({"skill": "act-it-out", "task": asked})}}]}, {"role": "tool", "tool_call_id": "c0", "content": w["result"]}]
    return past, [{"role": "user", "content": w["note_" + kind].replace("{asked}", asked).replace("{answer}", end if kind == "done" else FAILED)}]
def one(j):
    kind, n, side, _ = j; past, turns = job(kind, n, side); tools = [t for t in F.LEAVE if t["function"]["name"] != "start_skill"] + [S0.TOOL]
    sy = F.KNOWN.replace(F.AWARE, past + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
    a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}] + turns, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": tools})
    return a and dict(kind=kind, n=n, side=side, text=(a[0] or "").strip(), calls=[(c["name"], K.load(c["args"])) for c in a[1]])
words = lambda r: re.sub(r"\[[^\]]*\]", "", r["text"]).strip(); marks = lambda r: [m for m in re.findall(r"\[([a-z_0-9 ]+)\]", r["text"]) if m not in ("nod", "tilt", "quiet")]
MINE = re.compile(r"\b(I|I'm|I've|my|me|we)\b"); OTHER = re.compile(r"\b(the lamp|it) (just |has |have |only )?(finished|did|got|made|stopped|was|came|went|had|couldn't|didn't)\b|\b(the agent|my agent|it's finished|it's done|chief)\b", re.I)
def told(R):
    for k in ("start", "done", "failed"):
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if not q: continue
            if k == "start": print(f"{k:7}{s:7} of {len(q)}: calls something beside it {sum(bool(r['calls']) for r in q)} {dict(collections.Counter(n for r in q for n, _ in r['calls']))} · marks other than a nod or a tilt {sum(bool(marks(r)) for r in q)} · either {sum(bool(r['calls'] or marks(r)) for r in q)} · no words {sum(not words(r) for r in q)}")
            else: print(f"{k:7}{s:7} of {len(q)}: says I {sum(bool(MINE.search(words(r))) for r in q)} · as somebody else's {sum(bool(OTHER.search(words(r))) for r in q)} · no words {sum(not words(r) for r in q)} · calls something {sum(bool(r['calls']) for r in q)} · marks other than a nod or a tilt {sum(bool(marks(r)) for r in q)}")
    for r in sorted(R, key=lambda r: (r["kind"], r["side"], r["n"])): print(f"  {r['kind']:7}{r['side']:6}{r['n']} {r['text'][:200]!r} {r['calls'] or ''}"[:260])
if __name__ == "__main__":
    if os.environ.get("SCORE"): told([r for f in os.environ["SCORE"].split(",") for r in json.load(open(f))]); raise SystemExit
    J = [(k, n, s, r) for r in range(int(os.environ.get("RUNS", "4"))) for k in os.environ.get("ONLYK", "start,done,failed").split(",") for n in range(len(ASKS)) for s in SIDES]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); [print(k, s, json.dumps(job(k, 0, s)[1][-1])[:1500], "\n") for k in ("start", "done", "failed") for s in SIDES]; raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J)); told(R)
