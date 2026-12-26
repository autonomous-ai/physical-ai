# Twenty independent face cases

[Builder 3’s cases](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8084748974) · [Run 51901373840](https://github.com/autonomous-ai/physical-ai/actions/runs/51901373840) · [Raw observations](results.json) · [Frame and message order for 9, 14 and 18](timing.json)

The scripted model chose the words and requested the tools. The tools, recognition, World, setup and recorded spoken lines ran through the virtual lamp. No physical camera or real speaker was tested. This is a test of those connections. It does not measure how a live model chooses to ask for consent.

**14 passed automatically. 15 met the expectations on the recording.** The initial scorer reported a sixth miss at 14. Messages 3282 and 3305 have the same clock reading, 422621815 µs. The first reported only sight. The second recorded the recognized face before the first greeting. The timestamp then stayed 1798192805000 on every message and on disk. The scorer compared the earlier message too. The raw verdict remains in the observations.

| Case | What happened |
| --- | --- |
| 1–5 | Asked and direct consent succeeded. Refusal, silence and deferral left the face unset and the conversation ended. |
| 6–8 | Turning away kept the face unset. Far and paired people heard the appropriate guidance before a successful second attempt. |
| **9** | **The eyes saved a bystander.** The name was spoken with scene0 present. After departure a different test vector, scene1, was visible during consent. All five frames around the consent line marked that face silent. The scripted model called remember_face. The action sent a name and a one-face request without a speaker binding. The tool succeeded and World reported the new person. The setup timestamp followed. The simulator supplies the words separately from mouth motion. This result warrants checking the product path. |
| 10–12 | The corrected name, nickname and Spanish introduction were kept under the expected names. |
| **13** | The memory tool returned not_there. The setup-only launch omitted the memory service. No face was marked. |
| 14 | An existing face on a new setup record completed the step at sight. See the message order above. |
| 15 | With setup starting on handover, an earlier known person did not mark the stranger. |
| 16 | With visits off, the face was marked and no visit was counted. |
| **17** | Virtual recognition does not support visits. A face was marked, but both paths together were untested. |
| **18** | The forget action returned cant_tell_who_asked. The scene supplied speech without a speaking face. After restart the identity and original timestamp were still there. This did not test a successful forget. |
| 19 | The lamp stopped after the yes and before the save. The restarted lamp had no face time, and the invitation was heard again. |
| **20** | The shut-slide test recorded both input lines, no reply and no face. The scene couples the camera and privacy slide. A camera-only response was not demonstrated. |

All 20 stayed in the denominator. Simulated on 6-b with the page port, the setup face change, Builder 3’s recognition track fix, and the test-only synthetic camera at 1db5b88cc4. Each restart carried the saved meeting and face store. Migration started a new meeting with an existing face store.
