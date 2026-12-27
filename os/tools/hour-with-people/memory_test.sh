#!/bin/sh
# made services: does nothing start behind a failed step, and is no failure called good? No real folder, no real service.
W=/dev/shm/pipe-fake-$$; mkdir -p $W/bin $W/lib $W/sc $W/su; : > $W/name
for k in pai-memory pai-eyes pai-schedule pai-thought pai-seen pai-skills-state pai-tasks pai-hermes pai-openclaw pai-peek; do mkdir -p $W/lib/$k; echo a > $W/lib/$k/f; done; : > $W/sc/pai-mind.service
sed -e "s#/run/pai-hour#$W/hour#g; s#/run/systemd/system.control#$W/sc#g; s#/var/lib#$W/lib#g; s#/run/pai-setup-change#$W/su#g; s#^BUS=.*#BUS=$W/bin/bus#; s#/etc/pai/person/name#$W/name#g; s#sleep 8#true#; s#    sleep 1#    true#; s#\"\$(id -u)\" = 0#1 = 1#; s#^stands() {#stands() { [ -e $W/once ] \&\& { mv $W/once $W/once-done; return 1; }; return \${BAD:-0}; }\nold_stands() {#" "$1" > $W/m.sh
cat > $W/bin/systemctl <<F
#!/bin/sh
echo "\$*" >> $W/said
case "\$*" in
 *FragmentPath*) echo $W/sc/pai-mind.service;; *MainPID*) echo 7;; *ActiveState*) echo \${STATE:-inactive};;
 *BindPaths*) [ -n "\${NOBIND:-}" ] || cat $W/sc/\$2.service.d/*.conf | sed -n 's/^BindPaths=//p';;
 *ExecCondition*) cat $W/sc/\$2.service.d/*.conf | sed -n 's/^ExecCondition=//p';;
 daemon-reload) exit \${NORELOAD:-0};;
 "list-units"*) echo "pai-mind.service x"; echo "pai-tasks.service x"; echo "pai-extra.service x";;
 "start \${FAILS:-none}") exit 1;; "start "*) echo "\$2" >> $W/started;;
esac; exit 0
F
cat > $W/bin/systemd-run <<'F'
#!/bin/sh
# runs what it is given, its words into the file named for them; CUT: ended in the middle, as by a break
while [ $# -gt 0 ]; do case $1 in StandardOutput=append:*) L=${1#*append:} ;; --setenv=*) export "${1#--setenv=}" ;; /bin/sh) break ;; esac; shift; done
echo "by systemd-run" >> $L.how; "$@" >> $L 2>&1
F
printf '#!/bin/sh\n[ -n "${PAGES:-}" ] && echo "publisher x pid=7 boot"\n' > $W/bin/bus; chmod +x $W/bin/*; PATH=$W/bin:$PATH; export PATH
t(){ echo "== $1"; : > $W/started; shift; env "$@"; echo "   ends with $?; now: $(basename $(readlink $W/hour/now 2>/dev/null) 2>/dev/null); memory started $(grep -c pai-memory $W/started), thought $(grep -c pai-thought $W/started), mind $(grep -c pai-mind $W/started), tasks $(grep -c pai-tasks $W/started), counter cleared $(grep -c "^reset-failed.*pai-tasks" $W/said) times"; }
t "reload fails" NORELOAD=1 PAGES=1 sh $W/m.sh on r0
t "systemd lacks a setting" NOBIND=1 PAGES=1 sh $W/m.sh on r0
echo Bo > $W/name; t "a name is typed in" PAGES=1 sh $W/m.sh on r0; : > $W/name
t "no pages, there and back" sh $W/m.sh on r1; ln -sfn real $W/hour/now
t "good" PAGES=1 sh $W/m.sh on r2
t "a second one" PAGES=1 sh $W/m.sh on r3
t "back, good" PAGES=1 sh $W/m.sh off
t "one doesn't stop at first" STATE=active PAGES=1 sh $W/m.sh on r4
t "a program fails to start" FAILS=pai-thought PAGES=1 sh $W/m.sh on r5; ln -sfn real $W/hour/now
t "sees the wrong folder" BAD=1 PAGES=1 sh $W/m.sh on r6; ln -sfn real $W/hour/now
t "good" PAGES=1 sh $W/m.sh on r10
t "back, the agents' program doesn't start: the mind does" FAILS=pai-tasks PAGES=1 sh $W/m.sh off
t "good" PAGES=1 sh $W/m.sh on r11
t "back, thinking doesn't start: the mind does" FAILS=pai-thought PAGES=1 sh $W/m.sh off
t "good" PAGES=1 sh $W/m.sh on r12
t "back, memory doesn't start: nobody else does" FAILS=pai-memory PAGES=1 sh $W/m.sh off
t "good" PAGES=1 sh $W/m.sh on r7; echo b > $W/lib/pai-eyes/f
t "back, a real file changed" PAGES=1 sh $W/m.sh off
t "good" PAGES=1 sh $W/m.sh on r8
t "back, one doesn't stop" STATE=active PAGES=1 sh $W/m.sh off
t "back, no pages" sh $W/m.sh off
mv $W/su $W/su-away; n=$(ls $W/sc/*/zz-zz-hour.conf | wc -l)
t "a folder isn't there" PAGES=1 sh $W/m.sh on r9; mv $W/su-away $W/su
t "off, all stands" PAGES=1 sh $W/m.sh off
: > $W/once; t "off after a break before the link turned" PAGES=1 sh $W/m.sh off
echo "ran by systemd-run: $(cat $W/hour/*.how | wc -l) times"
# the town, by the script's own lines
sed -n '/^town() {/,/^}/p' "$1" > $W/town.sh
for b in '{"name":"Example"}' '{"name":null}' '{"name":""}' '{}' ''; do printf '#!/bin/sh\necho %s\n' "'{\"topic\":\"setup/place\",\"source\":\"x\"} $b'" > $W/bin/place; chmod +x $W/bin/place; echo "town of [$b]: $(BUS=$W/bin/place; . $W/town.sh; town)"; done
echo "town when the bus is silent: $(BUS=false; . $W/town.sh; town)"
echo "(left: $W)"
