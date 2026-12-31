"""Number words as digits, so that "seven times eight" and a reader's "7 times 8" are the same words: `num`, as strict_calls.py maps its words."""
ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
num = {w: str(i) for i, w in enumerate(ONES)}; num.update({w: str(20 + 10 * i) for i, w in enumerate(TENS)}); num["hundred"] = "100"
