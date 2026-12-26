"""whats_new.py (core-loop-m2, 26 Dec, 13:05). A look of its own: two pictures, what is new in the second? On the thinking's model. Pairs that differ in something, and pairs that don't. N, OUT."""
import base64, itertools, json, os, stream_see as S
D = os.environ["PICS"]; u = lambda f: {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + base64.b64encode(open(f"{D}/{f}.jpg", "rb").read()).decode()}}
Q = os.environ.get("Q") or "Two pictures from the small lamp on this desk, the first a few seconds older than the second. What is there in the second that wasn't in the first, or is gone from it? One short line, only what you can see. If it is the same but for how somebody sits, looks or holds their head, write only: nothing."
P = [("person", "smoke", "pan|fire|flame"), ("person", "cup", "cup|coffee"), ("cup", "person", "cup|coffee"), ("smoke", "cup", "cup|coffee"), ("nothing", "person", "person|face|somebody|someone|emoji"), ("person", "nothing", "person|face|somebody|someone|emoji"), ("person", "person", "nothing"), ("smoke", "smoke", "nothing"), ("cup", "cup", "nothing"), ("person", "aside", "nothing"), ("aside", "person", "nothing")]
import re; R = []
for _ in range(int(os.environ.get("N", "2"))):
    for a, b, want in P: o = " ".join(S.call([{"role": "user", "content": [{"type": "text", "text": Q}, u(a), u(b)]}]).split()); R.append(dict(a=a, b=b, want=want, out=o, ok=bool(re.search(want, o.lower())) and (want == "nothing" or not o.lower().startswith("nothing"))))
json.dump(R, open(os.environ["OUT"], "w")); same = [r for r in R if r["want"] == "nothing"]; new = [r for r in R if r["want"] != "nothing"]
print(f"ROW | something new, named {sum(r['ok'] for r in new)} of {len(new)} | nothing new, said so {sum(r['ok'] for r in same)} of {len(same)}"); [print("  ", r["ok"], r["a"], "->", r["b"], "|", r["out"][:150]) for r in R]
