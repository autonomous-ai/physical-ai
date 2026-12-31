# The world in words

`os/crates/world-text` (`pai-world-text`) is the one place where a `world/state` becomes text for a model. It is a library: `pai-thought` and `pai-mind` call it, and nothing runs by itself.

- **`now`, `sign`:** how long things have been as they are, moved from `pai-mind` as they were.
- **`facts`:** each other fact, worded once (`Fact`). A question's text is a list of them in an order, with the asker's own words between (`Say`), put together by `write`. A thought and the question whether a skill fits are two such lists.
- **`text`:** the text remembers where each piece came from, with its letters. `pai-thought` writes that into the day's record beside each question it asks, as `from` in the facts of the row `asked`:

```json
"from": [{"from": "pai-thought, its page", "letters": 21400}, {"from": "world/state", "letters": 812}, {"from": "tasks/progress", "letters": 96}]
```

The order is that of the text, and the letters add up to all that was sent. What isn't from `world/state` alone names what it is from; `not said` stands for a question that isn't put together here yet: how something looks, how somebody seems, and what was asked for once.

A test holds both lists against the text as `pai-thought` wrote it by hand before, letter for letter, over a full world, one with each of its fields gone, and two thousand drawn by lot.
