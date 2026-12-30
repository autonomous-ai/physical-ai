---
name: prepare-unplug
description: Cutting power can drop your arm. Only the skill can confirm readiness. If they ask whether they can disconnect your power or are about to do so, call prepare_to_unplug before saying anything else. Tell them to wait because the initial answer is not permission to unplug. Only a function call starts the fold. This protective fold is always on and cannot be disabled. It covers "I'm unplugging you now", "I'm going to unplug you", "I'll unplug you" and "turning you off". A bedtime, a light switch, another device or a quoted/example unplug sentence is different.
when: If they ask if they can disconnect your power or intend to do so, call it before speaking. Cutting power can drop your arm. Only this skill can confirm readiness.
---

# Prepare to unplug

This core skill runs only when asked. With `PAI_UNPLUG=on` on Skills, Body,
Expression and Voice, it requests the body's existing guarded fold. It never writes
servo goals, disables protections, or cuts power.

The skill checks the body's live report before it asks for a fold. If the
body is off, the lamp sends no fold request. If the body is off or the
fold fails, the lamp warns the person in their language:

> I couldn't fold my arm. Please keep your hands clear. My arm could drop if I lose power.

During a fold the lamp asks the person to wait. The body must confirm that the joints have settled, and
Expression and Ring must both confirm the asleep presentation for that
same request. Only then can the lamp ask about turning off.

Preparation inhibits movement, including name calls, gestures and the
readiness speech itself, until reboot or a "never mind": the reserved
`stay_plugged_in` tool, refused unless preparation is latched, or 10
unbroken minutes Ready (`pai_skills::unplug::STAY_MIN`). The skill says it will stay before the
body, after its own checks, stands again. A failed or interrupted attempt does
not resume motors. If the body cannot confirm the fold, keep power connected and have the
operator inspect it. On a product lamp (`PAI_UNPLUG_OFF_SOCKET` set), the
talk asks whether to turn off after the fold is proven. A yes requires
fresh proof again at shutdown. A no, including taking the request back
during the fold, asks the body to stand if its own checks permit it.
Without that socket it prepares the arm only and never shuts the operating system down.
