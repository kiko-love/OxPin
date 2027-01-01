"""Find the Breeze portal sheet after KWin places it in the synthetic guest."""
import sys
from PIL import Image

image = Image.open(sys.argv[1]).convert("RGB")
assert image.size == (1280, 800)
xs = [0] * image.width
data = image.tobytes()
fill = bytes((239, 240, 241))
for y in range(image.height):
    row = data[y*3840:(y+1)*3840]
    for x in range(image.width):
        if row[x*3:x*3+3] == fill:
            xs[x] += 1
columns = [i for i, count in enumerate(xs) if count >= 225]
assert 430 <= columns[-1] - columns[0] <= 450
ys = [data[y*3840+3*columns[0]:y*3840+3*columns[-1]].count(fill) for y in range(image.height)]
bottom = max(y for y, count in enumerate(ys) if count >= 380)
assert bottom >= 384 and ys[bottom-384] >= 380
print(columns[0], bottom)
