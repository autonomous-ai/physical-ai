# Trial: two lamps (29 Dec)

For the trial build alone, not the product. Build: `cargo build --release -p pai-lamps` for ARM64 (it is in no package).

On each lamp: the binary to `/opt/pai/lamps-trial/pai-lamps`, `pai-lamps.service` to `/etc/systemd/system/`, then
`systemctl daemon-reload && systemctl enable --now pai-lamps`. The name the other lamp sees is the host name; the two must differ.

Off again: `systemctl disable --now pai-lamps`, remove both files, `systemctl daemon-reload`.

Not checked: the unit on a lamp, a firewall in the way of UDP 7756, the two lamps' network.
