#!/bin/bash
# Starts the signed APK on an emulator, walks through it and prints pictures into the log. Fails when it crashes.
# usage: smoke.sh <apk>   (an emulator is running and adb sees it)
set -u
P=app.zenko.phone
# an emulator can stop answering: no single step may hold the run
adb() { timeout -k 5 "${T:-60}" "$(type -P adb)" "$@"; local r=$?; [ $r = 124 ] && echo "TIMEOUT: adb $*" >&2; return $r; }
shot() { echo "SHOT-BEGIN $1.png"; adb exec-out screencap -p | base64 -w 0; echo; echo "SHOT-END"; }
T=180 adb install -r "$1" || exit 1; echo installed
adb logcat -c
adb shell pm grant $P android.permission.POST_NOTIFICATIONS 2>/dev/null
adb shell am start -W -n $P/zenko.phone.ui.MainActivity
echo started; sleep 25; shot start
# the bottom bar's second place: the timetable
W=$(adb shell wm size | tail -1 | grep -oE '[0-9]+x[0-9]+' | cut -dx -f1); H=$(adb shell wm size | tail -1 | grep -oE '[0-9]+x[0-9]+' | cut -dx -f2)
adb shell input tap $((W * 24 / 100)) $((H * 93 / 100)); sleep 6; shot path
adb shell input keyevent BACK; sleep 3
adb shell settings put system accelerometer_rotation 0; adb shell settings put system user_rotation 1; sleep 6; shot sideways
adb shell settings put system user_rotation 0; sleep 3
adb shell am start -W -n $P/zenko.phone.ui.MainActivity; sleep 3; shot back
echo "LOGCAT"; adb logcat -d | grep -E "AndroidRuntime|chromium|$P" | tail -60
adb logcat -d | grep -q "FATAL EXCEPTION" && { echo "crashed"; exit 1; }
adb shell pidof $P > /dev/null || { echo "not running"; exit 1; }
echo "smoke test passed"
