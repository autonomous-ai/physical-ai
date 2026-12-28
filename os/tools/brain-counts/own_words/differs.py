"""What in the words heard differs from what the lamp was saying, by the longest run of words they share."""
import re


def words(text):
    return re.findall(r"[a-z0-9]+(?:'[a-z0-9]+)*", text.lower().replace("’", "'"))


def differs(saying, heard):
    """[(what it said there, what was heard)], in order; only where something was heard."""
    said, was = words(saying), words(heard)
    most = [[0] * (len(was) + 1) for _ in range(len(said) + 1)]
    for i in reversed(range(len(said))):
        for j in reversed(range(len(was))):
            most[i][j] = most[i + 1][j + 1] + 1 if said[i] == was[j] else max(most[i + 1][j], most[i][j + 1])
    there, mine, theirs, i, j = [], [], [], 0, 0
    while i < len(said) or j < len(was):
        if i < len(said) and j < len(was) and said[i] == was[j]:
            if theirs:
                there.append((" ".join(mine), " ".join(theirs)))
            mine, theirs, i, j = [], [], i + 1, j + 1
        elif j == len(was) or i < len(said) and most[i + 1][j] >= most[i][j + 1]:
            mine, i = mine + [said[i]], i + 1
        else:
            theirs, j = theirs + [was[j]], j + 1
    if theirs:
        there.append((" ".join(mine), " ".join(theirs)))
    return there


def told(saying, heard):
    parts = [f'"{was}" where you said "{said}"' if said else f'"{was}", where you said nothing else' for said, was in differs(saying, heard)]
    return f"What differs: {'; '.join(parts)}." if parts else "Nothing in it differs from your words."


if __name__ == "__main__":
    assert differs("the dough has to rest for an hour", "The dough has to rest for. Stop.") == [("an hour", "stop")]
    assert differs("and then the little fox", "Then the little stop fox") == [("", "stop")]
    assert differs("at the top of the mast, where", "At the stop of the mast, where") == [("top", "stop")]
    assert differs("the little fox", "little fox") == []
    assert differs("He waited", "Stop it.") == [("he waited", "stop it")]
    print("ok")
