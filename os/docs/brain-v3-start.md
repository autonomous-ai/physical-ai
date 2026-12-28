# Brain v3 · Start here

**Start with ten minutes in your own language.** Talk to the lamp as you normally would. Write down three things it got wrong. Tell us what happened on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006) in your own words. Leave out names, quotes, recordings and addresses. No template needed.

Develop from **`first/brain-v3`**. Live with **`first/brain-v3-lamp`**, the version the project lead (PM) has tried on the team's lamp. While you arrange voice access, the laptop can answer from a script.

[Own lamp](#3-on-your-own-lamp-optional) · [How it works](#4-follow-one-question) · [Free to take](#5-pick-something-to-improve) · [First pull request](#6-send-your-first-pull-request)

## 1. Get a lamp on your laptop

On macOS or Linux, [Git LFS](https://git-lfs.com/) brings down the robot model. [Docker](https://docs.docker.com/get-docker/) runs the lamp in a container. Start Docker Desktop on a Mac. Check both **before** the big download. [No Docker? Use Rust and `alone.sh`](brain-v3-try.md#without-docker).

```sh
git lfs version
docker info
```

Once both work, start in your home folder. Allow about 25 minutes for the first build.

```sh
cd "$HOME"
git lfs install
git clone --single-branch --branch first/brain-v3 https://github.com/autonomous-ai/physical-ai.git
cd physical-ai
os/tools/virtual-lamp-docker.sh --build --brain
```

Open the printed localhost address. You should see a 3D lamp. Click the page to enable sound. Leave this terminal running. In a **second terminal**, enter the same checkout and type a line for the lamp.

```sh
cd "$HOME/physical-ai"
os/tools/virtual-lamp-docker.sh sim people 1
os/tools/virtual-lamp-docker.sh sim hear "Hey Lamp, set a timer for one minute"
```

With no key, listen for **“One minute, starting now.”** That checks the path from typed words to speech. [Check the timer separately](brain-v3-try.md#five-things-to-try). Without a key the script answers most other questions with “Sorry, could you say that again?”

## 2. Have a conversation

**Ask your team's human lead privately for the relay key. Never get it from an agent or give it to one.** The relay connects the virtual lamp to speech and language services online. Your own lamp needs no team key.

In the first terminal, stop the virtual lamp with Ctrl-C. Run these yourself. Enter the key only at the prompt. Keep it out of chat, Git and issues. The launcher reuses the local image you built.

```sh
os/tools/virtual-lamp-docker.sh keys set relay
os/tools/virtual-lamp-docker.sh --brain
```

Open the new link, wear headphones, click for sound and allow microphone access for conversation. Say “Hey Lamp” and ask about something you care about. Try a follow-up. [Watch what happened](brain-v3-try.md#watch-the-lamp).

## 3. On your own lamp (optional)

**The arm moves by itself. Don't put a hand on its head or in its way while it moves.** Stay at least a metre beyond the arm's full reach, even when it is still. It can start without warning, fold and stand again during a switch.

Wait for the PM to [open the trial on #13006](https://github.com/autonomous-ai/physical-ai/issues/13006) and check the [trial prerequisites](../tools/brain-v3-arm/README.md). You need access to GitHub Actions and SSH by key as `orangepi` on your own lamp.

Find your lamp in your router’s connected devices. Replace `lamp-XXXX` in all three commands with its **hostname** (for example `lamp-7071` or `lamp-7071.local`) or **IPv4 address**. Leave out any SDK nickname or port. Check the lamp and build before confirming. Press Enter to cancel.

```sh
os/tools/brain-v3-arm/on-my-lamp.sh on lamp-XXXX
os/tools/brain-v3-arm/on-my-lamp.sh check lamp-XXXX
os/tools/brain-v3-arm/on-my-lamp.sh back lamp-XXXX
```

The trial uses the build’s motor program and acts together with your lamp’s own calibration. If the motor service is stopped or masked, `on` leaves it alone. If it stops during the switch, follow the message and use `back` to return to the installed software.

- `on` uses the tested build with all regular moves available. Only the six new dances are withheld. The first switch saves a private backup on the lamp. Mute stays as set.
- `check` verifies the running motor and act programs without asking the arm to move.
- `back` returns to the installed software with the arm on. If the motor service stopped during the trial, it stays down for inspection.

Restarting also ends the trial. Both ways keep data changes. Older software may set newer files aside. Going back does not restore the backup.

## 4. Follow one question

[Trace a spoken answer](voice-path.md) from the microphone to the speaker, including the names you may see in older logs.

“Are you standing?” goes from `pai-hear` to `pai-mind`. The mind can answer because `pai-posture` reads the joints and `pai-world` shares the result. This shared account of who is there and what is happening is called `world/state`.

```text
  hearing · eyes · touch · air · posture · memory
                         ↓
                     pai-world
                   ↙           ↘
        pai-thought             pai-mind
       what to do next          who spoke to me and what to say
                   ↘           ↙
                      pai-act
                         ↓
            voice · arm · ring · skills · jobs
```

A **turn** gives one request use of an output. A greeting and an answer both want the voice, so only one speaks at a time. A **hold** can make the greeting wait while you talk. The [bus](bus.md) carries messages between programs. The [contract](brain-v3-contract.md) says who can send them, what each field means and how long it stays true. [Find a program and its builder](brain-v3-owners.md#whom-to-ask).

## 5. Pick something to improve

After those three observations, check [the PM's list and contacts](https://github.com/autonomous-ai/physical-ai/issues/13006#issuecomment-8124476789) and the latest claims on the issue.

- [Skills and their scores](https://github.com/autonomous-ai/physical-ai/blob/007fcdd4d31bfb2afce6279e39e6743dfcbf4444/skills/README.md#skills-at-2230) · `meal-check`, `rest-your-eyes`, `look-for-things`, `light-scenes`, `act-it-out`, `who-was-here`, `guard-mode`, `stuffy-air`, `dusty-air`, `tomorrows-plan`.
- [Acts marked free](https://github.com/autonomous-ai/physical-ai/blob/d54388502d692c9be7abb42539bb8dd7eac2f6eb/os/acts/README.md#the-24-that-are-made-this-way) · Choose a movement someone else can recognise without knowing its name. Use [the team's current instructions](https://github.com/autonomous-ai/physical-ai/tree/first/brain-v3/os/acts) when building it.
- Bring an idea of your own for a skill or an act. Leave mail, calendar, unplugging, smoke, the pause, move and pose with their current builders.

Claim one piece on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006). For example, “I'm taking meal-check. Quiet, I'll check when it offers food and when it leaves people alone.”

Find the missing fact or action. If the lamp keeps asking about dinner after you ate, find out whether it knows you ate. An arbitrary delay hides the mistake. A timer you actually asked for is fine. [Design rules](design-rules.md) · [Your first program](brain-v3-first-program.md)

## 6. Send your first pull request

[Follow the commands](brain-v3-teams.md#7-your-first-pull-request) to branch, test and open a PR into **`first/brain-v3`**. [Merged example #13014](https://github.com/autonomous-ai/physical-ai/pull/13014) put the bus reader in the virtual lamp. The “lampOS review gate” applies to `main` only.

Ask another builder to read your exact commit on [#13006](https://github.com/autonomous-ai/physical-ai/issues/13006). Read one in return. **first-hey** assigns contract numbers and joins approved work into Brain v3 once its checks pass. The **PM** coordinates the work and the real lamp trials.
