import sys
half='''
<path d="M256 96 C214 90 172 104 148 134 C126 160 112 196 108 232 C104 250 92 262 90 280 C102 278 106 282 104 292 C102 306 98 314 104 330 C114 326 120 330 122 342 C126 358 134 366 148 374 C152 366 160 368 166 378 C190 404 222 414 256 414 Z" fill="url(#fur)"/>
'''
ear='''
<path d="M190 116 C164 78 122 70 96 94 C70 120 56 166 60 206 C50 214 50 226 56 236 C48 246 50 260 58 270 C66 264 72 264 78 268 C80 276 86 284 94 286 C96 274 104 266 112 262 C116 236 146 196 192 164 Z" fill="#14161c"/>
<path d="M160 112 C134 96 110 106 98 132 C88 156 82 184 84 210 C90 206 94 206 98 210 C98 220 98 230 102 238 C114 206 134 178 164 154 Z" fill="#343947"/>
'''
copper='''
<path d="M116 300 C126 282 150 280 168 296 C188 314 200 344 210 380 C186 378 160 366 146 350 C138 354 132 350 130 338 C120 340 112 332 116 322 C110 316 110 306 116 300 Z" fill="url(#copper)"/>
<ellipse cx="190" cy="190" rx="21" ry="14" transform="rotate(-20 190 190)" fill="url(#copper)"/>
'''
eye='''
<ellipse cx="186" cy="254" rx="35" ry="39" fill="#07080b"/>
<ellipse cx="187" cy="256" rx="31" ry="35" fill="url(#iris)"/>
<ellipse cx="189" cy="256" rx="20" ry="24" fill="#0a0708"/>
'''
shine='''<ellipse cx="{x}" cy="240" rx="11" ry="13" fill="#fff"/><circle cx="{y}" cy="272" r="5.5" fill="#fff" opacity=".85"/>'''
def m(s): return s+f'<g transform="matrix(-1 0 0 1 512 0)">{s}</g>'
defs='''<defs>
<radialGradient id="sea" cx=".5" cy=".22" r=".95"><stop offset="0" stop-color="#9ff0e2"/><stop offset=".45" stop-color="#3cb6b4"/><stop offset="1" stop-color="#0c4a5c"/></radialGradient>
<linearGradient id="fur" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#30343f"/><stop offset=".5" stop-color="#1b1e26"/><stop offset="1" stop-color="#12141a"/></linearGradient>
<linearGradient id="copper" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e2904b"/><stop offset="1" stop-color="#b9622b"/></linearGradient>
<linearGradient id="white" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#e3edf0"/></linearGradient>
<linearGradient id="iris" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a2114"/><stop offset="1" stop-color="#a5663a"/></linearGradient>
<linearGradient id="strap" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff6a55"/><stop offset="1" stop-color="#d63426"/></linearGradient>
<linearGradient id="glass" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#d8fffa"/><stop offset=".5" stop-color="#6fd6d6"/><stop offset="1" stop-color="#2a8fa3"/></linearGradient>
<clipPath id="disc"><path d="M0 -60 H512 V262 H496 A240 240 0 0 1 16 262 H0 Z"/></clipPath>
</defs>'''
body='''
<path d="M168 330 C112 366 74 430 62 520 L450 520 C438 430 400 366 344 330 Z" fill="#171a21"/>
<path d="M112 470 C104 500 100 520 100 530 L152 530 C150 500 140 480 112 470Z M400 470 C408 500 412 520 412 530 L360 530 C362 500 372 480 400 470Z" fill="url(#copper)"/>
<path d="M132 352 C116 366 110 380 114 394 C124 392 130 396 132 404 C130 418 134 430 144 436 C152 430 160 430 166 436 L346 436 C352 430 360 430 368 436 C378 430 382 418 380 404 C382 396 388 392 398 394 C402 380 396 366 380 352 Z" fill="url(#white)"/>
<path d="M176 384 C162 404 164 420 172 430 C166 440 170 452 180 458 C178 470 186 480 198 482 C202 496 216 502 228 498 C236 510 248 516 256 520 C264 516 276 510 284 498 C296 502 310 496 314 482 C326 480 334 470 332 458 C342 452 346 440 340 430 C348 420 350 404 336 384 Z" fill="url(#white)"/>
'''
face='''
<path d="M238 118 C234 104 238 92 248 82 C250 90 254 92 258 88 C262 82 268 80 274 80 C272 88 274 94 278 100 C280 108 278 114 274 120 Z" fill="#fff"/>
<path d="M256 98 C246 98 238 108 238 126 C238 170 234 214 222 250 C210 284 180 298 178 334 C176 376 212 404 256 404 C300 404 336 376 334 334 C332 298 302 284 290 250 C278 214 274 170 274 126 C274 108 266 98 256 98 Z" fill="url(#white)"/>
<path d="M222 362 C236 366 250 360 256 346 C262 360 276 366 290 362 C288 394 272 410 256 410 C240 410 224 394 222 362 Z" fill="#5a1a22"/>
<path d="M236 372 C234 402 244 416 256 416 C268 416 278 402 276 372 C264 366 248 366 236 372 Z" fill="#ff8296"/>
<path d="M256 374 V400" stroke="#e35f78" stroke-width="4" stroke-linecap="round"/>
<path d="M256 326 V346 C250 366 220 372 206 354 M256 346 C262 366 292 372 306 354" fill="none" stroke="#1a1c22" stroke-width="7" stroke-linecap="round"/>
<path d="M256 288 C234 288 222 296 222 308 C222 322 242 334 256 334 C270 334 290 322 290 308 C290 296 278 288 256 288 Z" fill="#14161c"/>
<ellipse cx="246" cy="299" rx="12" ry="5" fill="#fff" opacity=".55"/>
'''
mask='''
<g transform="translate(0 -6)">
<path d="M122 158 C160 118 352 118 390 158 L382 178 C346 146 166 146 130 178 Z" fill="url(#strap)"/>
<path d="M174 84 C178 66 192 58 214 56 C242 53 270 53 298 56 C320 58 334 66 338 84 C343 108 340 128 328 140 C316 150 292 150 278 142 C266 135 246 135 234 142 C220 150 196 150 184 140 C172 128 169 108 174 84 Z" fill="url(#strap)"/>
<path d="M188 88 C191 77 200 72 216 70 C242 67 270 67 296 70 C312 72 321 77 324 88 C328 106 325 120 317 127 C308 133 294 132 284 126 C268 117 244 117 228 126 C218 132 204 133 195 127 C187 120 184 106 188 88 Z" fill="url(#glass)"/>
<path d="M200 92 C204 82 214 80 230 79 L210 122 C200 118 196 106 200 92 Z M242 78 L254 78 L238 112 L226 116 Z" fill="#fff" opacity=".6"/>
</g>'''
def svg(withmask,badge=True,box='0 0 512 512'):
    s=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img" aria-label="Scuba, a black tricolor Mini American Shepherd puppy">{defs}'
    if badge: s+='<circle cx="256" cy="262" r="240" fill="url(#sea)"/><g fill="#fff" opacity=".35"><circle cx="70" cy="330" r="9"/><circle cx="52" cy="300" r="5"/><circle cx="448" cy="340" r="11"/><circle cx="464" cy="306" r="6"/></g>'
    s+=f'<g clip-path="url(#disc)">{body}{m(ear)}{m(half)}{m(copper)}{face}{m(eye)}{shine.format(x=176,y=199)}{shine.format(x=316,y=339)}{mask if withmask else ""}</g>'
    if badge: s+='<circle cx="256" cy="262" r="235" fill="none" stroke="#c9fff5" stroke-width="7" opacity=".55"/>' if False else ''
    return s+'</svg>'
open('puppy-small.svg','w').write(svg(False,True,'56 56 400 400').replace('<circle cx="256" cy="262" r="240"','<circle cx="256" cy="256" r="200"').replace('A240 240 0 0 1 16 262','A240 240 0 0 1 16 262')); open('puppy-mask.svg','w').write(svg(True)); open('puppy.svg','w').write(svg(False))
