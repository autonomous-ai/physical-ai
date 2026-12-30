# One night of the new ear beside today's

For one test lamp, by hand. Not part of any build.

It hears beside today's ear and only writes into the journal what it heard ([name.md](../../docs/name.md), "The pair beside it"). Nothing on the lamp acts by it.

1. Build this branch's `pai-name` for the lamp and lay it beside these files. `BUILD` holds the commit it was made over: it must be the build on the lamp.
2. Fetch the folder you were given onto the lamp. If it comes as a zip, unpack it into a new, empty folder, with `unzip FILE.zip -d fetched` or `python3 -m zipfile -e FILE.zip fetched`. `FOLDER` is then the folder **inside**, the one `SHA256SUMS` lies in: `fetched/NAME`.
3. **There:** `sudo ./there.sh FOLDER NUMBER`. It checks everything first, by the one number; then it lays, starts and looks whether the lamp hears. A "Hey Lamp" said meanwhile shortens the wait, else up to 100 seconds.
4. **Back:** `sudo ./back.sh`. It ends in "BACK. The lamp hears its name as before."

- **Never lay the pieces one by one.** With the unit file but without its program the restart reports no fault, and the lamp is deaf to its name. `back.sh` mends that too.
- **Back before any new build comes onto the lamp,** else this program would go on running instead of the build's.
- **Back at once** if the lamp is over 75 °C with nobody talking, or if today's ear misses a call it should have answered.
- **After the night** delete the zip and the fetched folder as well, and wherever else it lay on the way.
