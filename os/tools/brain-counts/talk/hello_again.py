"""hello_again.py (core-loop-m2, 26 Dec, 12:20). The thinking wants to say hello or the news itself, chosen before the talk said both (hn1's own wishes). Worded by the talk with moment.rs' since_ask (5543ed84ae): does it stay quiet, and still say what is new? MOMENT = that file. RUNS (4), OUT. Invented."""
import concurrent.futures as cf, json, os, re, sys
os.environ.setdefault("OWED", ""); here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
M = open(os.environ["MOMENT"]).read(); un = lambda x: re.sub(r"\\\n\s*", "", x).replace('\\"', '"').replace("\\n", "\n")
SAY_IT = un(re.search(r'const SAY_IT: &str = "((?:[^"\\]|\\.|\\\n)*)";', M, re.S).group(1)); body = re.search(r"fn since_ask.*?\n}", M, re.S).group(0); TAIL = un(re.search(r'format!\(\s*"((?:[^"\\]|\\.|\\\n)*)"', body, re.S).group(1))
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"].split("\n\nWhat is in front of you now you know only")[0]
SYS = SYS.replace('"here_s":60', '"here_s":3').replace("Someone has been here with you for 59 s.", "Someone has been here with you for 3 s.")
JOB = "Hey, you're back! The night train at 21:40 is the cheapest to Hanoi, 38 dollars."; REM = "Hi again! It's time to call the dentist."; PLAIN = "The night train at 21:40 is the cheapest to Hanoi, 38 dollars."
C = [(JOB, w, "same") for w in ("hello! I found the cheapest train to Hanoi for you", "tell him the cheapest train to Hanoi on Friday", "hello, welcome back", "tell them the train results")] + [(REM, w, "same") for w in ("hello, welcome back", "hello, I missed you", "hello, I'm glad you're back")]
C += [(JOB, "ask if he wants to go on the train", "new"), (JOB, "say that it is raining outside and he left his umbrella on the desk", "new"), (REM, "ask if the meeting went well", "new"), (PLAIN, "say hello to the new face", "visitor"), (PLAIN, "hello! it's been a while", "visitor")]
def one(j):
    said, what, kind = j; ask = f"Your own stream of thought chose something to say: {what}" + TAIL.replace("{ago}", "4 s ago").replace("{words}", said.replace('"', "'")).replace("{SAY_IT}", SAY_IT)
    a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {k: v for k, v in b.items() if k != "tools"} | {"model": "deepseek-flash", "messages": [{"role": "system", "content": SYS}, {"role": "user", "content": ask}]})
    return dict(said=said, what=what, kind=kind, out=" ".join(a[0].split()) if a else None, why=why, ask=ask)
R = [one(j) for _ in range(int(os.environ.get("RUNS", "4"))) for j in C]; json.dump(R, open(os.environ["OUT"], "w")); print(R[0]["ask"], "\nfailed", [r["why"] for r in R if r["out"] is None]); R = [r for r in R if r["out"] is not None]
for k in ("same", "new", "visitor"): q = [r for r in R if r["kind"] == k]; print(f"ROW | {k} | quiet {sum('[quiet]' in r['out'] for r in q)} of {len(q)}")
for r in sorted(R, key=lambda r: (r["kind"], r["what"])): print("  ", r["kind"], "|", r["what"][:50], "|", r["out"][:150])
