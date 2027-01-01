# SPDX-License-Identifier: GPL-3.0-or-later
"""The puppy, and Odin of Odin mode, as the engine draws them: in one colour from outlines (the first start's screen, logo.rs) and as a small
picture (the menu and the monitor, puppy.rgba and odin.rgba: 160 x 160, red green blue alpha). Needs shapely, svgelements, cairosvg,
pillow. Run from the repository's root."""
import io, re, importlib.util, sys, os, tempfile
from shapely.geometry import Polygon, LineString
from shapely.ops import unary_union
from shapely import affinity
import svgelements, cairosvg
from PIL import Image

src = open('launcher/branding/make-logo.py').read()
here = os.getcwd(); os.chdir(tempfile.mkdtemp()); ns = {}; exec(src, ns); os.chdir(here)
odin = {}; exec(open('launcher/branding/make-odin.py').read(), odin)

def shape(d):
    out = []
    for sub in svgelements.Path(d).as_subpaths():
        p = svgelements.Path(sub)
        pts = [p.point(i / 160) for i in range(160)]
        out.append(Polygon([(q.x, q.y) for q in pts]).buffer(0))
    return unary_union(out)
both = lambda g: unary_union([g, affinity.translate(affinity.scale(g, -1, 1, origin=(0, 0)), 512, 0)])
d = lambda s: re.findall(r' d="([^"]+)"', s)
from shapely.geometry import Point
oval = lambda x, y, a, b: affinity.scale(Point(x, y).buffer(1, 32), a, b)
half, ear, mask, face = d(ns['half'])[0], d(ns['ear'])[0], d(ns['mask']), d(ns['face'])
head = both(shape(half)); ears = both(shape(ear))
goggles = affinity.translate(unary_union([shape(mask[0]), shape(mask[1])]), 0, -6)
lens = affinity.translate(shape(mask[2]), 0, -6)
g = unary_union([head, ears.difference(head.buffer(9)), goggles])
g = g.difference(goggles.buffer(9).difference(goggles)).difference(lens)
g = g.difference(both(oval(186, 254, 33, 37))).union(both(oval(176, 240, 11, 13)))
muzzle = shape(face[1])
g = g.difference(muzzle.boundary.buffer(4.5).difference(goggles.buffer(9)))
g = g.difference(shape(face[6]))
g = g.difference(LineString([(206, 354), (222, 366), (242, 362), (256, 346), (270, 362), (290, 366), (306, 354)]).buffer(4.5)).difference(LineString([(256, 332), (256, 346)]).buffer(4.5))
g = g.buffer(0).simplify(0.55)
parts = [p for p in (g.geoms if hasattr(g, 'geoms') else [g]) if p.area > 60]
x0, y0, x1, y1 = unary_union(parts).bounds
k = 100 / (y1 - y0)
def ring(p):
    "One closed line around a part and its holes, each joined to it by a line there and back."
    line = list(p.exterior.coords)[:-1]
    if not p.exterior.is_ccw: line.reverse()
    for h in sorted(p.interiors, key=lambda r: r.bounds[0]):
        hole = list(h.coords)[:-1]
        if h.is_ccw: hole.reverse()
        a, b = min(((i, j) for i in range(len(line)) for j in range(len(hole))), key=lambda t: (line[t[0]][0] - hole[t[1]][0]) ** 2 + (line[t[0]][1] - hole[t[1]][1]) ** 2)
        line = line[:a + 1] + hole[b:] + hole[:b + 1] + line[a:]
    return [((x - x0) * k, (y - y0) * k) for x, y in line]
rings = [ring(p) for p in parts if Polygon(p.exterior).area > 60]
path = 'engine/crates/scuba-ingame-ui/src/logo.rs'
s = open(path).read()
start, end = s.index('//! '), s.index('/// The most pixels a row may have.')
wide = (x1 - x0) * k
body = f'''//! Scuba, the puppy with the dive mask of `launcher/branding/scuba.svg`, in one colour and drawn with the
//! painter's rectangles: the painter has no picture and no free shape. Each pixel row of the output is worked out from
//! the mark's outlines, so its edges are as fine as the screen's pixels at any size. Nothing is allocated.

use scuba_ui::primitives::Rect;
use scuba_ui::theme::Rgba;
use scuba_ui::views::Painter;

pub const INK: Rgba = Rgba::hex(0xBFE3DA);
/// The drawing's own size; [`paint`] scales it.
pub const WIDE: f32 = {wide + .01:.2f};
pub const HIGH: f32 = 100.0;

/// The parts, in the drawing's units, each with its holes on the same line (`scripts/engine-mark.py`).
pub const OUTLINES: [&[(f32, f32)]; {len(rings)}] = [
'''
for r in rings:
    body += '    &[\n'
    for i in range(0, len(r), 7):
        body += '        ' + ', '.join(f'({min(max(x, 0), wide):.2f}, {min(max(y, 0), 100):.2f})' for x, y in r[i:i + 7]) + ',\n'
    body += '    ],\n'
s = s[:start] + body + '];\n\n' + s[end:]
s = s.replace('let mut at = [0.0f32; 8];', 'let mut at = [0.0f32; 24];')
open(path, 'w').write(s)
png = cairosvg.svg2png(url='launcher/branding/scuba.svg', output_width=640, output_height=640)
im = Image.open(io.BytesIO(png)).convert('RGBA').resize((160, 160), Image.LANCZOS)
open('engine/crates/scuba-gpu/assets/puppy.rgba', 'wb').write(im.tobytes())
print(len(rings), [len(r) for r in rings], wide)

# Odin, as tall as the puppy: his ears hang over his head, his muzzle and brows are set off by a line.
def odin_rings():
    global x0, y0, k
    ears, head = both(shape(d(odin['ear'])[0])), shape(d(odin['head'])[0])
    curls = unary_union([both(shape(d(odin['up'])[0])), shape(d(odin['over'])[0])])
    muzzle, brows = shape(d(odin['muzzle'])[0]), both(shape(d(odin['brow'])[0]))
    gap = lambda a, b, by=8: a.difference(b.buffer(by))
    fringe = shape(d(odin['over'])[0])
    top = gap(goggles.difference(lens), fringe, 7)
    g = gap(gap(unary_union([head, both(shape(d(odin['up'])[0]))]), ears), goggles)
    g = g.difference(muzzle.boundary.buffer(4)).difference(brows.boundary.buffer(3.5))
    g = g.difference(both(oval(186, 254, 35, 39))).union(both(oval(176, 240, 11, 13)))
    g = g.difference(shape(d(odin['nose'])[2]))
    g = g.difference(LineString([(206, 356), (222, 367), (242, 363), (256, 350), (270, 363), (290, 367), (306, 356)]).buffer(4.5)).difference(LineString([(256, 336), (256, 352)]).buffer(4.5))
    g = gap(g, fringe, 7)
    g = unary_union([g, gap(ears, goggles), top, fringe]).buffer(0).simplify(0.55)
    parts = [p for p in (g.geoms if hasattr(g, 'geoms') else [g]) if p.area > 60]
    x0, y0, x1, y1 = unary_union(parts).bounds
    k = 100 / (y1 - y0)
    return [ring(p) for p in parts], (x1 - x0) * k

odins, odin_wide = odin_rings()
body = f'''//! Odin, the bernadoodle of `launcher/branding/odin.svg`, in one colour: what [`crate::logo`] draws in Odin mode.
//! Made by `scripts/engine-mark.py`.

/// The drawing's own width; it is as high as the puppy's, [`crate::logo::HIGH`].
pub const WIDE: f32 = {odin_wide + .01:.2f};

pub const OUTLINES: [&[(f32, f32)]; {len(odins)}] = [
'''
for r in odins:
    body += '    &[\n'
    for i in range(0, len(r), 7):
        body += '        ' + ', '.join(f'({min(max(x, 0), odin_wide):.2f}, {min(max(y, 0), 100):.2f})' for x, y in r[i:i + 7]) + ',\n'
    body += '    ],\n'
open('engine/crates/scuba-ingame-ui/src/odin.rs', 'w').write(body + '];\n')
png = cairosvg.svg2png(bytestring=odin['svg']().encode(), output_width=640, output_height=640)
im = Image.open(io.BytesIO(png)).convert('RGBA').resize((160, 160), Image.LANCZOS)
open('engine/crates/scuba-gpu/assets/odin.rgba', 'wb').write(im.tobytes())
print(len(odins), [len(r) for r in odins], odin_wide)
if len(sys.argv) > 1: rings, wide = odins, odin_wide
if len(sys.argv) > 1:
    from PIL import ImageDraw
    t = ''.join(f'M{" L".join(f"{x:.2f} {y:.2f}" for x, y in r)}Z' for r in rings)
    cairosvg.svg2png(bytestring=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-5 -5 {wide+10} 110"><rect x="-5" y="-5" width="200" height="200" fill="#000"/><path fill-rule="evenodd" fill="#BFE3DA" d="{t}"/></svg>'.encode(), write_to=sys.argv[1], output_width=440)
