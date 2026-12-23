# Maya rings for tonight's radio drama. sim/facts lists the series and their episodes, as the Autonomous API does:
# each episode has an id, a title, `locked` and a play `url`. Say the series' title, then play the first episode
# that is not locked by publishing radio/now. The room plays it through your speakers (turn Sound on).
import pai

with pai.connect(), pai.listen("radio/ask") as asks:
    for ask in asks:
        if ask.get("pressed"):
            show = pai.latest("sim/facts")["series"][0]
            episode = show["episodes"][0]  # is this one locked?
            pai.say(f"Tonight: {episode['title']}.")
            pai.publish("radio/now", {"state": "playing", "episode": episode["id"],
                                      "title": episode["title"], "url": episode["url"]}, latest=True)
            pai.flush()
