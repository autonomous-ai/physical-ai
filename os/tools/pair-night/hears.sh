# Does pai-name run from FILE and hear the microphone? For up to 100 s. Two signs, either will do: its own line of each minute has steps it
# has heard, or it heard its name. So a "Hey Lamp" said now shortens the wait.
now() { journalctl -q -o cat _SYSTEMD_INVOCATION_ID="$(systemctl show -p InvocationID --value "$unit")" 2>/dev/null; }
says() { now | grep -q -- "$1"; }
says_all() { now | tail -n 12; }
hears() {
    echo "   looking whether it hears: up to 100 s, at once if somebody says \"Hey Lamp\""
    for _ in $(seq 50); do
        sleep 2; pid=$(systemctl show -p MainPID --value "$unit")
        [ "$pid" != 0 ] && [ "$(tr '\0' '\n' < "/proc/$pid/cmdline" 2>/dev/null | head -n 1)" = "$1" ] || continue
        # "steps=0" would be a pai-name that runs and hears nothing.
        now | grep -qE 'last minute: steps=[1-9]|heard its name:' && return 0
    done
    return 1
}
# The sums of the program and the unit as the build brought them: ours are never in it.
builds_own() { sha256sum < "$N/current/pai-name"; cat "$(systemctl show -p FragmentPath --value "$unit")" | sha256sum; }
