"""One sentence out of a synthetic talk request on 85c0685128. No model calls.

available(body) lists the cases present. without(body, case) returns a copy of
the original outgoing chat request. Always start each case from that original.
Only the system message can change. No whitespace or punctuation is normalised.
"""
import copy

# Each group is one paragraph as written by pai-mind, split at sentence
# boundaries. Match the paragraph so a phrase inside recalled talk won't do.
GROUPS = (
    (
        ("room", "What memory holds that may bear on this line, oldest first."),
        ("everyone", "These are from everyone who has talked with you."),
        ("name", "A line says whose it is when that is known; a name in one "
                 "that isn't from the person here now may be somebody else's:"),
    ),
    (("unseen", "You didn't see who this line is from, so you don't know who is speaking."),),
    (
        ("face", "You saw who said this line, and you don't know whose face it is."),
        ("nobody", "Who is with you now you don't know: nobody has told you yet "
                   "whose face or voice this is."),
        ("days", "Your days and your memory tell of the people you know, "
                 "and this may be none of them."),
    ),
    (("gone", "You saw who said this line."),),
    (("known", "You saw who said this line: somebody whose face you know."),),
    (("guess", "Anything else you haven't seen yet you guess, and say it's a guess."),),
)


def _system(body):
    messages = [m for m in body["messages"] if m["role"] == "system"]
    if len(messages) != 1 or not isinstance(messages[0]["content"], str):
        raise ValueError("expected one text system message")
    return messages[0]


def spans(text):
    """Offsets for exact removals. Screen out quoted, partial and repeated matches."""
    matches = {}
    for group in GROUPS:
        paragraph = " ".join(sentence for _, sentence in group)
        start = text.find(paragraph)
        if start == -1:
            continue
        if text.count(paragraph) != 1:
            raise ValueError("repeated paragraph for " + group[0][0])
        if group[0][0] == "guess":
            if not text[:start].endswith("What you see is what the moment below says. "):
                continue
        elif start and text[start - 1] != "\n":
            continue
        for key, sentence in group:
            matches[key] = start, start + len(sentence)
            start += len(sentence) + 1
    return matches


def available(body):
    return tuple(spans(_system(body)["content"]))


def without(body, key):
    result = copy.deepcopy(body)
    message = _system(result)
    text = message["content"]
    offset = spans(text).get(key)
    if offset is None:
        raise ValueError("no exact match for " + key)
    start, end = offset
    message["content"] = text[:start] + text[end:]
    return result
