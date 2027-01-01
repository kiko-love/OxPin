"""Measure the GTK app in a VM screenshot independently of OxPin's picker."""
import os
from pathlib import Path
import sys

from PIL import Image

tmp = Path(os.environ["RUNNER_TEMP"])
x, y, w, h = map(int, (tmp / "button-rect").read_text().split())
tx, ty, tw, th = map(int, (tmp / "label-rect").read_text().split())
image = Image.open(sys.argv[1]).convert("RGB")
# Opposite button edges give the window translation. The second target
# is a transparent GTK label that has no visible edge on any side.
blue = [(i % image.width, i // image.width) for i, (r,g,b) in enumerate(image.getdata())
        if abs(r-34) + abs(g-101) + abs(b-203) <= 3]
assert blue, "missing test document"
xs, ys = zip(*blue)
assert max(xs)-min(xs)+1 == w and max(ys)-min(ys)+1 == h
left, top = min(xs)-x, min(ys)-y
print(left+x,top+y,w,h,left+tx,top+ty,tw,th)
