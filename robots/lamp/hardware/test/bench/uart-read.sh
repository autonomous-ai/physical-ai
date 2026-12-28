#!/bin/bash
# uart-read.sh — what the tmux session uart-lamp runs (uart-test.sh makes it): reads the USB serial adapter on this Mac at 115200, whatever lamp it is
# on, as soon as it is plugged in and again after it was pulled out. Every byte goes to a log. Only one program can have the adapter at a time.
export PATH=/opt/homebrew/bin:$PATH; mkdir -p ~/logs/uart-lamp
L=${UART_LOG:-$HOME/logs/uart-lamp/uart-$(date +%Y%m%d-%H%M%S).log}
clear; echo "Lamp UART: pin 8 = lamp TX, pin 10 = lamp RX, any GND. 115200 8N1. Log: $L"
echo "Leave: Ctrl-b d.   Quit: Ctrl-t q.   No text? Press Enter: a lamp that is on shows its login line."
said=""
while :; do
  d=${UART_DEV:-$(ls -t /dev/cu.* 2>/dev/null | grep -viE 'Bluetooth|debug-console' | head -1)}; [ -e "$d" ] || d=
  if [ -n "$d" ]; then
    who=$(lsof -t "$d" "/dev/tty.${d#/dev/cu.}" 2>/dev/null | head -1)
    if [ -n "$who" ]; then
      [ "$said" = "$who" ] || echo "$(date +%T) $d is held by another program ($(ps -o args= -p "$who" | cut -c1-90)). Waiting for it."; said=$who; sleep 1; continue
    fi
    said=""; echo "$(date +%T) opening $d"
    tio -b 115200 --no-reconnect --log --log-append --log-file "$L" "$d"; rc=$?
    [ $rc = 0 ] && [ -e "$d" ] && { echo "closed. Again: bash $0"; break; }
    echo "$(date +%T) the adapter is gone. Waiting for it."
  fi
  sleep 0.2
done
exec "${SHELL:-/bin/zsh}" -l
