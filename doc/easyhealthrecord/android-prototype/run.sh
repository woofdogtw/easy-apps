#!/usr/bin/env bash
# Builds the prototype, then runs test.js in headless Edge. With arguments: pictures, as pairs of name and hash.
cd "$(dirname "$0")"; OUT=../android-prototype.html
python3 -I build.py $OUT || exit 1
W=$(wslpath "$(cmd.exe /c 'echo %TEMP%' 2>/dev/null | tr -d '\r')")/ehr-android-test; mkdir -p "$W"
E="/mnt/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
edge() { (cd /mnt/c && timeout "${LIMIT:-560}" "$E" --headless=new --disable-gpu --no-first-run --user-data-dir="$(wslpath -w "$W")\\profile$RANDOM" --window-size=1560,900 "$@" 2>/dev/null); }
url() { echo "file:///$(wslpath -m "$1")"; }
# Closes only the Edge of this script, which may stay behind and block the profile.
stop() { powershell.exe -NoProfile -Command "Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | Where-Object { \$_.CommandLine -like '*ehr-android-test*' } | ForEach-Object { Stop-Process -Id \$_.ProcessId -Force -ErrorAction SilentlyContinue }" >/dev/null 2>&1; }
trap "stop; sleep 2; rm -rf \"$W\"/profile*" EXIT; stop; rm -f "$W"/*.png
cp $OUT "$W/page.html"
if [ $# -gt 0 ]; then
    LIMIT=20; while [ $# -gt 0 ]; do edge --virtual-time-budget=4000 --screenshot="$(wslpath -w "$W")\\$1.png" "$(url "$W/page.html")#$2" >/dev/null; stop; shift 2; done; echo "$W"; exit
fi
python3 -I - "$OUT" test.js "$W/test.html" <<'P'
import sys
s=open(sys.argv[1],encoding='utf-8').read(); open(sys.argv[3],'w',encoding='utf-8').write(s.replace('</body>',open(sys.argv[2],encoding='utf-8').read()+'</body>'))
P
edge --virtual-time-budget=20000000 --dump-dom "$(url "$W/test.html")" | python3 -I -c "
import sys,re,html
d=sys.stdin.read();m=re.search(r'@@(.*)@@</pre>',d,re.S)
print(html.unescape(m.group(1)) if m else 'NO RESULT '+str(len(d))+d[-600:])"
