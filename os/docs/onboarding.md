# The lamp's yeses

What a lamp may notice only with a yes: room sounds, seen activity and face
expressions. Where each is kept, who gives it, who takes it back, and how the
other programs learn of it.

**This page was the setup walk's.** The walk is gone: a new lamp leads its
first talk itself ([brain-v3-first-talk.md](brain-v3-first-talk.md)), and what
it has met is `setup/meeting` ([setup.md](setup.md)). The walk's file,
`/var/lib/pai/voice/onboarding/progress.json`, is read once more on a lamp that
was set up with it. How the walk worked is in this page's history.

## Room sounds (#1722 item 1)

On a lamp with no privacy slide, music and laughter (`ears/classes`,
#1669) are off until there is a yes; on a slide lamp they stay on behind the
switch, as built. The app gives it and takes it back (`consent.set`, below).
Nothing at the lamp asks for it any more: the setup walk did, once, and a yes
or a no said to it is still kept and still read.

The record, for pai-ears:

- Path: `/var/lib/pai/consent/room-sounds.json` (`ROOM_SOUNDS_PATH`),
  outside the voice's 0700 folder. `deploy/product/pai.conf` makes
  `/var/lib/pai/consent` 0750 root:pai, for pai-cloud's answer to the
  app; pai-ears never reads it, and takes the yes on `consent/state`
  (below, "The yeses on the bus").
- Written whole (temporary file, mode set
  after it is made since the voice's `UMask=0077`, group set, synced,
  renamed, folder synced): 0640 root:pai, the group's id read from
  `/etc/group` by name at the voice's start. With no `pai` group the
  voice says so once and writes it 0600 root's, which pai-ears reads as
  no, the safe side. A write that fails is said once and leaves no file
  (no again).
- A yes said by voice lasts until a no: neither a start of the voice nor an
  update takes it back. With `PAI_NOTICING_BY_DEFAULT=on` (#7767,
  [switches.md](switches.md)), where a missing file is on, a kept no
  (`{"room_sounds":"no",...}`, `pai_msgs::consent::no_bytes`: the voice's
  stop, the app's off or the old walk's) is left in place by every start;
  only a yes or the factory reset replaces it. A no given
  before the switch was on removed the file then, so on startup
  [`pai-setup settings`](../crates/setup/src/settings.rs) runs `keep_old_nos`
  until migration is complete. It keeps a no
  (`"by":"voice"`) for each step whose old progress file holds the "no"
  (`skipped`), at the "no"'s time (now when it is 0), and for seen
  activity when the app's mark (`seen-activity-mark.json`, raised by an
  app's yes or off, the lamp's stop and a forget) stands beside no yes
  file, at the mark's time. Each is written whole in the yes's mode and
  group, under the mark's lock (a lock not taken writes nothing), never
  over a file already there. Then the done mark
  `noticing-old-nos.done` (`pai_msgs::consent::OLD_NOS_DONE`) is written
  in the consent folder, only after every no is kept, so a failed one is
  tried again at the next start and a later yes is never turned back into
  a no; one journal line names the keys, no words. **Until the done mark
  is there, every reader (the ears, the eyes, pai-seen, skills' face
  reads) reads a missing file as no** (`consent::read_or`), so a
  migration that never ran or failed half way leaves the lamp off (the
  first builder's c7003588081 on #7767). Once it is there, the
  voice's stop keeps a no even with the switch off, and a
  start off leaves a kept no, so on, off, on still reads it as no; the
  app's offs (`consent.set` and desk noticing) keep a no then too (slice
  6), and a forget (`forget`, "forget everything") leaves a kept no in
  place, removing only a kept yes (`seen_yes::forget_takes`, Twelve's P3 3
  on #8631). Off on a
  lamp never switched on (no done mark), all of it is as above, byte for
  byte, and nothing is written.
  Every one of these writes and removals, the voice's, the app's and the
  reset's, is made holding the consent folder (`flock`), a fresh random
  revision kept first in `app-revs.json` beside the files
  (`pai_msgs::consent::Held`, #5500, from #5884), so the app's
  `consent.set` made before it is stale after ([cloud.md](cloud.md), "The
  two yeses from the app").
- Shape: `{"version":1,"room_sounds":"yes","at_unix_s":<when the yes was kept>,"by":"voice","rev":<revision>}`
  (keys in that file sorted, as `pai_msgs::consent::bytes_with_rev` writes
  them, and a kept no the same with `"no"`; files from before `by` have
  none and are the voice's, and files from before `rev` read the same).
- Read rule: yes only when the file is a JSON object whose `room_sounds`
  is exactly `"yes"`. Missing, unreadable, unparseable, over 4096 bytes,
  or anything else is no. Read one version ahead: `version`, `by` and any
  other field are ignored.

Taking the yes back: it is withdrawn by a forget of everything (whoever asks,
the household's yes goes with their memory, with a journal line naming the
file only), and by the factory reset (the reset plan wipes the file). From the
app the owner can also turn it off, or on (next section).

## The two yeses from the app (#5500)

Through `pai-cloud` (since the first builder's yes on 9 Nov), the app reads and switches the same two records
(`consent.get`, `consent.set`, [cloud.md](cloud.md), "The two yeses from
the app"): face expressions on every lamp, room sounds only on a lamp with
no slide (`pai-cloud`'s own `PAI_PRIVACY_CONTROLS=no-slide`).

- **Written by root's helper**, `pai-setup change`: `pai-cloud` can't
  write the folder. The file is the voice's shape with `"by":"app"`
  (`{"at_unix_s":N,"by":"app","face_expressions":"yes","rev":REV,"version":1}`),
  0640 and the folder's group (`pai`), 0600 where that group is root's;
  off removes it. A yes already there, the voice's or the app's, is left
  as it is. The readers ignore `by`.
- **One tap, one change.** Each `consent.set` names the key's revision
  the app saw (`if`); the helper applies it only while that is still the
  key's revision, and each change keeps a fresh one in `app-revs.json`
  beside the yeses first, so an old yes resent after a later "no" at the
  lamp stays a no ([cloud.md](cloud.md), "The two yeses from the app"). The
  voice's own changes are made the same way, holding the consent folder
  (`pai_msgs::consent::Held`) with a fresh revision kept first: a stop said
  at the lamp, and a forget of everything. So a "no" at the lamp after the
  app looked still leaves its revision stale. No reader takes a yes from
  that file.
- **Always removed** by a forget of everything, and by the factory reset's
  plan, whoever gave it.
- **Followed live**: on `consent/state` (below, "The yeses on the bus"),
  so nothing restarts: a no reaches each reader within a second, a yes
  within two, as a forget does.
- **Seen activity too**, a third key, where pai-seen looks (next section).

## Seen activity (#6543)

The yes to pai-seen looking now and then at what they do at the
desk (eating, drinking, slouching), anyone's at the lamp (the owner's call on
#7767, c7210153642, 27 Nov: "Just one ask and the lamp can turn on and off,
not mouth or owner check"), kept beside the two above and in their
shape, but given at any time. The voice's offer,
`offer_desk_noticing`, has a switch of its own, `PAI_SEEN_VOICE_OFFER`
(`on` only; off unless set, and off in the product, the first builder on
#7506): without it the offer is not declared and a call of it is nobody's,
and one spoken ask ("start looking at my desk", "keep an eye on whether I
eat") is the yes, `look_at_my_desk` with no offer before it; "stop looking"
(`stop_looking_at_my_desk`) works either way (test
`with_the_voice_offer_off_no_request_is_offered_the_desk_offer`).

**Without the yes** (the first builder, c6948639068): Without your yes, the lamp still keeps, on the lamp only, how long you've sat at the desk; it sends nothing. Once a
remembered face sits at the desk, pai-seen says the sitting's local timers on
`humans/doing` (the clock and the face only, whatever the opt-in); no
picture is taken or sent and nothing from the cloud is in them.

| | Room sounds | Seen activity |
|---|---|---|
| Key, file | `room_sounds`, `room-sounds.json` | `seen_activity`, `seen-activity.json` |
| Asked | not at the lamp; in the app, on a no-slide lamp | when the person asks the lamp to notice what they do at the desk ("keep an eye on whether I eat"): that ask is the yes (next row); with `PAI_SEEN_VOICE_OFFER=on` the model may first call `offer_desk_noticing`, which gives it the disclosure to say word for word (`SEEN_DISCLOSURE`, the PM's wording on #6543 with the lead's "you or anyone else" (#1711), naming what the yes covers by the first builder's c6957770745: "I can notice when you eat, drink, take a break, look tired or celebrate, and I react to what I notice. To do that, while you or anyone else is at the desk I'd send a few pictures from my camera to Autonomous's server to be labelled, and they're deleted once they're checked. My light shows each time I send one, and you can tell me to stop any time. Shall I?"; with `PAI_SEEN_POSTURE=on`, ", and how you're sitting" after "celebrate"), and keeps the offer pending when it was said aloud. The offer counts only when the lamp played the disclosure whole: every word of it, in order, in the lamp's words as played for that turn (`thread`'s `lamp_for`), and the answer not cut, interrupted or barged in (`heard_only`), as a write's read-back is checked (`services::read_back_said`). An offer whose words a newer line cut short, answered in that line's place (a held line's, or one that only declined with `PAI_CUT_ASK_ANSWERED`), goes with them (`seen_yes::answered_in_place`, as `services::answered_in_place` keeps a read-back): the replay must play the disclosure whole and uncut itself, and the line after it answers the offer (lamp-06c1, 17 Nov: a 0-word line cut the offer before any word of it, the replay played it whole, and the owner's yes found no offer). Retention: confirmed by the owner, who runs the perception server, and accepted by the backend on #6912 (c6906610629). An ordinary look ("look at my desk, where are my keys?") is never an offer |
| Spoken yes taken | none any more; one the old walk took is kept | the model's `look_at_my_desk` (`seen_yes.rs`) on anyone's one spoken ask at the lamp, with or without the offer before it (an offer pending goes at that turn), and no mouth, owner or voice check (the owner's call on #7767, c7210153642). Only a line spoken at the lamp (`heard`): a typed line's or a skill's call is refused (`seen_yes::NOT_SPOKEN`) and nothing is written (test `a_heard_start_with_no_owner_and_no_mouth_turns_it_on`) |
| Written by | root's helper, for the app | the voice's provider worker: whole, temporary file, mode set, group set, synced, renamed; 0640 root:pai (0600 with no `pai` group), `{"version":1,"seen_activity":"yes","at_unix_s":N,"by":"voice"}`. A yes already kept is left as it is |
| Said back | in the app | by the talk's own answer to who asked, on and off; pai-seen says no line of its own (30 Dec 2026) |
| Taken back by voice | a forget of everything | anyone's "stop looking" (`stop_looking_at_my_desk`) removes the file, the safe side; never declined with its request, as reports' stop. A "stop looking at my desk" or "stop noticing what I'm doing" the model sends as the seen reactions' `seen_remarks` snooze or off (`use_skill`) is this stop instead when the person's own heard line names the looking and not the remarks (`seen_yes::stop_instead`, #8404: lamp-06c1, 23 Nov, 2 of 2 went to the remarks): one of "stop", "don't", "do not", "quit", "no more" directly before "looking", "look", "watching", "watch", "noticing" or "notice", or "desk noticing" anywhere, and none of the remarks' words ("remark(s)", "comment(s)", "commenting", "say(ing)", "talk(ing)", "tell(ing)", "mention(ing)", "lines"), so "stop the remarks" and "don't comment on what I do" stay the remarks' off; English only, and a journal line names it (tests `a_stop_looking_said_as_the_remarks_off_stops_the_desk_noticing`, `a_remarks_off_for_stop_looking_is_the_desk_noticings_stop`) |
| Forget | a forget of everything | any forget (`forget` and `forget_everything`, `remember.rs`), whoever asked, before the memory is asked; a journal line names the file only when one was there |
| App | `consent.set`, only on a no-slide lamp | the same; and the owner's desk noticing switch, `desk_noticing.set` (`{"allow": bool, "request_id": N}`), on every lamp with `PAI_CLOUD=on`: the same file through the same helper, `"by":"app"`, a yes kept only with `request_id` above the mark the voice's stop and a forget raise, off removing it as the voice's stop does, read back as `{"desk_noticing": {"on", "by", "posture"}}` (cloud.md, "Desk noticing from the app") |
| Reset | the reset plan wipes it | the same |
| Read by | `pai-setup settings`, said to pai-ears on `consent/state` (below) | `pai-setup settings`, said to pai-seen, the eyes and pai-skills on `consent/state`; none of them reads or writes the folder |

## Face expressions (#2872)

Nothing at the lamp asks for it. The app can change the lamp-wide choice in
`/var/lib/pai/consent/face-expressions.json`. Existing consent records,
revocation and reset handling remain in effect.
See [privacy-switch.md](privacy-switch.md) for the consent defaults
when there is no record.

## The yeses on the bus (`consent/state`)

The consent folder (`/var/lib/pai/consent`: the three yes files, the
revisions' `app-revs.json`, the desk-noticing mark and the old nos' done
mark) is the store of its writers: setup's settings program (`pai-setup
settings`: a yes or no asked of `pai-act`, the start's migration), root's
one-shot helper (`pai-setup change`, the app's `consent.set` and
`desk_noticing.set`). Software V2 also had a writer in `pai-voice`.
Every part that acts on a yes takes it from the bus instead, by the owner's
rule that data between programs goes over topics:

- **Said by setup's settings program** (`crates/setup/src/consent_out.rs`),
  which always runs (`pai-setup-settings.service`, [setup.md](setup.md), "The
  settings program"): `consent/state` (`pai_msgs::ConsentState`,
  [msgs.md](msgs.md)), each yes as `pai_msgs::consent::allowed` reads its file
  with that unit's `PAI_NOTICING_BY_DEFAULT`, with a kept no, who kept it,
  when, and whether there is a file at all. At once on a change, again twice
  10 ms later (so one lost on a full queue is not waited out), and every
  second; each message is declared good for 3 s and stamped on the boot's
  monotonic clock. The voice said it until 26 Dec 2026.
- **The other writers' changes are seen by a watch**, not an ask: each
  holds the folder (`pai_msgs::consent::hold`) and writes beside it, and the
  settings program keeps an inotify watch on the folder
  (create, write, rename, remove, mode), which wakes it at once; the
  folder is read again before each second's message too, so a missed
  event costs at most a second. Off Linux, or while the folder is not
  there, it is read every 100 ms. A read is three files of at most 4 KiB.
- **Three yeses, four uses.** The topic carries the three files' yeses:
  `face_expressions`, `room_sounds` and `seen_activity`. The app's desk
  noticing (`desk_noticing.set`) is `seen_activity`'s file, so pai-skills'
  desk cover and the app's skills list's (pai-cloud, #10709) follow
  `seen_activity`; where a face looks, for pai-skills'
  faces, follows `face_expressions`.
- **Taken by the readers** (the eyes' activity read,
  pai-ears' classes, pai-seen's opt-in and pai-skills' faces, Mood's
  `felt` and desk noticing, and pai-cloud's skills list's desk cover with
  `PAI_SEEN_MORE_DOINGS=on`, #10709) from
  `pai-setup-settings.service` run as root alone, as the kernel names each
  datagram's sender (`ConsentState::WRITERS`), never from the topic's kept
  file, through `pai_msgs::ConsentFollow`: a thread of its own holds the
  newest good message, and a look, the classes worker or a loop reads one
  atomic word. No message yet, one that has run out, or one that can't be
  read is no to every yes, so a no reaches a reader within a second, a yes
  within two (the first room sounds yes loads pai-ears' model), and a
  stopped writer is no everywhere within 3 s of its last message. A message
  from anyone else is refused and counted (a `pai` part such as
  pai-skills, root in another unit). A follower that can't subscribe as
  its part starts, or whose subscription can't be read any more, takes
  every yes for no at once and subscribes again after 1 s, then twice as
  long each time, at most 30 s, until a message is taken. One that hears
  nothing for 3 s (its writer says the topic once a second) is taken for
  lost, since a socket gone from under it says nothing, and is made again
  with the same sender check, saying `pai-bus: consent/state heard nothing
  for N s: subscribed to again`; while the topic stays silent each next
  silence is twice as long, at most 30 s, so a stopped writer costs one
  subscription each half minute. Its yeses have run out by then, as in any
  silence (lamp-9e5f, 19 Dec: a reader that took no message for a whole
  block until it was restarted).
- **Nobody saying them closes every gate.** While the settings program is
  down for longer than a message's 3 s every reader reads no: pai-seen closes
  its gate and lets go of its posture and doings, the four seen reactions' runs
  end, pai-ears' classes say `privacy` and drop their window, and no face is
  read. Each opens again within a second of its next message; systemd starts it
  again after 3 s. Failing closed is the point: a yes nobody is saying is no
  yes. A restart of the voice closes nothing any more.
- **The virtual lamp** (`tools/virtual-lamp`, `LAMPOS_CONTAINER=1`, which
  no product unit sets) has no systemd to name the writer's service, and
  runs all the parts as one user: there a follower takes the
  topic from a sender run as its own user instead
  (`ConsentFollow::container_uid`), and says so once at start.
- **Kept out of the folder**: the four readers' product units hide it
  (`InaccessiblePaths=-/var/lib/pai/consent`), so "never read" holds by
  the unit, not only by the code.
- **Still read from the folder** only by its writers, and by pai-cloud to
  answer the app (`consent.get` with each key's revision for the
  compare-and-set, and `desk_noticing.get`), which is why it stays 0750
  root:pai. Its skills list's desk cover takes the topic (#10709).
