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
}
