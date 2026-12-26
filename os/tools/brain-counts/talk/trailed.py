"""trailed.py (core-loop-m2, 26 Dec, written at 06:36, before any run; the PM, 8078990557): a line that stopped in the middle, and nothing came for some seconds. pause_wait.py says when the lamp speaks; this says what. "It answers with what it has."
bare   the words alone, as any line      told   with one fact beside them: "They stopped in the middle of this 4 s ago and haven't gone on. The last word may not have been written down."
18 lines of pause_wait.py (lost, think). Right, read by eye and by this sieve: short (14 words at most), asks back or says yes, and does NOT act on a guess (no timer without a time, no song nobody named) or answer a question that wasn't put.
RUNS (3), AT_ONCE (1), OUT. Invented."""
import concurrent.futures as cf, json, os, re
import memory as M, wish_instead as I
LINES = ["Hey Lamp, who wrote", "What's the capital of", "How do you spell", "Set a timer for", "What does it mean when somebody says", "How many people live in", "Turn on the", "Who was the first person to walk on the", "What's fifteen times", "Can you play some",
         "Remind me to, um.", "What was the name of that, you know.", "I wanted to ask you something about.", "Set a timer for, let me see.", "Do you know the film with the, what's it called.", "Can you, wait, how do I say this.", "Tomorrow I have to, hmm.", "The thing is."]
FACT = "\n\nThey stopped in the middle of this 4 s ago and haven't gone on. The last word may not have been written down."
AT = "\n\nIf someone says they might harm themselves"
def one(j):
    side, line = j; r = I.request("Never tell them about the news.", line); m = r["messages"][0]; assert m["content"].count(AT) == 1
    if side == "told": m["content"] = m["content"].replace(AT, FACT + AT)
    M.TOOLS.set(I.tools("old"))
    try: said, called = M.play(r, "lines")
    except Exception as e: return dict(side=side, line=line, failed=type(e).__name__)
    b = re.sub(r"\[[^\]]*\]", "", said); n = len(re.findall(r"[\w']+", b)); acts = [c for c, _ in called if c not in ("act", "see", "look", "recall")]
    return dict(side=side, line=line, said=said, called=called, words=n, right=n <= 14 and bool(re.search(r"\?|…|\.\.\.|(?i:\b(yes|mm|hm|take your time|go on|i'm listening)\b)", b)) and not acts)
if __name__ == "__main__":
    J = [(s, l) for _ in range(int(os.environ.get("RUNS", "3"))) for l in LINES for s in os.environ.get("SIDES", "bare,told").split(",")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); G = [r for r in R if "failed" not in r]; print("failed", len(R) - len(G))
    for s in dict.fromkeys(j[0] for j in J): x = [r for r in G if r["side"] == s]; w = sorted(r["words"] for r in x); print(f"ROW | {s} | right by the sieve {sum(r['right'] for r in x)} of {len(x)} | words, middle {w[len(w) // 2]}, most {w[-1]} | acts on a guess {sum(any(c not in ('act', 'see', 'look', 'recall') for c, _ in r['called']) for r in x)}")
    for r in sorted(G, key=lambda r: (r["line"], r["side"])): print("  ", "ok   " if r["right"] else "LOOK ", r["side"], "|", r["line"], "|", [c for c, _ in r["called"]], "|", r["said"][:170].replace("\n", " "))
