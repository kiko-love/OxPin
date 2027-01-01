#!/usr/bin/env bash
# Invoke the installed app on a displayed sheet, including clipboard formatting.
set -euo pipefail
[[ ${LAB_RUNNER:-} == github-hosted && ${GITHUB_REPOSITORY:-} == kiko-love/OxPin ]]
corpus=target/form-corpus/inline
sample=14
if grep -q libonnxruntime "/proc/$1/maps"; then echo 'Model loaded during non-table capture'; exit 2; fi
/usr/bin/python3 - "$corpus/$sample.png" <<'PY' &
import sys, gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk
window=Gtk.Window(type=Gtk.WindowType.POPUP)
window.add(Gtk.Image.new_from_file(sys.argv[1]))
window.move(765,230)
window.show_all()
Gtk.main()
PY
fixture=$!
trap 'kill "$fixture" || true' EXIT
sleep 1
kill -0 "$fixture"
read -r width height < <(identify -format '%w %h\n' "$corpus/$sample.png")
xdotool mousemove 768 233 key ctrl+alt+r
sleep 1
xdotool mousemove 765 230 mousedown 1 sleep .15 mousemove 950 299 sleep .1 mousemove $((764+width)) $((229+height)) sleep .5
import -window root dist/linux-table.png
xdotool mouseup 1
for _ in {1..24}; do
    sleep .25
    if timeout 2s xclip -selection clipboard -target UTF8_STRING -out >"$RUNNER_TEMP/table.tsv" 2>/dev/null && grep -q $'\t' "$RUNNER_TEMP/table.tsv"; then break; fi
done
grep -q libonnxruntime "/proc/$1/maps"
python3 - "$corpus/$sample.txt" "$RUNNER_TEMP/table.tsv" <<'PY'
from pathlib import Path
import sys
expected=Path(sys.argv[1]).read_text(encoding="utf-8-sig").splitlines()
actual=Path(sys.argv[2]).read_text().splitlines()
print("Clipboard TSV",actual)
assert len(actual)==3 and all(len(line.split("\t"))==3 for line in actual)
assert [cell for line in actual for cell in line.split("\t")]==expected
print("Installed Linux shortcut OCR returned 9/9 exact cells in a 3x3 sheet")
PY
cp "$corpus/$sample.png" dist/linux-table-source.png
