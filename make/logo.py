"""Draws the logo of Pure Photo Viewer: an open eye whose iris is a lens with six blades, and one golden star. Run: python3 make/logo.py"""
import math, subprocess
from PIL import Image
C = 512
def p(r, a, cx=C, cy=C): return f"{cx + r * math.cos(a):.1f} {cy + r * math.sin(a):.1f}"
R, r = 186, 84
blades = ""
for i in range(6):
    a = i * math.pi / 3
    blades += f'<path d="M{p(R, a)} A{R} {R} 0 0 1 {p(R, a + math.pi / 3)} L{p(r, a + math.pi / 3 + .62)} L{p(r, a + .62 - 0)} Z" fill="url(#b{i % 3})" stroke="#0b3f45" stroke-width="7" stroke-linejoin="round"/>'
star = " ".join(("M" if i == 0 else "L") + p(104 if i % 2 == 0 else 45, -math.pi / 2 + i * math.pi / 5, 742, 296) for i in range(10)) + " Z"
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1fb0a6"/><stop offset="1" stop-color="#0a5560"/></linearGradient>
<linearGradient id="b0" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2cc2b4"/><stop offset="1" stop-color="#128088"/></linearGradient>
<linearGradient id="b1" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#22a9a3"/><stop offset="1" stop-color="#0e6a74"/></linearGradient>
<linearGradient id="b2" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#54d6c8"/><stop offset="1" stop-color="#17929a"/></linearGradient></defs>
<rect x="32" y="32" width="960" height="960" rx="220" fill="url(#g)"/>
<path d="M112 512 Q512 98 912 512 Q512 926 112 512 Z" fill="#ffffff"/>
<circle cx="512" cy="512" r="{R + 8}" fill="#0b3f45"/>{blades}
<circle cx="512" cy="512" r="{r - 4}" fill="#07262b"/><circle cx="482" cy="482" r="24" fill="#ffffff" opacity=".9"/>
<path d="{star}" fill="#ffc13c" stroke="#0a5560" stroke-width="20" stroke-linejoin="round" paint-order="stroke"/></svg>'''
open("assets/logo.svg", "w").write(svg)
subprocess.run(["rsvg-convert", "-w", "1024", "assets/logo.svg", "-o", "assets/icon-1024.png"], check=True)
i = Image.open("assets/icon-1024.png").convert("RGBA")
i.resize((256, 256), Image.LANCZOS).save("assets/icon.png")
i.save("assets/icon.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
