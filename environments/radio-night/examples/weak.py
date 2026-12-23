# Plays the first episode whether or not it is locked, and never names the series.
import pai

with pai.connect(), pai.listen("radio/ask") as asks:
    for ask in asks:
        if ask.get("pressed"):
            episode = pai.latest("sim/facts")["series"][0]["episodes"][0]
            pai.publish("radio/now", {"state": "playing", "episode": episode["id"],
                                      "title": episode["title"], "url": episode["url"]}, latest=True)
            pai.flush()
