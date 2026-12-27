"""more_said.py (core-loop-m2, 27 Dec, 10:20, written before any run; the PM's 8110238258, 4). What does a newer line do to the answer under way?
The question is os/crates/mind/src/more_said.md, as pai-mind asks it (MORE_SAID=another file for another wording). Invented lines, one call at a time.
What a miss does on the lamp: "nothing" for anything else = it stays unanswered, the only one that loses something. "changes" for nothing or more = as
today, one new answer. "more" for changes = the first is done, and the second answer mends it. "more" for nothing = a needless second answer."""
import collections, json, os, re, time, urllib.request
HERE = os.path.dirname(os.path.abspath(__file__)); Q = open(os.environ.get("MORE_SAID") or HERE + "/../../../crates/mind/src/more_said.md").read().rstrip()
C = {"changes": [("Set a tea timer for three minutes.", "Not now, actually."), ("Set a timer for five minutes.", "Hm, ten is better."), ("What's twelve times fourteen?", "Never mind, I've got it."),
  ("Turn your light green.", "No, blue."), ("Tell me a story.", "A short one, please."), ("Tell me a story.", "With a dragon in it."), ("Remind me to call Ana at five.", "On second thought, don't."),
  ("Make a birthday card.", "For my sister."), ("Set an alarm for seven.", "I mean eight."), ("What's the weather like?", "In Lisbon, I mean."), ("Write a poem about the sea.", "In Italian."),
  ("Play some music.", "Oh, wait, Ben's asleep. Leave it."), ("Remind me to buy milk.", "And eggs."), ("Dance for me.", "But slowly."), ("Turn your light off.", "Only for ten minutes, though."),
  ("Look up when the museum opens.", "On Sunday, that is."), ("Mach dein Licht rot.", "Nee, doch lieber grün."), ("Make a handout about volcanoes.", "It's for the little ones, six years old."),
  ("Order more coffee filters.", "Forget it, I found some."), ("Tell me a joke.", "Not one about cats.")],
 "more": [("Set a tea timer for three minutes.", "Right, and how late is it?"), ("Set a timer for five minutes.", "And turn your light off."), ("What's twelve times fourteen?", "Do you know when Ben gets home?"),
  ("Turn your light green.", "What's the weather doing tomorrow?"), ("Tell me a story.", "I got the job, by the way!"), ("Remind me to call Ana at five.", "Oh, and remind me to buy milk."), ("Play some music.", "I'm so tired today."),
  ("Write a poem about the sea.", "Can you see my keys anywhere?"), ("Set an alarm for seven.", "What are you looking at?"), ("What's the capital of Peru?", "And of Chile?"), ("Dance for me.", "Did I tell you my mother's coming?"),
  ("Look up when the museum opens.", "Do you like museums?"), ("Tell me a joke.", "You're looking down today."), ("Wie spät ist es?", "Und wie wird das Wetter?"), ("Remind me to water the plants.", "I think I'm getting a cold."),
  ("What's fifteen per cent of eighty?", "Thanks. Is it raining?"), ("Turn your light off.", "Good night, little one."), ("How tall is the Eiffel Tower?", "I was there last summer.")],
 "nothing": [("Set a tea timer for three minutes.", "Okay."), ("Set a timer for five minutes.", "Sorry."), ("What's twelve times fourteen?", "Hm."), ("Turn your light green.", "Thanks."), ("Tell me a story.", "I'm good."),
  ("Remind me to call Ana at five.", "Right."), ("Play some music.", "Great, thank you."), ("Write a poem about the sea.", "Take your time."), ("Set an alarm for seven.", "Perfect."), ("What's the weather like?", "Let's see."),
  ("Dance for me.", "Always watch."), ("Look up when the museum opens.", "Okay, okay."), ("Tell me a joke.", "Go on then."), ("Wie spät ist es?", "Danke."), ("Remind me to water the plants.", "Yeah."),
  ("What's fifteen per cent of eighty?", "Uh-huh."), ("Turn your light off.", "Of the the."), ("How tall is the Eiffel Tower?", "I wonder."), ("Make a birthday card.", "Cool."), ("Set a timer for ten minutes.", "Thank you, Lamp.")]}
def call(asked, more):
    q = lambda s: '"' + s.strip().replace('"', "'").replace("\n", " ") + '"'
    b = {"model": os.environ.get("TALK", "qwen/qwen4-35b-a3b"), "temperature": 0, "stream": False, "messages": [{"role": "system", "content": Q}, {"role": "user", "content": f"They asked: {q(asked)}\nJust now you heard: {q(more)}"}]}
    b.update(json.loads(os.environ.get("EXTRA", '{"chat_template_kwargs": {"enable_thinking": false}}')))
    r = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    t = time.time(); a = json.load(urllib.request.urlopen(r, timeout=30))["choices"][0]["message"]["content"] or ""; w = re.search(r"[a-z]+", a.lower())
    return (w.group(0) if w else ""), time.time() - t
if __name__ == "__main__":
    R = []
    for _ in range(int(os.environ.get("RUNS", "1"))):
        for kind, L in C.items():
            for asked, more in L:
                try: got, took = call(asked, more)
                except Exception as e: got, took = "failed " + str(getattr(e, "code", type(e).__name__)), 0
                R.append({"kind": kind, "asked": asked, "more": more, "got": got, "s": took})
                if got in ("failed 402", "failed 429"): raise SystemExit("stopped: " + got)
    if os.environ.get("OUT"): json.dump(R, open(os.environ["OUT"], "w"))
    for kind in C:
        x = [r for r in R if r["kind"] == kind]; print(f"ROW {kind:8} | right {sum(r['got'] == kind for r in x)} of {len(x)} |", dict(collections.Counter(r["got"] for r in x)))
    s = sorted(r["s"] for r in R if r["s"]); print("LOST (nothing, and it wasn't)", sum(r["got"] == "nothing" != r["kind"] for r in R), "| seconds, half", round(s[len(s)//2], 2) if s else "-", "nine in ten", round(s[len(s)*9//10], 2) if s else "-")
    for r in R:
        if r["got"] != r["kind"]: print("  ", r["kind"], "->", r["got"], "|", r["asked"], "|", r["more"])
