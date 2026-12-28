#!/bin/bash
# Installs app.apk on the running emulator and starts tests/device.py on it,
# with what to check as an option.
adb install -r app.apk
for p in 8931 8932 9100; do adb reverse tcp:$p tcp:$p; done
adb logcat -c
adb shell am start -W -n com.notplayer.app/.MainActivity
sleep 8
# Makes Android rebuild the window, as it does on phones after such a change.
adb shell settings put system font_scale 1.15
sleep 7
pid="$(adb shell pidof com.notplayer.app)"
echo "process: $pid"
adb forward tcp:9222 "localabstract:webview_devtools_remote_$pid"
python tests/device.py android $1
code=$?
adb logcat -d | grep -E "AndroidRuntime|RustStdoutStderr|Tauri|notplayer|F libc" | grep -v s_gl | tail -70; adb logcat -d | grep -iE "ContentUri|FileNotFound|SecurityException|content_uri|Permission Denial" | tail -15
exit $code
