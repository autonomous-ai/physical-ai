# Trial: two lamps (29 Dec)

For the trial build alone, not the product. The ARM64 binary is the build's own `pai-lamps` (listed "optional" on this branch, so it is packaged; it has no unit among the product's).

**Before the first start of the build, on a lamp whose owner has not agreed to lose old talks:** an empty `/var/lib/pai/voice/keep-talks` (`sudo install -D -m 644 /dev/null /var/lib/pai/voice/keep-talks`). Without it the records job removes the old voice's talks older than 13 days, 10 minutes after the start.

On each lamp: the binary to `/opt/pai/lamps-trial/pai-lamps`, `pai-lamps.service` to `/etc/systemd/system/`, then
`systemctl daemon-reload && systemctl enable --now pai-lamps`. The name the other lamp sees is the host name; the two must differ.

Off again: `systemctl disable --now pai-lamps`, remove both files, `systemctl daemon-reload`.

The two lamps go on a network of their own, never the office's. The unit sets another port (7760) than lamps on lite use.

Not checked: the unit on a lamp, a firewall in the way of UDP 7760, the two lamps' network.
