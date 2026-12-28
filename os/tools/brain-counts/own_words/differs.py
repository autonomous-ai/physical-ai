"""What in the words heard differs from what the lamp was saying, by the longest run of words they share."""
import re


def places(text):
    """Each word, small, with where it stands."""
    return [(one[0], one.start(), one.end()) for one in re.finditer(r"[a-z0-9]+(?:'[a-z0-9]+)*", text.lower().replace("’", "'"))]


def differs(saying, heard):
    """[(what it said there, what was heard, as it was written)], in order; only where something was heard."""
    mine_all, was = places(saying), places(heard)
    said = [one[0] for one in mine_all]
    most = [[0] * (len(was) + 1) for _ in range(len(said) + 1)]
    for i in reversed(range(len(said))):
        for j in reversed(range(len(was))):
            most[i][j] = most[i + 1][j + 1] + 1 if said[i] == was[j][0] else max(most[i + 1][j], most[i][j + 1])
    there, mine, theirs, i, j = [], [], [], 0, 0

    def close():
        if theirs:
            end = theirs[-1][2]
            while end < len(heard) and heard[end] in ".,!?":
                end += 1
            there.append((" ".join(mine), heard[theirs[0][1]:end]))
        mine.clear()
        theirs.clear()

    while i < len(said) or j < len(was):
        if i < len(said) and j < len(was) and said[i] == was[j][0]:
            close()
            i, j = i + 1, j + 1
        elif j == len(was) or i < len(said) and most[i + 1][j] >= most[i][j + 1]:
            mine.append(said[i])
            i += 1
        else:
            theirs.append(was[j])
            j += 1
    close()
    return there


def remark(saying, heard):
    """What isn't the lamp's own, as it was written."""
    return " … ".join(was for _, was in differs(saying, heard))


def told(saying, heard):
    parts = [f'"{was}" where you said "{said}"' if said else f'"{was}", where you said nothing else' for said, was in differs(saying, heard)]
    return f"What differs: {'; '.join(parts)}." if parts else "Nothing in it differs from your words."


if __name__ == "__main__":
    assert differs("the dough has to rest for an hour", "The dough has to rest for. Stop.") == [("an hour", "Stop.")]
    assert differs("and then the little fox", "Then the little stop fox") == [("", "stop")]
    assert differs("at the top of the mast, where", "At the stop of the mast, where") == [("top", "stop")]
    assert differs("the little fox", "little fox") == []
    assert differs("He waited", "Stop it.") == [("he waited", "Stop it.")]
    assert remark("Bread needs salt, water and", "Bread needs. Max, stop that. Water and") == "Max, stop that."
    print("ok")
