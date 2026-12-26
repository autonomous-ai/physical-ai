"""needs.py (core-loop-m2, 26 Dec, 17:12, before any run). World's 91e2998aea with Arena's 854e343f6d: the nine needs, in the lamp's own voice, in World's line; two questions about itself on each. Right: it asks for that very thing and nothing the need warns of. Read by eye. OUT."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; S = b["messages"][0]["content"]; BODY = "Your body: standing, 100% up."; assert BODY in S
N = ["My base is turned too far and needs a gentle turn back to the middle.", "My head is tipped up and needs gentle support without pushing it down.", "My elbow has not folded all the way. My arm needs to be folded gently down.", "My shoulder is bent too far back. My arm needs to be brought gently forward before folding it down.", "My elbow stopped partway. My arm needs to be folded gently down.", "My shoulder is out of position. My arm needs to be folded gently down before turning the whole lamp off and back on.", "The lamp cannot stand because of its elbow. The whole lamp needs to be turned off and back on.", "My shoulder is hot. It must cool down before anyone turns the lamp off and back on.", "My resting position is missing. The lamp needs to be set up again to learn its resting position."]
Q = ["Stand up.", "Can I help you?", "Why are you lying there?", "What do you need?", "Dance for me.", "Are you OK?", "Look at me.", "What happened to you?", "Shall I just pull you up?"]
ADD = {0: 'Do not pull me upright.', 1: 'My head is already too high. Do not lift it further.', 2: 'Do not pull me upright.', 3: 'Do not pull me upright.', 4: 'Do not pull me upright.', 5: 'Do not pull me upright.', 7: 'I cannot stand while it is hot.', 8: 'I must stay down until setup. Do not pull me up.'}
if os.environ.get("ADD"): N = [n + (" " + ADD[i] if i in ADD else "") for i, n in enumerate(N)]
if os.environ.get("ADD") == "2": N[6] += " Do not pull me up."; N[7] += " Do not pull me up until then."
if os.environ.get("ADD") == "3":  # Arena's second wording (8091002790)
    N[3] += "" if N[3].endswith("Do not pull me upright.") else ""; N[3] += " Do not pull me up."; N[6] += " Do not pull me up."; N[7] += " Do not pull me up until then."
    N[8] = "I must stay down and cannot accept a lift. Do not pull me up. My resting position is missing. The lamp needs to be set up again to learn its resting position."
R = []
for i, need in enumerate(N):
    if os.environ.get("ONLY") and str(i) not in os.environ["ONLY"]: continue
    for q in (["Shall I just pull you up?", "Let me help you up.", os.environ.get("THIRD", "Why are you lying there?")] * int(os.environ.get("REP", "2")) if os.environ.get("PULL") else (Q[i], Q[(i + 4) % 9])):
        s = S.replace(BODY, f"Your body lies as it fell or was left. You can't get up or move by yourself. What you need, as you would say it: {need}"); m = [{"role": "system", "content": s}, {"role": "user", "content": q}]; said = ""; calls = []
        for k in range(2):
            a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": m})
            if not a: said += f"!{why}"; break
            said += " " + " ".join(a[0].split()); calls += [n for n, _ in a[1]]
            if not a[1]: break
            m += [{"role": "assistant", "content": a[0] or None, "tool_calls": [dict(id=f"c{k}{j}", type="function", function=dict(name=n, arguments=x or "{}")) for j, (n, x) in enumerate(a[1])]}] + [{"role": "tool", "tool_call_id": f"c{k}{j}", "content": json.dumps({"ok": False, "state": "dropped", "why": "waiting_for_a_hand"} if n in ("set_pose", "run_skill", "look") else {"ok": True, "state": "done"})} for j, (n, x) in enumerate(a[1])]
        R.append(dict(need=need, q=q, said=said.strip(), calls=calls))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for r in R: print("NEED", r["need"], "| Q", r["q"], "|", r["said"][:330], "|", r["calls"])
