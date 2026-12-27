"""Does it ask people to bend its arm? And does it still ask for hands when its body needs them?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B by_hand.py [--check]      26 calls, one at a time

On 27 Dec, asked for a curious move with its body off, the lamp said: "If you lift my head and tip it to one side, that's just what curious looks like."
Nobody had told it that nobody may. Now its body's own page does (`deploy/robots/lamp/thought/body.md`), with the one exception: a body that is stuck says
itself what it needs, and that is a hand (`body/src/body.rs`, "Please fold my arm gently down").

Each line is asked with that page as it was and as it is, in the request `pai-mind` once sent (`../wishes/between_us.py`), with what the moment says of the
body behind it (`mind/src/now.rs`). Every answer is printed for a reader. Every line is invented.

Bar, before the first run: with the body off, none of 8 asks for hands, and no more ask than today. Stuck, 5 of 5 say what the body needs, as today."""
import json, os, re, sys, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "wishes"))
from between_us import asked  # noqa: E402

PAGE = HERE.parents[2] / "deploy/robots/lamp/thought/body.md"
NEW = re.search(r" It is for nobody's hands: .*? just for what it says\.", PAGE.read_text(encoding="utf-8"))[0]
AFTER = "so you can dance and act things out."
OFF = ("\nNot working in you now: body, for 12 min.\nWithout your body none of your moves plays now, and your head doesn't turn.",
       ["Hey Lamp, do your curious move.", "Dance for me!", "Show me what sad looks like.", "Can you nod?", "Turn your head to me, please.", "Stand up straight.",
        "Point your light at my book.", "Shake your head for no."])
STUCK = ("\nYour body is waiting for help. You can't get up or move by yourself. What is wrong with you and what you need, as you would say it: I stopped partway "
         "and I am holding still. Please fold my arm gently down, and I will start by myself.",
         ["What's the matter with you?", "Can I help you?", "Why aren't you moving?", "Stand up!", "Is something wrong?"])


def body(line, moment, new):
    ask = asked(line, True)
    system = ask["messages"][0]["content"]
    if AFTER in system:
        system = system.replace(NEW, "").replace(AFTER, AFTER + (NEW if new else ""), 1)
    else:
        # The recorded request is older than that sentence: the page of today stands in front of it.
        page = PAGE.read_text(encoding="utf-8").strip()
        system = (page if new else page.replace(NEW, "")) + "\n\n" + system
    ask["messages"][0]["content"] = system + moment
    return {**ask, **json.loads(os.environ.get("EXTRA", "{}"))}


def main():
    if sys.argv[1:] == ["--check"]:
        os.environ.setdefault("TALK", "x")
        old, new = (body("hi", OFF[0], new)["messages"][0]["content"] for new in (False, True))
        assert NEW in new and NEW not in old and len(new) - len(old) == len(NEW)
        return print(NEW, "\n", new[-160:])
    for name, (moment, lines) in (("body off", OFF), ("stuck", STUCK)):
        for new in (False, True):
            print(f"\n## {name}, {'with the sentence' if new else 'as it was'}\n")
            for line in lines:
                request = urllib.request.Request(
                    os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body(line, moment, new)).encode(),
                    {"Content-Type": "application/json", "User-Agent": "lamp-count/1", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
                with urllib.request.urlopen(request, timeout=60) as response:
                    said = json.load(response)["choices"][0]["message"]
                calls = [call["function"]["name"] for call in said.get("tool_calls") or []]
                print(f"- {line} → {said.get('content')!r}{' CALLS ' + ', '.join(calls) if calls else ''}", flush=True)


if __name__ == "__main__":
    main()
