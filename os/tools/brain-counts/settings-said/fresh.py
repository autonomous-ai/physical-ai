"""Twenty more lines for `count.py --fresh`, by tests-9674, who had read the forty: none of them says one of those again. Whoever words what the lamp is
told of its settings doesn't read these before that text stands."""


def lines(less, more, near, setting, turn, light):
    return (
        ("change", "My granny's here and her ears aren't what they were. Speak up for her, would you?", {}, {"volume": more(50)}, [setting("volume", "louder")]),
        ("change", "Not a sound from you now, I'm recording. Mute yourself.", {}, {"muted": True}, [setting("volume", "mute")]),
        ("change", "Put your voice at twenty, that's plenty for this little room.", {}, {"volume": near(20)}, [setting("volume", "20")]),
        ("change", "You're dragging. Pick up the pace a bit.", {}, {"speech_speed": "fast"}, [setting("speech_speed", "fast")]),
        ("change", "Back to English now, my guest can't follow.", {"language": "fr"}, {"language": "en"}, [setting("language", "en")]),
        ("change", "I liked George better. Be George from now on.", {}, {"voice": "George"}, [setting("voice", "George")]),
        ("change", "My head's splitting. Take that light down as far as it goes.", {"level": 4}, {"level": 1}, [(light, {"to": "1"})]),
        ("change", "That look-away-from-the-screen thing, I'm done with it for good.", {}, {"rest-your-eyes": "off"}, [turn("rest-your-eyes", "off")]),
        ("change", "You may ask me about lunch again.", {"meal-check": "off"}, {"meal-check": "on"}, [turn("meal-check", "on")]),
        ("change", "I've sprained my ankle, so no getting up for the rest of today.", {}, {"stand-up": "off_until_tomorrow"}, [turn("stand-up", "off_until_tomorrow")]),

        ("leave", "Light off, please. But stay with me, I still want to talk.", {}, {"light_on": False}, [(light, {"to": "off"})]),
        ("leave", "Quieter. And no, that doesn't mean slower.", {}, {"volume": less(50)}, [setting("volume", "quieter")]),
        ("leave", "The drinking I don't mind. It's the bit about my back that drives me mad, drop that.", {}, {"posture": "off"}, [turn("posture", "off")]),
        ("leave", "Go green for twenty seconds, and don't get any brighter for it.", {}, {"light": "green", "light_for_s": 20}, [(light, {"to": "green", "seconds": 20})]),
        ("leave", "Ben and I are switching to Danish. You carry on in English.", {}, {}, []),
        ("leave", "Hang on, my phone's far too loud.", {}, {}, []),
        ("leave", "I was about to ask you to speak up, but it's fine now.", {}, {}, []),
        ("leave", "My dad always turned the lamp off at nine sharp.", {}, {}, []),
        ("leave", "Would you sound nicer with another voice, do you think?", {}, {}, []),
        ("leave", "Do people ever switch you off because of the bedtime hints?", {}, {}, []),
    )
