# From the phone to the first call on build 7-o

The product source is first/build-7-o at d333de39d98e21744defbc475797457b7cefb848. The build branch adds a loopback test program and its workflow. It uses the setup crate’s HTTP router, page, decision to join, settings writer and meeting file. A fictional radio replaces station, hotspot, DHCP and internet checks. It implements no real network changes. Test account links, network names and passwords are invented.

The play branch runs four Linux workers, one journey at a time on each. Every seed gets a clean browser context and settings directory. Odd seeds use WebKit with an iPhone profile. Even seeds use Chromium with an Android profile. Both engines use touch. The first 60 repeat the 6-b phone cases, inputs and delays. The conversation here stops at the first reply.

| Kind | Seeds | Required observation in addition to the common checks |
| --- | --- | --- |
| Ordinary | 301–310 | One attempt, one completion |
| Slow | 321–330 | Progress agrees with the lamp while the radio waits 25–43 s |
| Wrong password | 311–320, 351–360 | Roll back the failed attempt. Keep the network selected. Correct only the password. Half have a slow retry |
| Reopen | 331–350 | Use the original link while connecting or after completion, with no extra join |
| Sleep | 361–380 | Pause page timers and disconnect the browser while the server completes. Restore connectivity and advance the page clock by 7.5 or 95 seconds. No page reload |
| Power cut | 381–400 | Interrupt the setup service after writing radio settings and before completion. Restart in the same directory and on the same port. The open page explains the interruption and permits a retry |
| Second person | 401–420 | Another phone on the opposite engine sees progress and completion. Check the first settings stay intact. In the scene a second person arrives before the call and leaves after it |

The page must agree with the lamp at every checkpoint, fit the phone and tell the person to say “Hey Lamp”. Verify the saved reporting choice, time zone, first name and fictional key. Pass the marker, name and initial meeting from that exact setup to the virtual lamp. Alternate “Hey Lamp” and “Hey Lamp, can you hear me?” in pairs across engines. Require a fresh meeting, a single completed call, the expected number of faces, the first-talk context in the model request, exactly one corresponding reply on the bus and the same call timestamp on disk and on the bus. No face enrollment was requested. Other scene failures, missing evidence and interruptions count against the result. The model and input words are scripted. Reply times here use the scene clock.

Use the build run and SHA in ../brain-v3-acceptance/plays.json. The plays workflow stores recordings by worker and the combined results in phone-evidence. Each failed phone case keeps a screenshot when the browser produced one. No secrets, network traces or hardware credentials are needed.

## Monday with real phones and a lamp

1. Start with a fresh lamp and approved test account. Use both iPhone and Android, once from the account link and once from the phone’s captive-network prompt. Record what the phone and ring actually show from power on. Check that the key handoff works without entering developer settings.
2. Try quick and slow home Wi-Fi and a wrong password. Check the real hotspot drops, the phone rejoins the right network and the setup page follows it by address or local name. Repeat with mobile data on and local name lookup blocked. Check retry preserves the network without leaking the password.
3. Close and reopen the original link on both sides of the network change. Lock the screen during the join and unlock it after more than 80 seconds, once before Wi-Fi has reconnected. Confirm no second setup or stuck progress.
4. On a designated test unit, interrupt power mid-join and confirm the actual reboot, hotspot, ring and recovery message agree. Finish with the original page still open.
5. Have another person open the plain setup address during the join. Verify the original settings survive and the visitor sees no private details. With both people present confirm the lamp answers the caller once, addresses nobody by an unverified name and remembers no face without consent.
6. At each completion try the exact invitation aloud. Check readiness after the indicated minute, the microphone, the first audible answer, ring, head and agreement with the phone. Write down unassisted completions, delays and the first blocking step for each device. Keep physical results separate.
