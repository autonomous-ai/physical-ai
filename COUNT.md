ROW | You set up a new lamp | 60 of 120 | virtual 120, lamp 0 | kinds: iPhone 20/20, Android 20/20, wrong password then right 0/20, power cut 0/20, second person 20/20, face learning 0/20 | build d5f23d0e952f873a32322b555bc8261ef3f0404c

## What stopped setup on build 3h

**Power cut, seeds 61–80.** In all 20 the phone still said “Your lamp is joining Wi-Fi…” after 83 seconds while the restarted lamp said idle, with no marker. The page ignored the restarted run number and its timeout applied only to failed requests. It kept getting successful replies. All 20 finished after a diagnostic reload. Nobody was told to reload.

**Wrong password, seeds 41–60.** The rejection was correct. Try again selected the stronger alternative instead of the chosen network. Changing only the password failed again in all 20 diagnostic repeats. Even after reselecting the right network, all 20 original plays still showed “The lamp could not join” during the successful second join. The saved settings were right at the end.

**Learning a face, seeds 101–120.** The virtual lamp took the explicit request and matched the right name after a departure and return in 20/20. Its recognition reply had a name and neither an ID nor a face track. [The virtual eyes](os/crates/sim/src/who_here.rs#L246) supply no track, and [world](os/crates/world/src/known.rs#L24) needs both IDs. No returning person was marked known. No `setup/meeting.face_ms` was set. All 20 remain incomplete. This is a simulator limitation. Physical face capture and recognition accuracy remain untested.

**What passed.** Seeds 1–20 on iPhone sizes and 21–40 on Android sizes all finished from the account link and saved the expected settings. In 81–100, the lamp saw one person, two, then one, answered the introductions and finished the first conversation once. A second person here means a guest joining the conversation.

## One page change

[1833059c](https://github.com/autonomous-ai/physical-ai/commit/1833059c0048ff81bcff43dd3fa057c5461a0261) changes only the setup page. It resets the displayed progress when returning to the form, keeps the chosen network, and offers the form again when the lamp reports idle. [The same 40 affected seeds](os/tools/setup-plays/results/recheck.jsonl) passed, including password correction alone and recovery without a reload. Rust setup serving tests had 45 passes and one ignored fixture writer. These results are separate from the original score.

## Evidence and limits

[Per-seed results](os/tools/setup-plays/results/plays.jsonl) · [Password-only diagnostic](os/tools/setup-plays/results/password-only.jsonl) · [First conversations](https://github.com/autonomous-ai/physical-ai/actions/runs/51837266106) · [Face replays](https://github.com/autonomous-ai/physical-ai/actions/runs/51841848073) · [Method and harness stops](os/tools/setup-plays/README.md)

All 120 seeds ran in one uninterrupted browser batch. The 40 conversation segments ran separately on matching seeds with scripted speech and synthetic face input. A pass requires agreement at each checked step and completion without intervention. The score is a scripted proxy for a first-time user. It does not measure people or physical lamps. We used WebKit and Chromium mobile profiles, the real setup page and service, synthetic account links, simulated radio responses and private settings directories. A process restart stands in for a power cut. We did not exercise real hotspot switching, mDNS, account provisioning, speaker, physical ring or camera. On a bare setup URL with no supplied key, both browsers stopped at “the lamp needs its voice key”.

During preparation, 16 profile lookups and 19 checkbox clicks failed in the harness. The corrected batch used registered profile names and tapped the label. The first 20 camera attempts used a mismatched clock and received no frames. All 20 were replayed on scene time. Every scored seed has a verdict.
