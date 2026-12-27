# Who can do what — lampOS 7-u7

*Read on `e0407135dc` by one of our readers, without a run. Counted since: see the posts on #12992.*


Read against `first/build-7-u7` at `e0407135dc`. This is a code review. I haven't played these requests on the lamp.

**The timer incident exposes a wider problem.** The three programs have different permissions, and the descriptions they receive sometimes imply broader powers. A refusal from one program can consequently become a refusal on behalf of the entire lamp.

| Mark | Meaning |
|---|---|
| ★ | The lamp risks saying it cannot do something another route can do |
| Direct | The model is offered a function or action that performs it |
| Context | The model receives information about it, without an action to change it |
| Via | Another program, installed skill or linked service is needed |
| — | No corresponding action offered |
| Ø | None of the three has a direct, general-purpose action for it |

**Talk** means `pai-mind` answering a person. **Thinking** means `pai-thought` taking an autonomous step. **Agent** means the worker reached through `pai-tasks`, using the lamp's exposed tools. A paired computer may have additional tools of its own.

File references below are relative to `os/crates/<program>/src/`, with `.rs` omitted. `record.md` is under `os/deploy/robots/lamp/thought/`.

## 1. Timers, reminders and alarms

| # | Person's request | Talk | Thinking | Agent | What goes wrong on the other route · evidence |
|---|---|---|---|---|---|
| 1 ★ | Cancel all my timers | List, then `cancel_reminder` for each accessible ID | Context only | Can list, can cancel only timers created by this job | The agent can see the timers and still get `not_yours` for every one. No atomic cancel-all operation. `schedule/tools:394–416,457–481,1295–1304` |
| 2 ★ | Cancel the tea timer | `cancel_reminder` | Context only | Own job's timer only | The person's timer and even a previous job's timer can be refused. `schedule/tools:479–480,1065–1068` |
| 3 ★ | Give the eggs two more minutes | `change_timer` with signed `more_seconds` | — | Own timer only | Same ownership refusal. `schedule/tools:815–840`, `msgs/timer_tool:16–82` |
| 4 ★ | Make that ten minutes instead | `change_timer` with `left_seconds` | — | Own timer only | The agent needs the ID and permission even when the preceding exchange makes the target obvious. `schedule/tools:815–840` |
| 5 ★ | Snooze that for five minutes | `snooze_reminder` | — | Own due reminder only | A ringing reminder belonging to the person can be refused. `schedule/tools:562–574` |
| 6 ★ | Move tomorrow's reminder to six | `move_reminder` | — | Own reminder only | Permission limits apply. Some interval reminders cannot be moved this way. `schedule/tools:645–652,737–757` |
| 7 ★ | Leave out today's water reminder | `skip_reminder` | — | — | The agent's timer interface has no skip operation. Cancelling the series is a different result. `schedule/tools:37–95,737–757`, `msgs/timer_tool:16–82` |
| 8 ★ | Put today's reminder back | `skip_reminder` with `restore` | — | — | Restore works for one specified occurrence. `schedule/tools:37–95` |
| 9 ★ | No reminders this week | Skip the applicable dates or through a date | — | — | An agent could remove whole series or report that it cannot help. `schedule/tools:37–95` |
| 10 | What timers are running? | `list_reminders` and upcoming context | Upcoming context | `timer` list | Visibility differs between the three. The talk's direct list call also lacks the identity supplied on mutations. `mind/acts:1379–1383`, `schedule/tools:392–415,1041–1044` |
| 11 | Set a timer for ten minutes | `set_timer` | `timer` with seconds and label, for its own purposes | `timer` set | All three have an operation. Thinking is expressly told to leave a person's request to Talk. `record.md:21,26`, `act/lib:3214–3222` |
| 12 | Remind me at four | `set_reminder` | No absolute-time reminder action | `timer` set at a time | Thinking's `intention` does not itself register a scheduled wake-up. `thought/record:173–185`, `thought/stream:4015–4087` |
| 13 | Remind me every weekday | `repeat_reminder` | — | Daily or weekly timer options | The agent can create a recurrence but cannot subsequently manage someone else's recurrence. `schedule/tools:245–289`, `msgs/timer_tool:16–82` |
| 14 ★ | Wake me at seven | Schedule with `wake` | — | No corresponding wake option | An ordinary scheduled notification does not establish the requested wake behaviour. `schedule/tools:245–289`, `msgs/timer_tool:16–82` |
| 15 ★ | At six, tell me tomorrow's weather | Schedule work for the lamp through `yours` | Intention only | Can arrange its limited timer | A reminder label alone does not perform the future lookup. `mind/yours:27–44,61–85`, `schedule/tools:245–289` |
| 16 Ø | Remind me when I get back | No general arrival-triggered reminder | May notice the return and remember an intention | No durable arrival trigger | Nothing binds an arbitrary reminder reliably to the person's next arrival. `thought/record:173–185`, `schedule/tools:37–95` |

There are **two different meanings of `yours`** in this part of the system.

- In `mind/yours:27–44`, it describes whether the lamp is to perform the work when the reminder comes due.
- In `schedule/tools:1295–1304`, it describes whether the calling job created the reminder.

A person has no reason to expect either distinction.

## 2. Quiet, stopping, privacy and power

| # | Person's request | Talk | Thinking | Agent | What goes wrong on the other route · evidence |
|---|---|---|---|---|---|
| 17 ★ | Stop talking | `stop` | Can choose silence | `stop` withdraws this job's actions | Agent stop has narrower authority than the person's spoken stop. `mind/acts:749–755,1098–1104`, `control/tools:815–842` |
| 18 ★ | Stop doing that | `stop` for current activity | Can cease its own behaviour | Own job only | None of these automatically cancels a named timer or every background job. `mind/acts:749–755` |
| 19 ★ | Be quiet for an hour | `from_now_on` with an end time | Reads applicable wishes | — | Stopping the current utterance leaves later unsolicited speech possible. `mind/acts:765–789,899–908` |
| 20 ★ | You can talk again | `not_any_more` for the standing wish | Context | — | The agent cannot withdraw a remembered wish. `mind/acts:791–798` |
| 21 ★ | Go to sleep | `go_to_sleep` through the gate | May fold or rest | — | A resting pose does not establish the sleep gate. `mind/acts:1109–1117`, `msgs/robot_tools:179–188` |
| 22 ★ | Mute yourself | Volume mute setting | — | — | Quiet behaviour, output mute and sleep are separate operations. `msgs/setting:91–176` |
| 23 Ø | Turn the microphone physically off | No dedicated hardware privacy switch function | — | — | The voice and gate controls cannot certify that the microphone has stopped capturing. `msgs/setting:65–74` |
| 24 ★ | Don't watch my desk | `watching_desk` setting | Receives observations when available | — | The agent cannot switch the setting. The setting governs observation features. `msgs/setting:193–225`, `setup/settings:104–152` |
| 25 Ø | Switch the camera completely off | No complete camera shutdown function | — | — | Explicit picture requests have their own path. Desk watching off does not prove the camera is physically disabled. `mind/see:64–74`, `mind/lib:4664–4666` |
| 26 ★ | Don't read faces or expressions | Relevant observation settings | — | — | Agent has no setting mutation tool. `msgs/setting:193–225`, `setup/settings:104–152` |
| 27 ★ | Stop sending usage reports | `usage_reports` off | — | — | An agent can inspect status but cannot change reports. `mind/acts:1867`, `setup/settings:161–182` |
| 28 Ø | Turn usage reports back on | Directs person to the app | — | — | Deliberately requires the app. `mind/acts:1867` |
| 29 | Get ready for me to unplug you | Via installed `prepare_to_unplug` skill | Via eligible skill | No general power tool | Preparation can be performed if the skill is available. `skills/prepare-unplug/skill.toml:5–14,35` |
| 30 Ø | Power off or restart | — | — | — | Preparing to unplug and sleeping do not provide a general system shutdown or reboot command. `control/tools:283–343`, `mind/acts:716–856` |

## 3. Light, speech and movement

| # | Person's request | Talk | Thinking | Agent | What goes wrong on the other route · evidence |
|---|---|---|---|---|---|
| 31 ★ | Turn the light on and leave it on | `light`, without temporary duration | Temporary `light` | Timed `light` | The other two can produce the right initial appearance and then restore the previous light. `light/jobs:106–144,392–408`, `record.md:20`, `msgs/robot_tools:107–155` |
| 32 | Turn the light off | `light` | Temporary `light` | Temporary `light` | Duration and restoration differ. Same references as above. |
| 33 | A little brighter or darker | `light` relative adjustment | Timed adjustment | Timed adjustment | A temporary change can be mistaken for the person's new reading light. `light/jobs:106–144` |
| 34 | Set brightness to three | `light`, levels 1–5 | Timed level | Timed level | All can show the level, with different persistence. `record.md:20`, `msgs/robot_tools:107–155` |
| 35 | Make it green, warmer or cooler | `light` | Timed `light` | Timed `light` | All have colour controls. Their duration contracts differ. `light/jobs:106–144` |
| 36 | Make the light breathe for a minute | Light pattern and duration | Parser accepts patterns, ordinary prompt omits them | Pattern and duration | Thinking may never discover the capability. `thought/record:292–329`, `record.md:20`, `msgs/robot_tools:107–155` |
| 37 | Shine the light on my book | Via `point-light` if installed | Look or attend, no guaranteed illumination target | Look and light separately | Looking toward an object alone does not guarantee the beam reaches it. `skills/point-light/skill.toml:1–11` |
| 38 ★ | What brightness are you on? | Light context | Light context | General status lacks light level | Agent can change the light without receiving the same current light state. `mind/lib:817`, `thought/stream:2864`, `msgs/status:112–150` |
| 39 ★ | Speak louder or softer | `set_setting` volume | — | Status only | The agent has no volume writer. `msgs/setting:91–176`, `control/tools:426–470` |
| 40 ★ | Set your volume to forty | Volume 0–100 | — | Status only | Same gap. `msgs/setting:91–176` |
| 41 ★ | Speak a little slower | Speech speed setting | — | — | General agent status also omits speech speed. `msgs/setting:91–176`, `msgs/status:112–150` |
| 42 ★ | Change your voice | Installed voice choice | — | Status only | An unavailable voice cannot be selected. The agent cannot select an available one either. `msgs/setting:91–176` |
| 43 ★ | Speak Vietnamese or Spanish | Language setting | — | Status only | Eight supported languages in the setting contract. A translated answer alone leaves the setting unchanged. `msgs/setting:91–176` |
| 44 | Dance, nod or do a named act | `act` from loaded library | `act` from its list | `move` from library | All three can request library moves. Availability depends on the loaded library. `mind/acts:716–725`, `record.md:18`, `control/tools:351–393` |
| 45 | Stand up, lower yourself, sit down | `set_pose` | Stand, fold or shift | `move` with posture | The three vocabularies and persistence differ. `mind/acts:738–746`, `record.md:18`, `msgs/robot_tools:62–104` |
| 46 | Look left or at the desk | `look` | `look` | `look` | Agent returns a fresh picture. Talk's turn and picture are separate operations. Thinking sees it in a later moment. `mind/see:35–74`, `record.md:19`, `control/tools:734–760` |
| 47 | What do you see? | `see` | Current observations and later picture | `see` | A stored observation can be stale. Talk and the agent have explicit picture requests. `mind/see:35–74`, `control/tools:734–760` |
| 48 | Look at that person or object | Look plus visual information | `attending` directs the head | Directional look and picture | Thinking has a natural targeting action that the other interfaces do not expose in the same form. `record.md:18–19`, `thought/record:153–227` |

## 4. Remembering, wishes, names and faces

| # | Person's request | Talk | Thinking | Agent | What goes wrong on the other route · evidence |
|---|---|---|---|---|---|
| 49 ★ | Remember that my spare key is in the drawer | `remember` | May keep a journal event | Receives selected job context | Neither an agent's notes nor the thinking's diary establishes the person's requested remembered fact. `mind/acts:758–762`, `record.md:24`, `tasks/handover:42–109` |
| 50 ★ | What did I tell you yesterday? | Recall with words and dates | Selected history | Selected handover only | The agent has no general recall tool. `mind/remembered:249–259`, `control/tools:283–343` |
| 51 ★ | Actually it is the bottom drawer | `correct` | — | — | Appending another observation can leave conflicting facts. `mind/acts:800–815` |
| 52 ★ | Forget what I said about the party | `forget` with matching words | — | — | An agent can omit the fact from its answer but cannot erase it from the lamp. `mind/acts:817–830` |
| 53 ★ | Forget everything about me | Confirmed `forget_everything` | — | — | Conversations, wishes and other records have an erasure path. Face and name have separate treatment. `mind/forget_me:27–56,65–94,107–148` |
| 54 ★ | Call me Annie | `from_now_on` | Reads standing wish | — | A nickname in a job or journal does not establish the form of address. `mind/acts:759–789` |
| 55 ★ | Always answer in one sentence | `from_now_on` | Reads applicable wishes | — | A single short answer does not save the preference. `mind/acts:765–789` |
| 56 ★ | You can stop doing that from now on | `not_any_more` | — | — | Stopping current activity leaves the wish standing. `mind/acts:791–798` |
| 57 ★ | Keep that between us | `from_now_on` with `between_us` | No equivalent person-directed write | — | A conversational promise from the worker does not establish the privacy attribute. `mind/acts:783–785` |
| 58 ★ | Remember my face | Consent-gated face operation | Can observe | Can request a picture | Seeing someone does not enrol them. `msgs/robot_tools:221–266` |
| 59 ★ | That's the wrong name for my face | Face-name confirmation path | — | — | Changing the nickname or a remembered fact can leave the face identity unchanged. `msgs/robot_tools:221–266` |
| 60 ★ | Forget my face | `forget_face` | — | — | General journal deletion is insufficient. `msgs/robot_tools:221–266`, `mind/forget_me:107–148` |
| 61 ★ | Don't keep my face photo | `keep_photo_face` preference | — | — | Separate from recognition, expression watching and general memory. `msgs/robot_tools:221–266` |
| 62 ★ | Don't tell others I was here | Person-specific presence setting | Receives allowed context | — | A generic wish for secrecy need not change the presence-sharing setting. `msgs/setting:193–225` |
| 63 Ø | Let me wake you by a different name | Can discuss forms of address | — | — | No general wake-word replacement in these offered functions. `mind/acts:759–789`, `msgs/setting:65–74` |

## 5. Looking things up, accounts and communication

| # | Person's request | Talk | Thinking | Agent | What goes wrong on the other route · evidence |
|---|---|---|---|---|---|
| 64 | What's the price today? | `web_search` | `web_search`, result in later moment | `web_search` | All can search. Thinking is told to include the date and place explicitly. `mind/search:55–74`, `record.md:27`, `control/tools:407–421` |
| 65 | What's the weather here? | Search with configured local area where available | Must supply place | Query only | The agent and thinking may lack the local anchor available to Talk. `mind/search:55–74` |
| 66 ★ | What time is it in Tokyo? | `the_time` with time zone | Local clock context | Local timestamp or search | The other routes lack the same dedicated conversion function. `mind/time:48–58,87–108`, `tasks/handover:51–57` |
| 67 ★ | What day is the fifteenth? | `the_calendar` | Date context | Compute or search | Talk has dedicated calendar arithmetic. `mind/time:87–108` |
| 68 | What's on my calendar? | Via calendar skill | Eligible named skill or offer | Linked account read with grant | `the_calendar` alone cannot see appointments. `skills/calendar/SKILL.md:8–16,30–40`, `services/reads:322–346` |
| 69 | Put a meeting on my calendar | Via calendar skill | Eligible skill or offer | `account_change` with consent | Missing account, skill grant or confirmation blocks the write. `control/tools:535–585`, `services/writes:123–141` |
| 70 | Move or cancel a meeting | Via calendar skill | Eligible skill or offer | Authorised event update or deletion | A lamp reminder and a calendar event are managed separately. `services/writes:123–152` |
| 71 | Read my new mail | Via mail skill | Eligible skill or offer | Granted account read | Requires a supported linked account. `skills/mail/SKILL.md:8–16`, `services/reads:413,587–607` |
| 72 | Find an email or attachment | Via mail skill | Eligible skill or offer | Granted account search and read | A general web search has no access to the mailbox. `services/reads:413,587–607` |
| 73 | Send an email | Via mail skill | Eligible skill or offer | Account write with readback and consent | Agent must have the right service grant and an attributable request. `control/tools:535–585`, `services/writes:180–205` |
| 74 | Draft an email for later | Via supported mail integration | Offer | Depends on account implementation | Draft support differs across the mail backends. `skills/mail/SKILL.md:38–46`, `services/writes:180–205` |
| 75 Ø | Send a text or call somebody | No stock universal phone or SMS tool | — | No stock phone or SMS tool | A separately installed program or paired computer could add capability. `control/tools:283–343`, `update/install:315–348` |
| 76 | Find a document in my account | Via suitable skill or computer | Eligible skill or offer | Granted service or computer | A connected account alone does not grant every job access to its files. `control/task_yes:240–265`, `services/mcp_server:75–94,143–170` |
| 77 | Which accounts are connected? | `status` | Limited context | `status` | Both can inspect account availability. An account being listed doesn't prove a particular job can use it. `mind/status:31–44,66–85`, `control/tools:426–470` |

## 6. Skills, jobs, connected computers and the shop

| # | Person's request | Talk | Thinking | Agent | What goes wrong on the other route · evidence |
|---|---|---|---|---|---|
| 78 ★ | What skills do you have? | Installed skill functions and page descriptions | Its eligible named tasks | Only granted tools and supplied context | An agent's available tools are a poor inventory of the whole lamp. `mind/acts:841–845`, `mind/tasks:290–340`, `thought/stream:1087–1127` |
| 79 ★ | Turn the reminders skill off | `turn_skills` when offered | — | — | Cancelling a scheduled reminder or stopping a job leaves the skill enabled. `mind/acts:469–515,585–643` |
| 80 ★ | Turn that skill back on | `turn_skills` | — | — | Agent cannot re-enable a disabled skill. Same references. |
| 81 ★ | Leave that skill off until tomorrow | `off_until_tomorrow` | — | — | A standing behavioural wish is different from the skill's actual enabled state. `mind/acts:585–643` |
| 82 | Start a skill | Named function, `run_skill` or `start_skill` | Direct for eligible named tasks | Executes the assigned skill | The action surface depends on the installed skill type. `mind/acts:728–736,841–845`, `mind/tasks:290–340`, `thought/stream:4091–4147` |
| 83 ★ | Stop a skill that's running | Skill-specific stop or task cancellation | No general stop-skill action | Own work only | There is no single operation guaranteed to terminate every kind of skill. `mind/tasks:755–831`, `skills/sit-back/skill.toml:15–19` |
| 84 ★ | Make me a new skill | `make_skill` when task support is present | Can offer work | Performs assigned creation work | The agent does not own the general installation and management interface. `mind/tasks:353–431,513` |
| 85 ★ | Remove a skill I made | `remove_skill` | — | — | Turning it off leaves it installed. `mind/tasks:353–431` |
| 86 | Run this skill every weekday | `start_skill` with schedule | May start an eligible task | Executes when assigned | Ordinary agent timer tools cannot express every scheduled skill operation. `mind/tasks:290–340,353–431` |
| 87 | Have my computer work on this | `start_agent_task` with eligible destination | Normally offers it for confirmation | Executes locally or remotely | The thinking's ordinary `task` becomes an offer. Only eligible named tasks start directly. `thought/record:471–485,537–540`, `mind/tasks:290–340` |
| 88 ★ | Send future work to my laptop | `work_goes_to` setting | — | — | Sending one job there need not change the default destination. `msgs/setting:193–225` |
| 89 ★ | How's that job going? | Open work context | Some work context | Knows its own work | An individual worker cannot generally inspect the whole job queue. `mind/begun:879–895`, `thought/stream:2924–2933` |
| 90 ★ | Read me the result again | `read_work` when offered | Limited context | Own result | Talk receives the reading function only when a readable result is available. `mind/work:31–40`, `mind/begun:1015–1017` |
| 91 ★ | Cancel the job you started | `stop_agent_task` for supported local work | — | Own actions only | Several jobs require disambiguation. Remote cancellation isn't generally available through this path. `mind/tasks:755–831,937–960` |
| 92 | What do you need from me to finish? | Handles outstanding questions | Can propose an offer | `ask_person` | The worker can ask a question, but the returned answer has to reach the correct outstanding job. `control/tools:596–608`, `mind/begun:1051–1068` |
| 93 ★ | Connect my computer | `sign_in_computer` with code and approval | — | — | The agent cannot grant itself a connection. `mind/sign_in:24–36` |
| 94 | Which computer is connected? | `status` | Limited context | `status` | Status is available. Changing connections requires a separate flow. `mind/status:31–44`, `control/tools:426–470` |
| 95 | Open an installed app | Advertised `start_app` or app functions | No general launcher | Depends on its tools | Only registered and offered programs can be launched this way. `mind/app_phrases:18–24,54–76,106–148` |
| 96 | How do I use this app? | `app_help` when advertised | — | Depends on supplied information | A running app may advertise additional functions. `mind/app_phrases:106–148`, `mind/begun:1038–1049` |
| 97 Ø | Install something from the shop | App flow | — | No general shop installer | The shopping and installation path belongs to the app. `cloud/answer:978–1008,1030–1035` |
| 98 Ø | Publish or share my skill in the shop | App flow | — | No general publishing tool | Making a personal skill does not publish it. `cloud/answer:978–1008,1030–1035` |
| 99 Ø | Change your home location or time zone | App configuration | — | — | Talk can use these facts where available. The direct setting menu does not provide general changes to them. `msgs/setting:65–74`, `mind/time:48–58` |

## Where the descriptions disagree with the code

| Place | What the model is led to believe | What the program actually allows | Smallest mend |
|---|---|---|---|
| `msgs/robot_tools:343–374`, `schedule/tools:1295–1304` | The agent can list, change and cancel timers | Mutation requires creation by the same job | Put the ownership boundary in the timer tool description and return it as structured capability information with each listed timer. |
| `control/tools:652–719`, `schedule/tools:1065–1068` | A job acting for the person has the person's scheduling authority | It carries a person identifier but receives neither ownership nor room-wide authority | Preserve that boundary. Return the unperformed operation and target IDs to the person's Talk route. |
| `mind/acts:1379–1383`, `act/lib:2967–2974,3258–3260` | The talk can list what it can change | Listing and mutation construct different caller information | Use the same authorised caller for the list and the mutation. |
| `mind/yours:27–44`, `schedule/tools:1295–1304` | `yours` has one intelligible meaning | It means future work for the lamp in one place and ownership by a job in another | Give these facts separate field names. |
| `msgs/robot_tools:269–280,343–374,379–434`, `record.md:18–28` | The shared catalogue suggests Thinking has broad robot capabilities | Its ordinary record parser and prompt expose a much smaller action set | Generate the model-facing capability inventory from the actual dispatchable actions for that caller. |
| `thought/record:471–485,537–540`, `mind/moment:290–301,1352–1357` | Handing a task to the voice provides the voice's normal functions | An autonomous offer follows a restricted path. It cannot simply use all personal functions | Carry the original addressed request and its authorisation into the normal Talk decision when one exists. |
| `mind/owed:396–421` | A failed job is a useful answer about what the lamp can do | The returned status describes what that particular worker managed | Preserve failure scope, completed effects and unperformed parts as separate facts. |
| `record.md:20`, `light/jobs:392–408`, `msgs/robot_tools:107–155` | A request to change the light has equivalent effects through each route | The restoration and duration contracts differ | Include persistence and restoration in each capability description and completed effect. |
| `mind/status:31–44`, `msgs/status:112–150`, `control/tools:426–470` | Status tells a worker the lamp's current settings | Light and speech speed are missing from the general status result | Supply the actual current value and whether this caller can change it. |
| `mind/begun:999–1079`, `control/tools:283–343` | The presence of a function somewhere in the lamp implies it is available now | Tools depend on the turn, permissions, installed skills, accounts and running programs | Carry the available operation, its executor and its current prerequisites together. |

## The three changes I would make first

**1. Return a refusal to the program that can still fulfil the request.** For the timer incident, keep the agent's restrictions. Its result should establish that the timers exist, which ones it changed, which it lacked authority to change and why. The original authorised request can then reach Talk, which can inspect the current list and act on the remaining eligible timers. Check the resulting list before claiming that all were cancelled.

**2. Give the three programs one accurate description of available actions.** Each operation needs its executor, caller permissions, prerequisites, target scope and duration where relevant. The model should receive the subset that is genuinely available for its current turn. Today those facts are scattered across shared declarations, handwritten prompts, tool construction and execution checks.

**3. Keep the result of the person's request separate from the result of a worker's attempt.** A worker failing to cancel a timer, a service lacking permission, a missing account, an unavailable program and a genuinely unsupported operation are five different facts. Talk needs that distinction before it can give the person an accurate answer.

The principal finding is that **the lamp already has many of the actions it risks denying**. The missing capability is often getting an authorised request back to the program that owns the action, with enough information to finish it once.
