#!/bin/sh
# One program of the brain alone on the virtual lamp: the lamp's body, its door and its stand-ins, and this program.
#
#     os/tools/program-pages/alone.sh pai-act [pai-world ...] [-- more arguments of `pai-sim run`]
#
# pai-sim starts each part whose binary is beside it, so this builds the programs, puts the named ones alone beside pai-sim in
# a folder of their own, and starts the lamp from there. It runs until Ctrl-C. In another terminal:
#
#     pai-bus --root BUS topics          what is on the bus          (this script prints BUS and pai-bus' path)
#     pai-bus --root BUS tap TOPIC       what a program says, as it says it
#     pai-bus --root BUS pub TOPIC event|latest JSON    say it something
#
# One at a time: a second one needs a door of its own, `-- --listen 127.0.0.1:PORT`. A tap that says "no publisher is alive"
# only means that nothing was said for a few seconds.
#
# Not here: pai-voice, pai-eyes, pai-ears, pai-name, pai-stop and pai-air need a microphone, a camera, a model or a sensor,
# and pai-tasks an agent; their pages say how. Works where Rust builds: macOS or Linux.
set -eu

BRAIN="pai-act pai-attention pai-body pai-call pai-expression pai-gate pai-learn pai-light pai-mind pai-posture pai-thought pai-world"
KIT="pai-actions pai-controls pai-memory pai-schedule pai-skills"
BY_ITSELF="pai-search"

usage() { sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'; exit "${1:-2}"; }
[ $# -gt 0 ] || usage
programs="" flags="--brain" after=""
while [ $# -gt 0 ]; do
    case "$1" in
        --) shift; break ;;
        -h|--help) usage 0 ;;
    esac
    case " $BRAIN $KIT $BY_ITSELF " in
        *" $1 "*) programs="$programs $1" ;;
        *) echo "alone.sh: not one this can run alone: $1" >&2; usage ;;
    esac
    case " $KIT " in *" $1 "*) flags="--brain --kit --full" ;; esac
    case " $BY_ITSELF " in *" $1 "*) after="$after $1" ;; esac
    shift
done

os=$(cd "$(dirname "$0")/../.." && pwd)
first=$(echo $programs | cut -d' ' -f1)
lamp="${LAMPSIM:-$HOME/.lampsim}/${first#pai-}"    # short: a socket under the bus has a path of 103 bytes at most
target="${CARGO_TARGET_DIR:-$os/target}"
build="-p pai-sim -p pai-body -p pai-control -p pai-bus"
# Always the same packages: cargo picks features from the whole list, so a changing list rebuilds pai-sim each time.
build="$build -p lamp-bridge"
for program in $BRAIN $KIT $BY_ITSELF; do build="$build -p $program"; done
(cd "$os" && cargo build --locked --features pai-bus/sim-paths,pai-sim/sim-paths $build)

mkdir -p -m 700 "$(dirname "$lamp")" "$lamp" "$lamp/alone"
for old in "$lamp"/alone/pai-*; do [ ! -L "$old" ] || rm "$old"; done
for name in pai-sim pai-body pai-control pai-bus pai-bridge $programs; do
    [ ! -x "$target/debug/$name" ] || ln -sf "$target/debug/$name" "$lamp/alone/$name"
done

unset XDG_RUNTIME_DIR    # with it set, pai-sim puts the bus there instead
bus="$lamp/bus"
echo "alone.sh:$programs, on the bus $bus"
echo "alone.sh: listen with  $lamp/alone/pai-bus --root $bus topics"
if [ -z "$after" ]; then
    exec "$lamp/alone/pai-sim" run "$lamp" $flags --bin-dir "$lamp/alone" "$@"
fi
# pai-sim starts no process for these: they join its bus once it is up.
"$lamp/alone/pai-sim" run "$lamp" $flags --bin-dir "$lamp/alone" "$@" &
sim=$!
trap 'kill $sim $also 2>/dev/null || true' EXIT INT TERM
also=""
until [ -d "$bus" ]; do kill -0 $sim || exit 1; sleep 0.2; done
sleep 2
for program in $after; do
    "$lamp/alone/$program" --bus-root "$bus" & also="$also $!"
    # Its name on the bus, as pai-sim gives its own: without it no caller of a private service takes its answer.
    "$lamp/alone/pai-sim" units started "$bus" $! "$program"
done
wait $sim
