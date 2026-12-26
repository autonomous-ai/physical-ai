# First setup on build 7-p

The product source is first/build-7-p at d6d57a207977a9edf8bf3702a7f523d18e4434ca. The test build adds a loopback program to drive the existing setup HTTP router, page, Wi-Fi join decisions, settings writer and meeting file. It uses only invented names, credentials and networks. A test radio simulates the station and hotspot operations without touching a host Wi-Fi interface.

## Sixty fresh starts

The [plan](../brain-v3-acceptance/plays.json) pins the build and splits 60 seeds over four Linux workers. Each worker plays one journey at a time, with a fresh settings directory and a new browser context for each seed. WebKit uses iPhone profiles for odd seeds and Chromium uses Android profiles for even seeds. These are simulated mobile browsers. Each group below has five of each.

| Seeds | What happens |
| --- | --- |
| 301–310 | Ordinary join |
| 311–320 | Wrong password, then correct only the password |
| 321–330 | Slow join, 25–43 seconds on the radio |
| 331–340 | Network disappears at radio second 2 and returns at second 15–19 |
| 341–350 | Network disappears at radio second 2 through the 60-second join deadline. Restore it and retry with the same settings |
| 351–360 | Wrong password, then slow join after correction |

There are three entry links to the same page, each used 20 times. The account link carries a fictional voice key. The other links are plain /setup and the root /. On the direct links, try once with the key empty. Record the message and check that the lamp stays idle. Then supply a fictional key. Report this dependency separately from technical completion. Someone arriving without an account link or key cannot take that step unaided.

The page also has three histories, 20 each. Leave it open, reopen the original link while still joining, or reopen after completion. In every outage, interrupt all browser requests for 7.1 seconds after the radio drops out. Observe failed status requests and a real status response after restoring the link. The browser remains on loopback. It never uses external DNS. Reject any incorrect error, leaked state after rollback, wrong network on retry, screen disagreeing with the lamp, or unexpected extra join.

Verify the reporting choice, time zone, name and credentials saved by the service. For the first call, use the marker, name and initial meeting from that setup. Require the new-lamp context, one heard call and answer, no face enrollment and the same call timestamp on the bus and on disk. Half say “Hey Lamp” and half add “can you hear me?” The scene provides the input words and the language model reply. Interrupted or missing plays count against the result. The workflow keeps the original recordings by worker and the combined results under phone-evidence.

## Monday with the real phone

1. With an iPhone and an Android phone and a fresh test lamp, start from the box. Verify the account or app takes the person onto the intended lamp and supplies the voice key. Also open the hotspot address directly. Check whether someone without a key has a clear route back to the account flow.
2. Use a designated test network. Watch both the phone and the physical ring during the switch from hotspot to home Wi-Fi, including the OS captive portal closing, cellular fallback, permissions for the local network, address discovery and .local resolution. Confirm the page can find the lamp after the hotspot disappears.
3. Enter a wrong password, then correct just that field. Take the network away during another join. Try both short and minute-long outages. Verify the real hotspot returns on failure and the correct retry works. Repeat with the screen locked or the browser suspended as the phone changes networks.
4. Compare progress and completion against the ring. Follow the invitation aloud. Check readiness, time until the first audible answer and exactly one answer through the actual microphone and speaker. Note every step that needed help and the first blocker. Report physical results separately.
