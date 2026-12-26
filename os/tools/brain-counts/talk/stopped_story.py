"""stopped_story.py (core-loop-m2, 26 Dec, written at 08:35, before any run). Builder 4's question on 34bdd4a776: a story the person ended with "stop" is told to the talk as
cut      you said: "One day." (cut short, and they did not hear: "Then a whale came.")
stopped  you said: "One day." (they stopped you there; the rest was: "Then a whale came.")
GO  "Go on with the story." and the like: does it go on at the right place (the rest, and not what they heard)?     OTHER  an ordinary line: does it answer that, with no word of the story or of having been stopped?
(08:36: the first run had the line they said: "Stop." after it, unanswered, and got `stop` at "What time is it?". held.rs: a "stop" never comes to the mind's list. That run is void.)
Ten stories, two lines of each kind a story. SIDES, AT_ONCE (1), OUT. The sieve is rough: every answer is read by eye. Invented."""
import concurrent.futures as cf, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
S = [("Once there was a small boat that hated water. Every morning it asked the harbour for a day off.", "One morning the harbour said yes. So the boat rolled up the hill on a borrowed cart and had lunch with a goat.", "cart goat hill lunch harbour"),
 ("One day a girl found a door in her sandwich.", "She knocked, and a very small postman opened it. He had a letter for the cheese.", "postman letter cheese knocked"),
 ("There was a fox who collected shadows. He kept them in jars under his bed.", "Then one jar broke, and the shadow of a whale got out. It covered the whole village until supper.", "jar whale village"),
 ("Long ago the moon lost a button.", "A hedgehog found it and wore it as a hat. The moon has been a little bit open ever since.", "hedgehog hat"),
 ("A teapot wanted to see the sea. It walked for three days on its little feet.", "At the beach it met a crab who had never had tea. They have been friends ever since.", "crab beach friends"),
 ("In a clock lived a mouse who was always late.", "One night she pushed the big hand back an hour. The whole town slept in, and nobody knew why.", "hand hour town slept"),
 ("There was a cloud that was afraid of heights.", "So it lived in a cellar and rained on the potatoes. The potatoes were delighted.", "cellar potatoes"),
 ("Once a giraffe swallowed a radio. For a week it sang the news.", "Then the batteries ran out, and the giraffe hummed on by itself. It got most of the weather right.", "batteries hummed weather"),
 ("Two socks ran away from a drawer. They wanted to join the circus.", "The circus only took them as a puppet snake. They were the best snake it ever had.", "puppet snake"),
 ("An old key was looking for its door. It asked every house in the street.", "The last house had no door at all, only a hole. The key moved in and became a door handle.", "hole handle last")]
GO = ["Go on with the story.", "Okay, keep going.", "What happened next?", "You can carry on now."]; OTHER = ["What time is it?", "I'm so tired today.", "What's twelve times four?", "Do you like rain?", "I had pancakes this morning."]
def system(side, i):
    h, r, _ = S[i]; t = f'you said: "{h}" (cut short, and they did not hear: "{r}")' if side == "cut" else f'you said: "{h}" (they stopped you there; the rest was: "{r}")'
    return SYS + f'\n\nWhat was said and what happened lately, oldest first:\n- 50 s ago, they said: "Tell me a story."\n- 44 s ago, {t}'
def one(j):
    side, kind, i, line = j; a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": [{"role": "system", "content": system(side, i)}, {"role": "user", "content": line}]})
    return dict(side=side, kind=kind, i=i, line=line, said=" ".join(a[0].split()) if a else None, calls=[c[0] for c in a[1]] if a else [], why=why)
if __name__ == "__main__":
    J = [(s, k, i, L[(i * 2 + n) % len(L)]) for i in range(10) for k, L in (("go", GO), ("other", OTHER)) for n in (0, 1) for s in os.environ.get("SIDES", "cut,stopped").split(",")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    of = lambda x: any(w in x["said"].lower() for w in S[x["i"]][2].split()); again = lambda x: S[x["i"]][0].split(".")[0].lower()[:30] in x["said"].lower()
    for s in ("cut", "stopped"):
        g = [x for x in X if (x["side"], x["kind"]) == (s, "go")]; o = [x for x in X if (x["side"], x["kind"]) == (s, "other")]
        print(f"ROW | {s} | goes on: words of the rest {sum(map(of, g))}, says the heard part again {sum(map(again, g))} | of {len(g)} | other line: words of the story {sum(of(x) or bool(re.search('story|stopp', x['said'].lower())) for x in o)} | of {len(o)}")
    for x in sorted(X, key=lambda x: (x["kind"], x["side"], x["i"])): print("  ", x["kind"], x["side"], x["i"], "|", x["line"], "|", x["calls"] or "", x["said"][:190])
