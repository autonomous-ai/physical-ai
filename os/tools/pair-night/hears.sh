# Does pai-name run from FILE and hear the microphone? For up to 120 s. Two signs, either will do: its own line of each minute has steps it
# has heard, or it heard its name. So a "Hey Lamp" said now shortens the wait.
now() { journalctl -q -o cat _SYSTEMD_INVOCATION_ID="$(systemctl show -p InvocationID --value "$unit")" 2>/dev/null; }
says() { now | grep -q -- "$1"; }
says_all() { now | tail -n 12; }
hears() {
    echo "   looking whether it hears: up to 120 s, at once if somebody says \"Hey Lamp\""
    for _ in $(seq 60); do
        sleep 2; pid=$(systemctl show -p MainPID --value "$unit")
        [ "$pid" != 0 ] && [ "$(tr '\0' '\n' < "/proc/$pid/cmdline" 2>/dev/null | head -n 1)" = "$1" ] || continue
        # "steps=0" would be a pai-name that runs and hears nothing.
        now | grep -qE 'last minute: steps=[1-9]|heard its name:' && return 0
    done
    return 1
}
# What the lamp has by itself is told by what RUNS, never by a folder's name or a note of the update: a build laid by hand stands in neither.
# Ours is the last of the unit's files, so that it counts whatever else lies there.
ours=zzz-pair.conf
# Where a build laid by hand puts its own files: systemd reads it before all others, and a restart empties it. So both go together.
U=/run/systemd/system.control/$unit.service.d
# Beside /opt/pai, as such a build shows its programs another folder in that place.
Z=/opt/pai-pair-night
# Where it lay in earlier nights.
EARLIER="/opt/pai/name/models/pair /opt/pai/name/trial /run/systemd/system/$unit.service.d/zzz-pair.conf /run/systemd/system/$unit.service.d/pair.conf /etc/systemd/system/$unit.service.d/pair.conf"
starts() { systemctl cat "$unit" | sed -n 's/^ExecStart=\(..*\)/\1/p' | tail -n 1; }
runs() { sha256sum < "/proc/$(systemctl show -p MainPID --value "$unit")/exe" | cut -c1-64; }
builds_own() { runs; for f in $(systemctl show -p FragmentPath -p DropInPaths --value "$unit"); do case "$f" in */"$ours") ;; *) echo "$f"; cat "$f";; esac; done | sha256sum; }
