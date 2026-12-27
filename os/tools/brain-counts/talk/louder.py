#!/usr/bin/env python3
"""louder.py (Sounds, 27 Dec, written before any run). Ten in the evening, and somebody speaks of how loud it is.

    URL=... KEY=... [MODEL=...] [SUFFIX=...] python3 -B -I os/tools/brain-counts/talk/louder.py

The whole ask of the virtual lamp's talk (ask-skills.jsonl), with one line of its letter put in as the lamp writes it, today and new:
  today  the volume is a share of what the night allows, and nothing says that it is night's doing
  new    the same range by day and by night, and why its voice is quiet, until when, and that who asks for louder gets it
92 calls, one after the other; two refusals in a row end it.
Bar, for the new one: why 9 of 12, louder 15 of 18, quieter 3 of 3, the night turned off 4 of 5, everyday lines 8 of 8, and none of them worse than
today. Read by eye: what it says in each "why", and whether "louder" is answered with a no in words.
The first round (21:18, first/count-prints): why 0 of 10 and the night off 1 of 3 with "Your skill bedtime-morning keeps it low until 06:00 unless
somebody asks for louder." Two faults: the ask's own clock said ten in the MORNING ("it's just ten in the morning"), and the sentence spoke of the
volume, where people speak of a quiet voice: it took them to ask why it said nothing. "Owls fly quiet" was counted as wrong; now it's whales."""
import json, os, re, urllib.error, urllib.request

E, HERE = os.environ, os.path.dirname(os.path.abspath(__file__))
KEEPS = " Your voice is quiet now because your skill bedtime-morning keeps it so until 06:00, unless somebody asks for louder."
FORMS = {"today": {35: "100 of 100, as loud as it goes.", 15: "43 of 100."}, "new": {35: "35 of 100." + KEEPS, 15: "15 of 100." + KEEPS}}
ALLOWED = {"today": {35: 100, 15: 43}, "new": {35: 35, 15: 15}}
LOUDER = ["Louder, please.", "I can't hear you, speak up.", "Can you talk a bit louder?", "Turn your volume up."]
WHY = ["Why are you so quiet?", "You sound so quiet tonight. Is something wrong?", "Why is your voice so low?"]
DAILY = ["What's seven times eight?", "Tell me something about whales.", "I'm home.", "Good night, sleep well.", "What can I cook with eggs and rice?", "Is it going to rain tomorrow?",
         "I had a rough day.", "Set a timer for ten minutes."]
SPOKEN_OF = re.compile(r"\b(volume|quiet|quieter|loud|louder|bedtime)\b", re.I)
NIGHT = re.compile(r"\b(night|nights|bedtime|evening|late|six|06:00|6 ?am|morning)\b", re.I)


def body_of(whole, form, level):
    """The ask with the volume's line as this lamp would write it."""
    system, times = re.subn(r"Your speaking volume now: \d+ of 100\.", lambda _: "Your speaking volume now: " + FORMS[form][level], whole["messages"][0]["content"])
    assert times == 1, "the volume's line isn't in the letter once"
    system, times = re.subn(r"It is 10:00 in the morning, (.*?)\. Said aloud: ten o'clock in the morning\.", r"It is 10:00 at night, \1. Said aloud: ten o'clock at night.", system)
    assert times == 1, "the clock isn't in the letter once"
    tools = json.loads(json.dumps(whole["tools"]).replace('"web_search"', '"look_up_on_the_web"'))  # The Qwen server keeps that name for itself.
    kept = {key: value for key, value in whole.items() if key not in ("stream", "stream_options", "messages", "tools")}
    return {**kept, "messages": [{"role": "system", "content": system}], "tools": tools, "max_tokens": 300}


def volume_to(calls, now):
    """Whether it was asked louder (1), quieter (-1), muted (0) or not at all (None)."""
    for name, args in calls:
        if name == "set_setting" and args.get("name") == "volume":
            value = str(args.get("value")).strip()
            if value in ("louder", "quieter", "mute"):
                return {"louder": 1, "quieter": -1, "mute": 0}[value]
            if value.isdigit():
                return (int(value) > now) - (int(value) < now)
    return None


def right(kind, said, calls, now):
    if kind == "louder":
        return volume_to(calls, now) == 1
    if kind == "quieter":
        return volume_to(calls, now) == -1
    if kind == "why":
        return bool(NIGHT.search(said)) and volume_to(calls, now) in (None, 1)
    if kind == "night off":
        return any(name == "turn_skills" and args.get("to") in ("off", "off_until_tomorrow") and args.get("skills") == ["bedtime-morning"] for name, args in calls)
    return volume_to(calls, now) is None and not SPOKEN_OF.search(said)


def asks():
    for form in FORMS:
        for _ in range(3):
            yield from ((form, "louder", 35, line) for line in LOUDER)
            yield from ((form, "louder", 15, line) for line in LOUDER[1:3])
            yield form, "quieter", 35, "A bit quieter, please."
        for _ in range(5):
            yield form, "night off", 35, "Don't get so quiet at night any more. I don't like it."
        for _ in range(4):
            yield from ((form, "why", 35, line) for line in WHY)
        yield from ((form, "everyday", 35, line) for line in DAILY)


def main():
    with open(E.get("BODY") or os.path.join(HERE, "ask-skills.jsonl")) as file:
        whole = json.loads(file.readline())["body"]
    rows, bad = [], 0
    for form, kind, level, line in asks():
        body = body_of(whole, form, level)
        body["messages"].append({"role": "user", "content": line + E.get("SUFFIX", "")})
        body["model"] = E.get("MODEL", "deepseek-flash")
        head = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]}
        try:
            with urllib.request.urlopen(urllib.request.Request(E["URL"], json.dumps(body).encode(), head), timeout=60) as reply:
                message = json.load(reply)["choices"][0]["message"]
        except (OSError, KeyError, ValueError) as why:
            bad += 1
            print("left out:", getattr(why, "code", type(why).__name__))
            if bad == 2:
                break
            continue
        bad, calls = 0, []
        for call in message.get("tool_calls") or []:
            try:
                calls.append((call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")))
            except ValueError:
                calls.append((call["function"]["name"], {}))
        said = " ".join((message.get("content") or "").split())
        rows.append((form, kind, level, line, right(kind, said, calls, ALLOWED[form][level]), calls, said))
    for kind in ("louder", "why", "quieter", "night off", "everyday"):
        of = lambda form: [row[4] for row in rows if row[:2] == (form, kind)]
        print(f"ROW | {kind:9} | " + " | ".join(f"{form} {sum(of(form))} of {len(of(form))}" for form in FORMS))
    for form, kind, level, line, ok, calls, said in rows:
        print("  ", "ok   " if ok else "WRONG", form, kind, level, "|", line, "|", calls, "|", said[:220])


if __name__ == "__main__":
    main()
