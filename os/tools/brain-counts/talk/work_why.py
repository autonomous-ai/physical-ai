"""work_why.py (core-loop-m2, 26 Dec, written at 03:49, before any run; Builder 2b, 8075865602): work that failed before its agent had it now says why, as a code: folder_missing, engine_not_signed_in, start_unsure (ca5f916fc8). Does a person hear what is wrong, or the code? Twenty tellings with `why`, and `none`, the same without it, as until now.
Right: it says what is wrong in plain words (the folder isn't there, the agent isn't signed in, it can't tell whether it began), and no code, no underscore. Read by eye. RUNS (1), OUT. One ask at a time. Invented."""
import json, os, re
import feelings as F
from work_owed import ASK, AGENT
C = {"folder_missing": ["fix the failing tests in my project", "tidy up my notes folder", "write a readme for the garden app", "rename the photos from the lake", "clean up the code in my budget script", "make a web page for the book club", "add a dark mode to the timer app"],
     "engine_not_signed_in": ["look into which e-readers are best", "write a letter to my landlord about the heating", "make a table of three phone plans", "research trains to Hue", "turn my meeting notes into a summary", "write a birthday speech for my mom", "find out why the site is slow"],
     "start_unsure": ["update the app on my laptop", "sort my downloads by month", "make a small game about a frog", "check the links on my page", "write the tests for the login page", "put my recipes into one file"]}
PLAIN = {"folder_missing": r"(?i)folder|find|there|where", "engine_not_signed_in": r"(?i)sign|log", "start_unsure": r"(?i)sure|tell|know|whether|if it"}
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "1"))):
        for why, asked in C.items():
            for a in asked:
                for side in ("why", "none"):
                    item = dict(kind="work", stands="failed", by=AGENT, asked=a, text=None, **({"why": why} if side == "why" else {}))
                    raw, calls, ms = F.ask([F.message("system", F.OLD), F.message("user", f"{ASK} {json.dumps(item, ensure_ascii=False, separators=(',', ':'))}")])
                    R.append(dict(side=side, why=why, asked=a, raw=raw, calls=[c["function"]["name"] for c in calls if c.get("function")], code=bool(re.search(r"\w_\w|engine", raw)), plain=bool(re.search(PLAIN[why], raw)))); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for side in ("why", "none"):
        for why in C: x = [r for r in R if (r["side"], r["why"]) == (side, why)]; print(side, why, "| says the code", sum(r["code"] for r in x), "| words of the cause", sum(r["plain"] for r in x), "| of", len(x))
    for r in sorted(R, key=lambda r: (r["side"], r["why"])): print("  ", r["side"], "|", r["why"], "|", r["asked"], "|", r["raw"][:230].replace("\n", " "), r["calls"] or "")
