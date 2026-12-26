"""What the SDK no longer offers: read by gen.py (the pages, libraries, catalogs) and bridge_names.py (the
libraries' old-name pairs)."""

# Topics pai-msgs still declares but the SDK no longer offers, since no lamp
# sends them (the CHANGELOG says so): no page, library, catalog or MCP list
# names them. One that pai-msgs stops declaring stops the run, to be taken out.
RETIRED = {
    "robot/did": "pai-skills stopped publishing it (#12031); it stayed on the lamp anyway",
    "apps/remember": "pai-control always refused it; an app's memory will be a call to pai-memory as a named caller",
    "apps/remembered": "the answer to apps/remember, which pai-control always refused",
    "voice/remarked": "no lamp program publishes it",
    "voice/turn_accounting": "off in every unit",
    "expression/light": "no lamp sends it since #12043; the ring's light is light/drawn",
    "attention/addressed": "the voice stopped publishing it when pai-policy, its one reader, was removed (#11999)",
    "goals/set": "pai-policy, its one reader, was removed (#11999)",
    "goals/state": "pai-policy, its one writer, was removed (#11999)",
    "addon/proposal": "pai-addons, its one reader, was removed, and add-ons don't run (#11935)",
    "addon/decision": "pai-addons, its one writer, was removed (#11935)",
    "addon/ask": "pai-addons, its one writer, was removed (#11935)",
    "mood/nudge": "pai-addons, its writer, and pai-mood's reader were removed (#11935, #11957)",
    "voice/arrival": "no lamp program publishes it, and its last readers went with #12013",
    "voice/activity": "the old voice alone said it, and it is gone",
    "voice/camera_permit": "the old voice alone said it, and it is gone",
    "voice/decision": "the old voice alone said it, and it is gone",
    "voice/exchange": "the old voice alone said it, and it is gone",
    "voice/link": "the old voice alone said it, and it is gone",
    "voice/playout": "the old voice alone said it, and it is gone",
    "voice/privacy": "the old voice alone said it, and it is gone",
    "voice/progress": "the old voice alone said it, and it is gone",
    "voice/sentence": "the old voice alone said it, and it is gone",
    "voice/sound": "the old voice alone said it, and it is gone",
    "voice/stt": "the old voice alone said it, and it is gone",
    "voice/timing": "the old voice alone said it, and it is gone",
    "voice/tone": "the old voice alone said it, and it is gone",
    "voice/turn": "the old voice alone said it, and it is gone",
    "voice/turn_record": "the old voice alone said it, and it is gone",
    "voice/turn_time": "the old voice alone said it, and it is gone",
}
