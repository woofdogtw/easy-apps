#!/usr/bin/env bash
# Builds the prototype, then runs test.js in headless Edge. With arguments: pictures, as pairs of name and hash.
cd "$(dirname "$0")"; OUT=../rust-prototype.html
python3 -I build.py $OUT || exit 1
W=$(wslpath "$(cmd.exe /c 'echo %TEMP%' 2>/dev/null | tr -d '\r')")/evb-proto-test; mkdir -p "$W"
E="/mnt/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
edge() { (cd /mnt/c && timeout "${LIMIT:-560}" "$E" --headless=new --disable-gpu --no-first-run --user-data-dir="$(wslpath -w "$W")\\profile$BASHPID" --window-size=1560,900 "$@" 2>/dev/null); }
url() { echo "file:///$(wslpath -m "$1")"; }
# Closes only the Edge of this script, which may stay behind and block the profile.
stop() { powershell.exe -NoProfile -Command "Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | Where-Object { \$_.CommandLine -like '*evb-proto-test*' } | ForEach-Object { Stop-Process -Id \$_.ProcessId -Force -ErrorAction SilentlyContinue }" >/dev/null 2>&1; }
trap "stop; sleep 2; rm -rf \"$W\"/profile*" EXIT; stop; rm -f "$W"/*.png
cp $OUT "$W/page.html"
if [ $# -gt 0 ]; then
    # Three pictures at a time.
    LIMIT=20; while [ $# -gt 0 ]; do
        for _ in 1 2 3; do [ $# -gt 0 ] || break
            edge --virtual-time-budget=4000 --screenshot="$(wslpath -w "$W")\\$1.png" "$(url "$W/page.html")#$2" >/dev/null & shift 2; done; wait; stop
    done; echo "$W"; exit
fi
# Three independent parts, each in its own Edge.
check() {
    python3 -I - "$OUT" test.js "$W/test$1.html" "$1" <<'P'
import sys
s,t=[open(f,encoding='utf-8').read() for f in sys.argv[1:3]]
open(sys.argv[3],'w',encoding='utf-8').write(s.replace('</body>',t.replace('/*PART*/0',sys.argv[4])+'</body>'))
P
    edge --virtual-time-budget=20000000 --dump-dom "$(url "$W/test$1.html")" | python3 -I -c "
import sys,re,html
d=sys.stdin.read();m=re.search(r'@@(.*)@@</pre>',d,re.S)
print(html.unescape(m.group(1)) if m and m.group(1) else 'ok   part $1, nothing to report' if m else 'NO RESULT part $1 '+str(len(d))+d[-600:])" >"$W/result$1.txt"
}
for n in 1 2 3; do check $n & done; wait
cat "$W"/result[123].txt
