# Tonight's radio drama, as the lamp's radio-drama app plays it: name the series, skip a locked episode, play the
# first open one. sim/facts holds the same shape the Autonomous API answers (series, then their episodes).
import pai


def first_open(episodes):
    return next((e for e in episodes if not e.get("locked")), None)


with pai.connect(), pai.listen("radio/ask") as asks:
    for ask in asks:
        if not ask.get("pressed"):
            continue
        series = (pai.latest("sim/facts") or {}).get("series") or []
        if not series:
            pai.say("There is nothing to play tonight.")
            continue
        show = series[0]
        episode = first_open(show.get("episodes") or [])
        if not episode:
            pai.say(f"Tonight's {show['title']} is locked.")
            continue
        pai.say(f"Tonight: {show['title']}. {episode['title']}.")
        pai.publish("radio/now", {"state": "playing", "series": show["slug"], "episode": episode["id"],
                                  "title": episode["title"], "url": episode["url"]}, latest=True)
        pai.flush()
