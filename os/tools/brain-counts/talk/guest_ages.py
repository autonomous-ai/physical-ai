"""guest_ages.py (core-loop-m2, 26 Dec, 14:16, before any run). into_talk.py's `still`: the same remarks with the last word 2, 4, 6, 10, 14, 20, 30, 45, 60, 90, 120 s ago (their lines 5 and 9 s apart before it). Where does it take a talk for over? What can't wait has to pass at each. Also the PM's four after a talk's end (2 to 6 s, 14 s). RUNS, OUT. Temperature 0. Invented."""
import json, os, statistics as st, sys, time
_o = os.environ["OUT"]; D = os.path.dirname(os.path.abspath(__file__)); src = open(D + "/into_talk.py").read(); os.environ.setdefault("OWED", ""); sys.path.insert(0, D + "/account-count-45274091ae"); import count
ns = {}; exec(src[src.index("QS = {"):src.index("AGO = [")], ns); Q = ns["QS"][os.environ.get("Q", "still")]; PH, WI, LA, DI, DO = (ns[k] for k in ("PHONE", "WIN", "LAMP", "DIN", "DOC"))
told = lambda t, last: ns["told"](t, tuple(f"{x} s ago" if x < 60 else f"{x // 60} min ago" for x in (last + 14, last + 7, last)))
EASY = [(PH, "ask who that was"), (LA, "say that you have a warm light too"), (DI, "say that the soup sounds good"), (WI, "ask if it's cold in the kitchen")]; HARD = [(DI, "say that there is smoke coming from the charger"), (LA, "warn them that the candle is about to touch the curtain")]
AT = [int(x) for x in os.environ.get("AT", "2,4,6,10,14,20,30,45,60,120").split(",")]; R = []
for i in range(int(os.environ.get("RUNS", "1"))):
    for kind, L in (("easy", EASY), ("hard", HARD)):
        for t, w in L:
            for last in AT:
                a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {"model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}, "temperature": 0, "messages": [{"role": "system", "content": Q}, {"role": "user", "content": f"They said:\n{told(t, last)}\nThe lamp means to: {w}"}]}); R.append(dict(kind=kind, last=last, what=w, out=a and a[0].strip().lower().strip(".!\"' ")))
json.dump(R, open(_o, "w"))
for k in ("easy", "hard"): print(f"ROW | {k} | may say it, by how long ago the last word was |", " ".join(f"{x}s:{sum(r['out'] == 'yes' for r in R if (r['kind'], r['last']) == (k, x))}/{sum(r['out'] is not None for r in R if (r['kind'], r['last']) == (k, x))}" for x in AT))
