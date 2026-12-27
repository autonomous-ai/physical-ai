"""Blind A/B on tests-9674's 40 fresh asks. Judge calls by hand, including direction.

Read the shared ask-2000 fixture on stdin. Supply the asks as a file. Each request
starts from the same room, with both skills installed and no conversation history.
The proposed watch status read is experimental. This script cannot start a watch.
"""
import copy
import json
import os
from pathlib import Path
import sys
import urllib.error
import urllib.request

# Public tool declarations captured with just these two skills installed.
INSTALLED = [{'function': {'description': 'Keeps an eye on the desk while the person is out and texts them '
                              'once if someone comes to it. Call keep_watch with turn off when '
                              "they tell you they're back or here now, thank you for watching, or "
                              "say you can stop or there's no need, even when their words name "
                              'keeping an eye or watching: "I\'m back, you can stop keeping an eye '
                              'on things", "thanks, I\'m here now" and "no need to keep watch" are '
                              'all off. Call it with turn on only when the person at the lamp asks '
                              'you out loud to start keeping an eye on things while they go out '
                              '("keep an eye on things while I\'m out", "watch my desk"), never on '
                              "your own and never for a typed message. While it's on, the ring "
                              "shows a faint blue mark. It says who came only as someone they've "
                              "introduced you to or someone you don't know, never a name, and it "
                              'never records, takes or sends a picture or a sound. Asked about it '
                              "by someone else, say it's on while the person who turned it on is "
                              'out, never "while you\'re out".',
               'name': 'keep_watch',
               'parameters': {'properties': {'turn': {'description': "off: they're back or here "
                                                                     'now, thanked you for '
                                                                     'watching, or said stop or no '
                                                                     'need, even with "keep an '
                                                                     'eye" or "watch" in it; on: '
                                                                     'they asked you out loud to '
                                                                     'start keeping an eye on '
                                                                     "things while they're out",
                                                      'enum': ['on', 'off'],
                                                      'type': 'string'}},
                              'type': 'object'}},
  'type': 'function'},
 {'function': {'description': 'Call when someone asks whether anyone was at the lamp while they '
                              'were away - "was anyone here while I was out?", "did someone come '
                              'by?", "has anyone been at my desk?". The lamp answers from its '
                              'record of the room over the last twelve hours, times only: when '
                              'someone was there and for about how long. It cannot identify '
                              'visitors. Only when asked.',
               'name': 'who_was_here',
               'parameters': {'properties': {}, 'type': 'object'}},
  'type': 'function'},
 {'function': {'description': 'Turn a skill below off or on when asked to stop or start what you '
                              'do on your own, choosing by what it does for them even if another '
                              'name sounds similar. A promise alone changes nothing. To check '
                              "whether it's on, leave `to` out. For a reminder they set, use their "
                              'list of reminders instead. What each does:\n'
                              '- guard-mode: Keeps an eye on the desk while the person is out and '
                              'texts them once if someone comes to it. Call keep_watch with turn '
                              'on only when the person at the lamp asks you out loud ("keep an eye '
                              'on things while I\'m out", "watch my desk"), never on your own and '
                              'never for a typed message; call it with…\n'
                              '- who-was-here: Call when someone asks whether anyone was at the '
                              'lamp while they were away - "was anyone here while I was out?", '
                              '"did someone come by?", "has anyone been at my desk?". The lamp '
                              'answers from its record of the room over the last twelve hours, '
                              'times only: when someone was there and for about how…',
               'name': 'turn_skills',
               'parameters': {'properties': {'skills': {'description': 'the ones they mean; all '
                                                                       'that fit when they mean a '
                                                                       'kind',
                                                        'items': {'enum': ['guard-mode',
                                                                           'who-was-here'],
                                                                  'type': 'string'},
                                                        'type': 'array'},
                                             'to': {'description': 'only when they want it '
                                                                   'changed; off_until_tomorrow '
                                                                   'for "not today"',
                                                    'enum': ['off', 'on', 'off_until_tomorrow'],
                                                    'type': 'string'}},
                              'required': ['skills'],
                              'type': 'object'}},
  'type': 'function'}]

HISTORY = (
    "Read the room record when asked about a past visit, even if it can answer only part "
    "of the question. Use it for a question about a particular visitor, too. The last "
    "twelve hours give times and approximate lengths of visits. They cannot tell you "
    "anyone's identity, exactly how many people came or what they did. Only when asked."
)
WATCH = (
    "Start, stop or check guard mode for this absence. If they are back or no longer need "
    "a watch, turn it off. Start only at the spoken request of the person at the lamp to "
    "look after the place while away, never on your own or from a typed message. Ask this "
    "tool before promising. It watches for visitors at the desk for at most twelve hours, "
    "with a faint blue mark, and texts once per visit. It cannot detect what someone "
    "touches. It says only whether the visitor was known, never a name. It never records "
    "or sends pictures or sounds. If someone else asks, refer to the person who asked "
    "for the watch, not to the speaker."
)
TURN = (
    "Omit to check the current watch. Off when they return or ask to stop. "
    "On for a spoken request to guard the desk while away."
)


def variants(body):
    tools = [t for t in body["tools"] if t["function"]["name"] not in
             {"run_skill", "keep_watch", "who_was_here", "turn_skills"}]
    old = json.loads(json.dumps(tools + INSTALLED).replace('"web_search"', '"look_up_on_the_web"'))
    new = copy.deepcopy(old)
    by_name = {t["function"]["name"]: t["function"] for t in new}
    by_name["who_was_here"]["description"] = HISTORY
    watch = by_name["keep_watch"]
    watch["description"] = WATCH
    watch["parameters"]["properties"]["turn"]["description"] = TURN
    switch = by_name["turn_skills"]
    switch["description"] = switch["description"].split("\n- ")[0] + (
        "\n- guard-mode: Allow or disable the skill. To start, stop or check a watch "
        "for this absence use keep_watch."
        "\n- who-was-here: " + HISTORY
    )
    return old, new


def main():
    body = json.loads(sys.stdin.readline())["body"]
    asks = [json.loads(x)["said"] for x in Path(sys.argv[1]).read_text().splitlines() if x.strip()]
    assert len(asks) == 40 and all(isinstance(q, str) and q for q in asks)
    pair = variants(body)
    errors = 0
    for n, line in enumerate(asks, 1):
        for which in (n % 2, 1 - n % 2):
            request = dict(model=os.getenv("MODEL", "deepseek-flash"), temperature=0.3,
                           max_tokens=400, tools=pair[which],
                           messages=[body["messages"][0], {"role": "user", "content": line}])
            row = {"n": n, "variant": ("old", "new")[which]}
            if "--dry-run" in sys.argv:
                json.dumps(request)
                continue
            req = urllib.request.Request(os.environ["URL"], json.dumps(request).encode(),
                                         {"Authorization": "Bearer " + os.environ["KEY"],
                                          "Content-Type": "application/json",
                                          "User-Agent": "brain-counts/1.0"})
            try:
                with urllib.request.urlopen(req, timeout=60) as response:
                    msg = json.load(response)["choices"][0]["message"]
                row["calls"] = [c["function"] for c in msg.get("tool_calls") or []]
                if not row["calls"]:
                    row["said"] = msg.get("content")
                errors = 0
            except (OSError, ValueError, KeyError, IndexError) as exc:
                row["error"] = getattr(exc, "code", type(exc).__name__)
                errors += 1
            print(json.dumps(row), flush=True)
            if errors >= 2:
                return
    if "--dry-run" in sys.argv:
        print("40 pairs prepared, no requests sent")


if __name__ == "__main__":
    main()
