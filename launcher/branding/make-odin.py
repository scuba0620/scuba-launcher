# SPDX-License-Identifier: GPL-3.0-or-later
"""Odin, a merle bernadoodle, as the mark of Odin mode: the same badge, eyes and dive mask as Scuba's (make-logo.py).
Writes odin.svg, odin.png, odin.ico and the window's copy, ui/odin.svg. Needs cairosvg and pillow. Run from the
repository's root; then scripts/engine-mark.py makes the engine's pictures."""
import io, os, tempfile

here = os.getcwd()
source = open('launcher/branding/make-logo.py').read()
os.chdir(tempfile.mkdtemp()); scuba = {}; exec(source, scuba); os.chdir(here)
m = scuba['m']

def curls(points, r=.62):
    "A closed line of curls: an arc that bulges outwards between each two points, which go clockwise."
    out = f'M{points[0][0]} {points[0][1]}'
    for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1]):
        a = ((x1 - x0) ** 2 + (y1 - y0) ** 2) ** .5 * r
        out += f' A{a:.1f} {a:.1f} 0 0 1 {x1} {y1}'
    return out + 'Z'

defs = scuba['defs'].replace('</defs>', '''
<linearGradient id="merle" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b4b8c2"/><stop offset=".55" stop-color="#878c99"/><stop offset="1" stop-color="#6d727f"/></linearGradient>
<linearGradient id="ear" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7d828f"/><stop offset=".45" stop-color="#4a4e5a"/><stop offset="1" stop-color="#23262e"/></linearGradient>
<linearGradient id="patch" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b2d35"/><stop offset="1" stop-color="#555965"/></linearGradient>
<linearGradient id="cream" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".6" stop-color="#f6efe5"/><stop offset="1" stop-color="#e3cfb4"/></linearGradient>
<linearGradient id="dark" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#22140f"/><stop offset="1" stop-color="#744628"/></linearGradient>
<linearGradient id="coat" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f7f4ee"/><stop offset="1" stop-color="#dcd8d0"/></linearGradient>
</defs>''')

# Left halves; `m` adds the other side.
body = '<path d="M140 366 C112 410 84 456 74 520 L438 520 C428 456 400 410 372 366 Z" fill="url(#coat)"/>' + m('''
<path d="M134 392 C104 418 82 462 74 520 L116 520 C112 500 122 492 116 476 C128 466 120 450 130 440 C126 424 140 412 134 392 Z" fill="#9a9eaa"/>
<path d="M146 462 q13 -13 26 0 M184 484 q13 -13 26 0 M222 462 q13 -13 26 0 M150 500 q13 -13 26 0" fill="none" stroke="#cbc5b9" stroke-width="5" stroke-linecap="round"/>''')
collar = '''
<clipPath id="band"><path d="M140 384 C176 436 336 436 372 384 L378 412 C340 468 172 468 134 412 Z"/></clipPath>
<g clip-path="url(#band)"><rect x="120" y="370" width="272" height="100" fill="#1f5546"/>
<g stroke="#123a31" stroke-width="12" opacity=".8"><path d="M158 370V470M206 370V470M256 370V470M306 370V470M354 370V470"/></g>
<g stroke="#e8d9b8" stroke-width="3"><path d="M182 370V470M231 370V470M281 370V470M330 370V470"/></g>
<path d="M136 398 C174 452 338 452 376 398" fill="none" stroke="#d8503f" stroke-width="4"/></g>'''
ear = '''
<path d="M166 128 C128 122 98 150 88 194 C78 234 72 272 62 300 C56 320 60 334 70 342 C62 358 68 374 80 380 C78 392 86 402 96 402 C102 410 116 408 120 398 C132 400 142 390 140 378 C150 368 150 354 144 344 C152 320 146 288 148 262 C150 220 160 180 176 150 Z" fill="url(#ear)"/>
<g fill="none" stroke-linecap="round" stroke-width="5"><path d="M128 158 C106 190 106 232 94 270 C86 296 82 312 86 330" stroke="#a3a8b4" opacity=".75"/><path d="M142 178 C124 220 128 262 116 300 C108 326 110 346 104 366" stroke="#8d92a0" opacity=".6"/><path d="M134 300 C128 326 132 346 122 372" stroke="#c9b698" opacity=".7"/></g>'''
head = f'<path d="{curls([(140,150),(158,118),(190,96),(224,84),(256,80),(288,84),(322,96),(354,118),(372,150),(386,196),(390,240),(388,290),(374,336),(340,380),(256,402),(172,380),(138,336),(124,290),(122,240),(126,196)], .7)}" fill="url(#merle)"/>'
patch = '<path d="M222 214 C194 204 158 212 144 240 C132 266 128 300 136 332 C150 322 160 310 178 300 C202 292 222 272 226 246 Z" fill="url(#patch)"/>'
muzzle = '''
<path d="M256 150 C238 158 230 186 230 214 C228 244 212 262 190 274 C160 290 140 318 142 350 C134 362 140 376 150 380 C148 394 160 404 172 402 C174 416 190 422 202 416 C208 430 226 434 236 426 C242 436 270 436 276 426 C286 434 304 430 310 416 C322 422 338 416 340 402 C352 404 364 394 362 380 C372 376 378 362 370 350 C372 318 352 290 322 274 C300 262 284 244 282 214 C282 186 274 158 256 150 Z" fill="url(#cream)"/>'''
strands = m('''<g fill="none" stroke="#cfae86" stroke-width="4.5" stroke-linecap="round" opacity=".8"><path d="M206 302 C184 312 168 332 164 360"/><path d="M212 328 C194 340 186 360 186 384"/><path d="M222 372 C216 384 214 394 216 406"/></g>
<path d="M240 240 C234 256 226 266 214 276" fill="none" stroke="#ddd2c3" stroke-width="4" stroke-linecap="round"/>''')
nose = '''
<path d="M206 356 C222 374 244 370 256 352 C268 370 290 374 306 356" fill="none" stroke="#2a2022" stroke-width="7" stroke-linecap="round"/>
<path d="M256 334 V354" stroke="#2a2022" stroke-width="7" stroke-linecap="round"/>
<path d="M256 276 C228 276 212 288 212 304 C212 324 238 340 256 340 C274 340 300 324 300 304 C300 288 284 276 256 276 Z" fill="#1d1719"/>
<ellipse cx="243" cy="290" rx="14" ry="6" fill="#fff" opacity=".5"/>'''
# His eyes are darker than Scuba's.
eye = scuba['eye'].replace('#iris', '#dark')
brow = '''<path d="M232 196 C222 176 196 168 172 176 C152 182 138 200 134 224 C142 218 148 218 152 222 C156 212 164 210 170 214 C176 206 186 206 192 212 C200 204 210 206 214 212 C220 204 228 202 232 196 Z" fill="url(#cream)"/>'''
# The curls of his head: beside the mask, and those that fall over the strap.
up = m(f'<path d="{curls([(132,150),(126,128),(136,108),(154,98),(166,80),(186,72),(206,80),(214,110),(190,150)], .6)}" fill="url(#merle)"/>'
       '<path d="M142 128 q6 -18 24 -14 M166 100 q8 -14 22 -8" fill="none" stroke="#7d828f" stroke-width="5" stroke-linecap="round"/>')
over = f'<path d="{curls([(206,166),(212,146),(232,140),(256,138),(280,140),(300,146),(306,166),(284,172),(256,178),(228,172)], .66)}" fill="#c3c6ce"/>' \
    + '<path d="M222 158 q12 -12 22 2 M262 156 q12 -12 24 2" fill="none" stroke="#8d92a0" stroke-width="5" stroke-linecap="round"/>'

def svg():
    s = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img" aria-label="Odin, a merle bernadoodle">{defs}'
    s += '<circle cx="256" cy="262" r="240" fill="url(#sea)"/><g fill="#fff" opacity=".35"><circle cx="58" cy="246" r="9"/><circle cx="44" cy="216" r="5"/><circle cx="456" cy="250" r="11"/><circle cx="468" cy="216" r="6"/></g>'
    shine = scuba['shine']
    return s + f'<g clip-path="url(#disc)">{body}{collar}{head}{up}{m(patch)}{muzzle}{strands}{m(eye)}{shine.format(x=176, y=199)}{shine.format(x=316, y=339)}{m(brow)}{nose}{m(ear)}{scuba["mask"]}{over}</g></svg>'

if __name__ == '__main__':
    import cairosvg
    from PIL import Image
    text = svg()
    for path in ('launcher/branding/odin.svg', 'launcher/ui/odin.svg'):
        open(path, 'w', newline='\n').write(text)
    big = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=text.encode(), output_width=1024, output_height=1024))).convert('RGBA')
    big.save('launcher/branding/odin.png', optimize=True)
    sides = [16, 24, 32, 48, 64, 128, 256]
    big.save('launcher/branding/odin.ico', sizes=[(n, n) for n in sides])
