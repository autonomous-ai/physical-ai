# On a lamp: every running pai program with its options, drop-ins and switches. Addresses are left out by the sed at the end.
(
for u in $(systemctl list-units --type=service --state=running --no-legend --plain "pai-*" | awk "{print \$1}"); do
  p=$(systemctl show -p MainPID --value $u)
  c=$(sudo -n cat /proc/$p/cmdline 2>/dev/null | tr "\0" " ")
  d=$(systemctl show -p DropInPaths --value $u | tr " " "\n" | xargs -n1 basename 2>/dev/null | tr "\n" ",")
  e=$(systemctl show -p Environment --value $u | tr " " "\n" | grep "^PAI_\|^LAMP" | grep -v -i "key\|token\|secret\|pass" | tr "\n" ";")
  echo "U|$u|$c|$d|$e"
done
) | sed -E 's#https?://[^ |;]*#HOST#g'
