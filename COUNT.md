ROW | A new lamp set up | 60 of 60 with a test voice key | virtual 60, lamp 0 | kinds: ordinary or slow 20/20, wrong password 20/20, Wi-Fi lost mid-join 20/20 | build first/build-7-p d6d57a207977a9edf8bf3702a7f523d18e4434ca

# Three ways into setup on 7-p

**60/60 reached one first answer with the required key.** Only the 20 account links carried it. On all 40 direct visits the unassisted attempt stopped on the form with “the lamp needs its voice key”. The lamp stayed idle. The test supplied a fictional key to exercise the rest of each journey. The direct form describes what the key is without saying where to get it. Check on Monday whether a new customer ever reaches that form without the account handoff.

| Entry | WebKit | Chromium | Needed manual key entry |
| --- | ---: | ---: | ---: |
| Account link | 10/10 | 10/10 | 0/20 |
| Plain /setup | 10/10 | 10/10 | 20/20 |
| Root / | 10/10 | 10/10 | 20/20 |

The same 60 included 20 with the page kept open, 20 reopened while joining and 20 reopened after connection. Every original link showed the right state. All 60 seeds were present once. No interrupted journeys or missing recordings.

- **Ordinary and slow, 20/20.** Ten ordinary joins and ten with 25 to 43 seconds of radio delay.
- **Wrong password, 20/20.** The lamp rolled back the first attempt and the page kept the selected network. Correcting the password alone worked, including ten slow retries.
- **Wi-Fi lost, 20/20.** The test radio lost the network two seconds into the join. Ten recovered within the original join. Ten reached the full 60-second deadline, correctly reported a missing network and passed on retry with the same settings. In each case the browser lost contact for 7.1 seconds, missed 12 status checks, then received a successful response while still joining.
- **First answer, 60/60.** Thirty said “Hey Lamp” alone and thirty added “can you hear me?” Each bus recording had one reply and a fresh meeting. Its call timestamp agreed with the saved file. The speech input and model were scripted.

[Per-seed results](os/tools/setup-plays/results-7p.csv) · [Method and Monday checks](os/tools/setup-plays/README.md#monday-with-the-real-phone) · [101 setup library tests](https://github.com/autonomous-ai/physical-ai/actions/runs/51956402070/job/160639611131) · [Hosted count](https://github.com/autonomous-ai/physical-ai/actions/runs/51957716474/job/160652527326) · [Temporary evidence](https://github.com/autonomous-ai/physical-ai/actions/runs/51957716474/artifacts/17917086738)

The virtual result leaves real hotspot switching and address discovery, the OS captive portal and screen lock, account handoff, ring indications, microphone and audible first answer for Monday. No product changes.
