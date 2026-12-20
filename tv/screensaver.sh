#!/bin/sh
# Holds back the TV's own screen saver while Luma's slideshow runs.
# Before its screen saver starts, the TV's power service asks every registered client; a client
# may answer no. Luma itself runs as an app user and may not register for its app ID, so this
# root watcher (started through Homebrew Channel's exec) registers and answers. It answers no only
# while Luma marks a slideshow as running (HOLD exists) and Luma is alive; otherwise it answers yes.
# This TV starts its screen saver even after a no, so while Luma holds, the watcher also switches
# the TV's own screen saver setting off, and back to what it was once the hold ends, Luma quits or
# crashes. The earlier value is kept on disk, so a reboot during a hold still restores it.
APP_ID=com.east.luma
APP_DIR=/media/developer/apps/usr/palm/applications/$APP_ID
HOLD=/tmp/luma-screensaver.hold
PIDFILE=/tmp/luma-screensaver.pid
# Its own log: Luma's /tmp/luma-screensaver.log belongs to the app user, and the TV does not let
# root append to another user's file in /tmp.
LOG=/tmp/luma-screensaver-root.log
UNIT=luma-screensaver
# The TV's screen saver setting before Luma switched it off (absent: Luma changed nothing).
SAVED=/media/developer/.luma-screensaver.saved
# Which script the running watcher is: an update replaces it.
STAMP=/tmp/luma-screensaver.stamp
# Newer TVs decide on /power2 (its client is LG's screen manager) and ignore answers on /power.
API=luna://com.webos.service.tvpower/power2

log() {
  [ "$(wc -c < "$LOG" 2> /dev/null || echo 0)" -gt 65536 ] && rm -f "$LOG"
  echo "$(date +%s) $*" >> "$LOG"
}
running() { pid=$(cat "$PIDFILE" 2> /dev/null) && [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; }
holding() { [ -f "$HOLD" ] && pidof luma > /dev/null 2>&1; }

setting() {
  /usr/bin/luna-send -n 1 -w 4000 luna://com.webos.settingsservice/getSystemSettings \
    '{"category":"general","keys":["screenSaverEnabled"]}' < /dev/null 2>&1 |
    sed -n 's/.*"screenSaverEnabled": *"\([a-z]*\)".*/\1/p'
}
set_setting() {
  /usr/bin/luna-send -n 1 -w 4000 luna://com.webos.settingsservice/setSystemSettings \
    "{\"category\":\"general\",\"settings\":{\"screenSaverEnabled\":\"$1\"}}" < /dev/null 2>&1
}

# Every 2 s: TV screen saver off while Luma holds, its earlier value back afterwards.
guard() {
  while [ -f "$APP_DIR/appinfo.json" ]; do
    if holding; then
      if [ ! -f "$SAVED" ]; then
        before=$(setting)
        [ -n "$before" ] || before=on
        echo "$before" > "$SAVED"
        if [ "$before" != off ]; then
          log "screen saver off (was $before): $(set_setting off)"
        fi
      fi
    elif [ -f "$SAVED" ]; then
      before=$(cat "$SAVED")
      [ -n "$before" ] || before=on
      if [ "$before" != off ]; then
        log "screen saver $before again: $(set_setting "$before")"
      fi
      rm -f "$SAVED"
    fi
    sleep 2
  done
  # Uninstalled: leave the setting as the user had it.
  if [ -f "$SAVED" ]; then
    set_setting "$(cat "$SAVED")" > /dev/null
    rm -f "$SAVED"
  fi
}

answer() {
  if holding; then ack=false; else ack=true; fi
  reply=$(/usr/bin/luna-send -n 1 -w 4000 -a "$APP_ID" \
    "$API/responseScreenSaverRequest" \
    "{\"clientName\":\"$APP_ID\",\"ack\":$ack,\"timestamp\":$1}" < /dev/null 2>&1)
  log "request $1: ack $ack, $reply"
}

watch() {
  echo $$ > "$PIDFILE"
  log "watcher started"
  guard &
  # Re-register if the subscription ends; stop when Luma is uninstalled.
  while [ -f "$APP_DIR/appinfo.json" ]; do
    /usr/bin/luna-send -i -a "$APP_ID" \
      "$API/registerScreenSaverRequest" \
      "{\"subscribe\":true,\"clientName\":\"$APP_ID\"}" < /dev/null 2>&1 |
      while read -r line; do
        line=$(echo "$line" | tr -d ' ')
        timestamp=$(echo "$line" | sed -n 's/.*"timestamp":\("[^"]*"\|[0-9.]*\).*/\1/p')
        if [ -n "$timestamp" ]; then
          answer "$timestamp"
        else
          log "message $line"
        fi
      done
    log "subscription ended"
    sleep 5
  done
  rm -f "$PIDFILE"
}

case "$1" in
  start)
    # Homebrew's exec ends its children when the call returns; a transient unit outlives it.
    # This script's fingerprint: an update with a changed script restarts the watcher.
    stamp=$(md5sum < "$APP_DIR/screensaver.sh" 2> /dev/null || ls -l "$APP_DIR/screensaver.sh")
    if running; then
      if [ -n "$stamp" ] && [ "$(cat "$STAMP" 2> /dev/null)" = "$stamp" ]; then
        echo '{"returnValue":true,"started":false}'
        exit 0
      fi
      # An older watcher from before an update: replace it.
      systemctl stop "$UNIT" > /dev/null 2>&1
      kill "$(cat "$PIDFILE")" > /dev/null 2>&1
      rm -f "$PIDFILE"
    fi
    echo "$stamp" > "$STAMP"
    if command -v systemd-run > /dev/null 2>&1; then
      systemctl reset-failed "$UNIT" > /dev/null 2>&1
      systemd-run --unit="$UNIT" --collect /bin/sh "$APP_DIR/screensaver.sh" watch > /dev/null 2>&1
    else
      nohup /bin/sh "$APP_DIR/screensaver.sh" watch > /dev/null 2>&1 < /dev/null &
    fi
    echo '{"returnValue":true,"started":true}'
    ;;
  watch) watch ;;
  *)
    echo '{"returnValue":false,"errorText":"usage: screensaver.sh start"}'
    exit 1
    ;;
esac
