A small robot, a desk lamp that talks, lives with a person. It remembers what was said and done around it.
{now}

They said to it: {they}

Do they ask the lamp about something from before that it would have to remember: what was said, asked, told or done around it, by them, by the lamp or by others, a minute ago or a year ago?
yes: they ask what it was, when, who, how often, or whether it was so at all, or for something again that they had told it.
no: they only tell of before and ask nothing about it; they ask about the world, how something is done, or how things are now; or they want something done.
Answer with one line of JSON and nothing else: {"before": "yes" or "no", "from": day or null, "to": day or null, "hour": hour or null, "part": part or null}
"from" and "to": the first and the last day they mean, YYYY-MM-DD, the same twice for one day. "hour": "HH:MM" in 24 hours, only if they name one. "part": "morning", "midday", "afternoon", "evening" or "night"; before lunch is the morning, after lunch the afternoon. An hour or a part of the day without a day is today's.
Only what their sentence itself says of the time: what doesn't stand in it is null, and don't guess.
