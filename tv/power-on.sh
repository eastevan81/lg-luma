#!/bin/sh
# Optional: open Luma at power-on when the TV comes up on an HDMI input with no picture.
# A full boot and a Quick Start+ wake both return to the last input; with the device behind it off
# the TV shows no signal and then the screen saver. An input that shows a picture is left alone.
# Switched on and off only from Luma Settings › System (or this script); never set up implicitly.
APP_ID=com.east.luma
APP_DIR=/media/developer/apps/usr/palm/applications/$APP_ID
HOOK=/var/lib/webosbrew/init.d/72-luma-power-on
PIDFILE=/tmp/luma-power-on.pid
LOG=/tmp/luma-power-on.log
UNIT=luma-power-on
# Seconds an input may take to show a picture after power-on (the AV receiver wakes by CEC).
GRACE=${LUMA_POWER_ON_GRACE:-10}

luna() { /usr/bin/luna-send -n 1 -w 4000 "$1" "$2" < /dev/null 2> /dev/null; }
enabled() { [ "$(readlink "$HOOK" 2> /dev/null)" = "$APP_DIR/power-on.sh" ]; }
status() {
  if enabled; then printf '%s\n' '{"returnValue":true,"enabled":true}'; else printf '%s\n' '{"returnValue":true,"enabled":false}'; fi
}
running() { pid=$(cat "$PIDFILE" 2> /dev/null) && [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; }
stop_watch() {
  command -v systemctl > /dev/null 2>&1 && systemctl stop "$UNIT" > /dev/null 2>&1
  if running; then
    for child in $(ps -ef | awk -v parent="$pid" '$3 == parent { print $2 }'); do kill "$child" 2> /dev/null; done
    kill "$pid" 2> /dev/null
  fi
  rm -f "$PIDFILE"
}
# start_watch boot|wake: "boot" also checks the input in front right now.
start_watch() {
  running && return 0
  # Homebrew's exec ends its children when the call returns; a transient unit outlives it.
  if command -v systemd-run > /dev/null 2>&1; then
    systemctl reset-failed "$UNIT" > /dev/null 2>&1
    systemd-run --unit="$UNIT" --collect /bin/sh "$APP_DIR/power-on.sh" watch "$1" > /dev/null 2>&1 && return 0
  fi
  nohup /bin/sh "$APP_DIR/power-on.sh" watch "$1" > /dev/null 2>&1 < /dev/null &
}

# The input app in front, when it is an HDMI input; nothing otherwise.
front_hdmi() {
  luna luna://com.webos.applicationManager/getForegroundAppInfo '{}' | tr -d ' ' |
    sed -n 's/.*"appId":"\(com\.webos\.app\.hdmi[0-9]\)".*/\1/p'
}
# Whether LG reports a picture on the input of this app. Each device object lists appId and
# hdmiSignalExist before its nested subList, so splitting at "{" keeps them in one piece.
has_signal() {
  luna luna://com.webos.service.eim/getAllInputStatus '{}' | tr -d ' \n' | tr '{' '\n' |
    grep "\"appId\":\"$1\"" | grep -q '"hdmiSignalExist":true'
}
# check [seconds]: wait up to that long (default GRACE) for a picture before opening Luma.
check() {
  waited=0
  limit=${1:-$GRACE}
  while [ "$waited" -le "$limit" ]; do
    input=$(front_hdmi)
    [ -n "$input" ] || { echo "$(date '+%T' 2> /dev/null) front is not an HDMI input"; return 0; }
    has_signal "$input" && { echo "$(date '+%T' 2> /dev/null) $input shows a picture"; return 0; }
    sleep 1
    waited=$((waited + 1))
  done
  echo "$(date '+%T' 2> /dev/null) $input has no picture, opening Luma"
  luna luna://com.webos.service.applicationmanager/launch "{\"id\":\"$APP_ID\"}"
  echo
}
watch() {
  echo $$ > "$PIDFILE"
  # A full boot: the last input has been on screen for a while before Homebrew runs this hook,
  # so a device that sends a picture already does; decide at once.
  [ "$1" = boot ] && check 1
  while enabled && [ -f "$APP_DIR/appinfo.json" ]; do
    armed=0
    /usr/bin/luna-send -i luna://com.webos.service.tvpower/power/getPowerState '{"subscribe":true}' < /dev/null 2> /dev/null |
      while read -r line; do
        line=$(echo "$line" | tr -d ' ')
        case "$line" in
          *'"onOff":"off"'* | *'"state":"Suspend"'* | *'"state":"ActiveStandby"'*) armed=1 ;;
          *'"onOff":"on"'* | *'"state":"Active"'*)
            if [ "$armed" = 1 ]; then
              armed=0
              # Resume reports Screen On a few seconds before Active; the input follows.
              sleep 3
              check
            fi
            ;;
        esac
      done
    sleep 2
  done
  rm -f "$PIDFILE"
}

case "${1:-}" in
  status) status ;;
  enable)
    [ "$(id -u)" = 0 ] || { echo 'Run as root.' >&2; exit 1; }
    [ -f "$APP_DIR/appinfo.json" ] || { echo 'Install Luma first.' >&2; exit 1; }
    if [ -e "$HOOK" ] || [ -L "$HOOK" ]; then
      enabled || { echo '72-luma-power-on is already used by another file.' >&2; exit 1; }
    fi
    mkdir -p /var/lib/webosbrew/init.d
    chmod 755 "$APP_DIR/power-on.sh"
    ln -sf "$APP_DIR/power-on.sh" "$HOOK"
    # Already on: the next power-on is a wake, not this boot.
    start_watch wake
    status ;;
  disable)
    [ "$(id -u)" = 0 ] || { echo 'Run as root.' >&2; exit 1; }
    enabled && rm -f "$HOOK"
    stop_watch
    status ;;
  watch)
    running && exit 0
    watch "${2:-wake}" >> "$LOG" 2>&1 ;;
  '')
    # Homebrew runs init.d hooks at boot.
    enabled && [ -f "$APP_DIR/appinfo.json" ] && start_watch boot
    exit 0 ;;
  *) echo 'Usage: power-on.sh [enable|disable|status]' >&2; exit 2 ;;
esac
