---
name: prepare-unplug
description: Cutting power can drop your arm. Only the skill can confirm readiness. If they ask whether they can disconnect your power or are about to do so, call prepare_to_unplug before saying anything else. Tell them to wait because the initial answer is not permission to unplug. Only a function call starts the fold. This protective fold is always on and cannot be disabled. It covers "I'm unplugging you now", "I'm going to unplug you", "I'll unplug you" and "turning you off". A bedtime, a light switch, another device or a quoted/example unplug sentence is different.
when: If they ask if they can disconnect your power or intend to do so, call it before speaking. Cutting power can drop your arm. Only this skill can confirm readiness.
---

# Prepare to unplug

This core skill runs only when asked. With `PAI_UNPLUG=on` on Skills, Body,
Expression and Voice, it requests the body's existing guarded fold. It never writes
servo goals, disables protections, or cuts power.

The tool acknowledges preparation immediately. The body must prove that the
folded joints are physically settled, and Expression must publish the asleep
presentation, before a separate short voice confirmation is requested. Missing,
stale, mismatched or failed evidence never authorizes that confirmation.

Preparation inhibits movement, including name calls, gestures and the
readiness speech itself, until reboot or a "never mind": the reserved
`stay_plugged_in` tool, refused unless preparation is latched, or 10
unbroken minutes Ready (`pai_skills::unplug::STAY_MIN`). The skill says it will stay before the
body, after its own checks, stands again. A failed or interrupted attempt does
not resume motors. If the body cannot confirm the fold, keep power connected and have the
operator inspect it. On a product lamp (`PAI_UNPLUG_OFF_SOCKET` set), it folds at once and the talk asks the person whether to turn off. With their yes, the confirmed fold turns the lamp off through setup's shutdown; with their no it stands up again. Without that socket it prepares the arm only and never shuts the operating system down.
