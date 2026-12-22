# vol80.sh ID — on lamp-ID as root (bash -s -- ID): the USB speaker at 80% at every boot; refuses another lamp
ID=$1; [ "$(hostname)" = "lamp-$ID" ] || { echo "this is $(hostname), not lamp-$ID"; exit 1; }
cat > /etc/systemd/system/speaker-80.service <<'U'
[Unit]
Description=USB speaker (device_micro1) at 80% at every boot
After=sound.target alsa-restore.service
[Service]
Type=oneshot
ExecStartPre=/bin/sh -c "for i in $(seq 60); do [ -e /proc/asound/device_micro1 ] && exit 0; sleep 0.5; done; exit 0"
ExecStart=/usr/bin/amixer -q -c device_micro1 sset Speaker 80% unmute
[Install]
WantedBy=multi-user.target
U
systemctl daemon-reload
systemctl enable --now speaker-80.service
alsactl store
amixer -c device_micro1 sget Speaker | tail -1
systemctl is-enabled speaker-80.service
sync
