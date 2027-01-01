#!/bin/bash
# Updates an installed ttlcd and an AppImage with the packages in DIST, offered by a local server
# as version 99.0.0. They hold the same program, so an extra byte marks the old one.
# The background process must go on with the same process id. Works in a new temporary folder.
set -e
DIST=${1:-dist}
W=$(mktemp -d); mkdir "$W/web"
export XDG_CONFIG_HOME=$W/config
unset APPIMAGE_EXTRACT_AND_RUN
for end in linux-x64.tar.gz x86_64.AppImage; do
  f=$(ls "$DIST"/ttlcd-*-$end 2>/dev/null) || continue
  n=ttlcd-99.0.0-$end; cp "$f" "$W/web/$n"
  echo "{\"name\":\"$n\",\"size\":$(stat -c%s "$f"),\"digest\":\"sha256:$(sha256sum "$f" | cut -d' ' -f1)\",\"browser_download_url\":\"http://127.0.0.1:8123/$n\"}"
done | paste -sd, | sed 's/.*/{"tag_name":"v99.0.0","assets":[&]}/' > "$W/web/latest.json"
python3 -m http.server 8123 --bind 127.0.0.1 --directory "$W/web" 2>/dev/null & SRV=$!
trap 'kill $SRV' EXIT
export TTLCD_UPDATE_API=http://127.0.0.1:8123/latest.json
update() { # exe, cache folder
  export XDG_CACHE_HOME=$2
  good=$(sha256sum < "$1"); printf x >> "$1"
  "$1" --headless & pid=$!
  for i in $(seq 40); do sleep 1; [ "$(sha256sum < "$1")" = "$good" ] && break; done
  sleep 6
  echo "$1 after $i s: same process: $(kill -0 $pid && echo yes), runs $(readlink /proc/$pid/exe), ping: $("$1" ctl ping)"
  [ "$(sha256sum < "$1")" = "$good" ] && kill -0 $pid && [ "$("$1" ctl ping)" = headless ]
  "$1" ctl quit; wait $pid
}
mkdir -p "$W/home/.local/bin" "$W/home/.local/lib/ttlcd"
tar xzf "$DIST"/*-linux-x64.tar.gz -C "$W"
cp "$W"/ttlcd-*/ttlcd "$W/home/.local/bin/"; echo old > "$W/home/.local/lib/ttlcd/ffmpeg"
update "$W/home/.local/bin/ttlcd" "$W/cache1"
cmp "$W"/ttlcd-*/ffmpeg "$W/home/.local/lib/ttlcd/ffmpeg"
if ls "$DIST"/*.AppImage >/dev/null 2>&1; then
  cp "$DIST"/*.AppImage "$W/my ttlcd.AppImage"
  update "$W/my ttlcd.AppImage" "$W/cache2"
fi
echo "updates work"
