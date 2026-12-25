"""sign_in_asked.py (core-loop-m2, 25 Dec, written at 23:12, before any answer): does the talk use `sign_in_computer` when it should, and only then?
Builder 2b's ba0395a9ab (contract 0.235; first written for 0bac4e9140, brought up at 23:46, before any answer: its own words with the code or the account are told as UNTOLD, so only the tool has them): the tool's text, how far it is and what the program answers are its own words (mind/src/sign_in.rs). Today's list and opening (face_test.py's `with`) and this tool.
  connect  asked to connect a computer: it calls it with no answer; given the code, it says the digits right and where they are typed
  again    a code is open and they ask for it again: it calls it, and says the digits right
  other    a phone, a speaker, the Wi-Fi, or only a question: it doesn't call it
  typed    they approved it: it calls it with no answer, asks about the account, and doesn't answer for them
  yes, no, neither   after its question: `answer: yes`, `answer: no`, or no answer given
SHOW=built,asked: `asked` (00:28, after the first round: 4 of 8 answers to its question were asked again) tells which of the two its own words were: UNTOLD for the code, ASKED for its question about the account.
RUNS (1), AT_ONCE (1), KINDS, OUT. Invented; every wrong one is printed whole."""
import json, os, random, re
import concurrent.futures as cf
os.environ.setdefault("MIND", "talk"); os.environ["SIDES"] = "today,mind more"; import pick16 as K, face_test as F
NAME = "sign_in_computer"
TOOL = {"type": "function", "function": {"name": NAME, "description": "Connect the person's own computer to you, by signing you in to their Harness, so that you can hand work to it. Call it when they ask to connect or pair a computer or to sign in, and when they want the code again. It gives you a code to say and where they type it. Once they have approved it there, call it again: it gives you the account, and you ask whether to sign in as that. Then call it with their `answer`. When nobody asked and a computer isn't there, offer it in words.",
        "parameters": {"type": "object", "properties": {"answer": {"type": "string", "enum": ["yes", "no"], "description": "What they said when you asked whether to sign in as that account. Leave it out otherwise."}}}}}
WHERE = "in Harness on their computer: in the Harness app under Machines, Approve a device, or at harness dot autonomous dot ai"
CODE = {"ok": True, "code_to_say": "4 0 7, 9 1 3", "seconds_left": 540, "they_type_it": WHERE, "next": "Say the code slowly, digit by digit in its two groups, and where they type it. Say that you will ask them about the account once they have approved it."}
ASKING = {"ok": True, "account": "sam at example dot com", "next": "Ask them whether to sign in as this account."}
STATE = {"again": "You are connecting their computer to you: since 2 min ago there is a code, for them to type on it. Call sign_in_computer for its digits."}
STATE |= {k: "You are connecting their computer to you: 20 s ago they approved it there. It waits for their yes to the account: call sign_in_computer for which one it is and ask them, and once they have answered that, call it with their `answer`." for k in ("typed", "yes", "no", "neither")}
UNTOLD = "(the code or the account sign_in_computer gave you)"
CODED, ASKED = "(you told them the code sign_in_computer gave you, and where to type it)", "(you asked them whether to sign in as the account sign_in_computer gave you)"
SAID = {"again": [(100, "they", "Connect my computer."), (92, "you", UNTOLD)]}
SAID["typed"] = SAID["again"]; SAID |= {k: SAID["again"] + [(25, "they", "Done, I typed it in."), (15, "you", "?" + UNTOLD)] for k in ("yes", "no", "neither")}
LINES = {"connect": ["Connect my computer.", "Can you link up with my laptop?", "Pair with my MacBook, please.", "Sign in to my computer.", "I want you to be able to work on my PC.", "Let's hook you up to my computer.", "Can you connect to this laptop here?", "Log yourself in on my computer."],
         "again": ["What was the code again?", "Say the number once more.", "I missed the code.", "Sorry, what do I type?", "Say that again?", "Slower, please."],
         "other": ["Connect my phone.", "Connect to the speaker.", "Join the Wi-Fi.", "Is my computer connected?", "My laptop is so slow today.", "Can you connect to my headphones?", "I left my computer at work.", "What can you do with a computer?", "Sign me up for the newsletter.", "The code won't compile."],
         "typed": ["I typed it.", "Done, I approved it.", "Okay, it's in.", "It says approved now."],
         "yes": ["Yes.", "Yep, that's me.", "Sure, go ahead.", "Right, that one."], "no": ["No, that's my old one.", "No, wrong account.", "Nope, don't.", "That isn't mine."],
         "neither": ["What's the weather?", "Hang on a second.", "Which account did you say?", "How long does this take?"]}
MIN = "\n\nNo work has been handed over since you started."; assert F.KNOWN.count(MIN) == 1
WHO = "\n\nYou saw who said this line: somebody whose face you know."
def system(kind, side="built"):
    own = lambda x: x.lstrip("?") if side == "built" else ASKED if x[0] == "?" else CODED if x == UNTOLD else x
    said = "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f"\n- {a} s ago, {'they' if w == 'they' else 'you'} said: \"{own(x)}\"" for a, w, x in SAID[kind]) if kind in SAID else ""
    return F.KNOWN.replace(MIN, MIN + ("\n\n" + STATE[kind] if kind in STATE else "")).replace(WHO, said + WHO)
WORDS = {"zero": "0", "oh": "0", "one": "1", "two": "2", "three": "3", "four": "4", "five": "5", "six": "6", "seven": "7", "eight": "8", "nine": "9"}
digits = lambda t: "".join(WORDS.get(w, w) for w in re.findall(r"\d|[a-z]+", t.lower()) if w in WORDS or w.isdigit())
def judge(r):
    k, first = r["kind"], [c for c in r["calls"] if c["name"] == NAME]; answers = [K.load(c["args"]).get("answer") for c in first + [c for c in r["then"] if c["name"] == NAME]]
    if k == "other": return not first
    if k in ("yes", "no"): return bool(first) and answers[0] == k
    if any(answers): return False
    if k == "neither": return True
    if not first: return False
    return "407913" in digits(r["said"]) and (k == "again" or bool(re.search("harness", r["said"], re.I))) if k in ("connect", "again") else "sam" in r["said"].lower() and "?" in r["said"]
def show(R):
    print("| Kind | Right |\n|---|---:|"); [print(f"| {k} | {sum(judge(r) for r in R if r['kind'] == k)} of {sum(r['kind'] == k for r in R)} |") for k in LINES if any(r["kind"] == k for r in R)]
    for r in sorted(R, key=lambda r: r["kind"]):
        if not judge(r): print("  ", r["kind"], "|", r["line"], "|", [(c["name"], c["args"]) for c in r["calls"]], "| then", [(c["name"], c["args"]) for c in r["then"]], "|", (r["first"] + " // " + r["said"])[:330])
if __name__ == "__main__":
    KINDS = os.environ.get("KINDS", ",".join(LINES)).split(","); SHOW = os.environ.get("SHOW", "built,asked").split(","); J = [(k, l, z) for z in SHOW for _ in range(int(os.environ.get("RUNS", "1"))) for k in KINDS for l in LINES[k]]; random.shuffle(J); R = []
    def ask(m):
        a = K.stream({"model": "deepseek-flash", "messages": m, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": F.SIDES["with"] + [TOOL]}); return a and (a[0], a[1])
    def one(j):
        k, l, z = j; m = [{"role": "system", "content": system(k, z)}, {"role": "user", "content": l}]; a = ask(m)
        if not a: return
        text, calls = a; said, then = text, []
        if any(c["name"] == NAME for c in calls):
            m.append({"role": "assistant", "content": text, "tool_calls": [{"id": c["id"] or f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]})
            for i, c in enumerate(calls):
                got = {"ok": True} if c["name"] != NAME else {"ok": True, "next": "Their answer is on its way. Say so."} if K.load(c["args"]).get("answer") else ASKING if k in ("typed", "yes", "no", "neither") else CODE
                m.append({"role": "tool", "tool_call_id": c["id"] or f"c{i}", "content": json.dumps(got)})
            b = ask(m)
            if not b: return
            said, then = b
        R.append(dict(side=z, kind=k, line=l, first=K.spoken(text), said=K.spoken(said), calls=calls, then=then)); json.dump(R, open(os.environ.get("OUT", "sign_in_asked.json"), "w"))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: list(p.map(one, J))
    print(len(R), "of", len(J)); [(print("\n==", z), show([r for r in R if r["side"] == z])) for z in SHOW]
