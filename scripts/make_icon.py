"""Generate the AnyOS app icon: a squircle with a geometric gradient monogram."""
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import os

S = 4096          # supersample canvas
OUT = 1024
R = int(S * 0.225)  # squircle radius

def vgrad(size, top, bottom):
    img = Image.new("RGB", (1, size))
    d = ImageDraw.Draw(img)
    for y in range(size):
        t = y / max(1, size - 1)
        c = tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
        d.point((0, y), fill=c)
    return img.resize((size, size), Image.BILINEAR)

def squircle_mask(size, radius):
    m = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(m)
    d.rounded_rectangle([0, 0, size - 1, size - 1], radius=radius, fill=255)
    return m

base = Image.new("RGBA", (S, S), (0, 0, 0, 0))

# Background gradient: deep ink -> indigo
bg = vgrad(S, (13, 16, 32), (30, 27, 75)).convert("RGBA")
mask = squircle_mask(S, R)
base.paste(bg, (0, 0), mask)

# Soft radial glow, upper left
glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
gd = ImageDraw.Draw(glow)
gd.ellipse([-S * 0.25, -S * 0.35, S * 0.85, S * 0.55], fill=(99, 102, 241, 90))
glow = glow.filter(ImageFilter.GaussianBlur(S * 0.09))
base = Image.alpha_composite(base, Image.composite(glow, Image.new("RGBA", (S, S), (0, 0, 0, 0)), mask))

# Inner top highlight line
hl = Image.new("RGBA", (S, S), (0, 0, 0, 0))
hd = ImageDraw.Draw(hl)
hd.rounded_rectangle([S * 0.012, S * 0.012, S * 0.988, S * 0.988], radius=R, outline=(255, 255, 255, 34), width=int(S * 0.006))
base = Image.alpha_composite(base, hl)

# Monogram "A" mask from a bold font
font = None
for name in ("seguibl.ttf", "segoeuib.ttf", "arialbd.ttf", "Arial Black.ttf"):
    for root in (r"C:\Windows\Fonts",):
        p = os.path.join(root, name)
        if os.path.exists(p):
            font = ImageFont.truetype(p, int(S * 0.62))
            break
    if font:
        break
if font is None:
    font = ImageFont.load_default()

tmask = Image.new("L", (S, S), 0)
td = ImageDraw.Draw(tmask)
bbox = td.textbbox((0, 0), "A", font=font)
tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
tx = (S - tw) / 2 - bbox[0]
ty = (S - th) / 2 - bbox[1] - S * 0.015
td.text((tx, ty), "A", font=font, fill=255)

# Slight glow behind the letter
lg = Image.new("RGBA", (S, S), (0, 0, 0, 0))
lg.paste((129, 140, 248, 150), (0, 0), tmask)
lg = lg.filter(ImageFilter.GaussianBlur(S * 0.03))
base = Image.alpha_composite(base, lg)

# Gradient fill for the letter
lgrad = vgrad(S, (224, 231, 255), (196, 181, 253)).convert("RGBA")
base.paste(lgrad, (0, 0), tmask)

# Subtle vignette to seat the mark
vig = Image.new("RGBA", (S, S), (0, 0, 0, 0))
vd = ImageDraw.Draw(vig)
vd.ellipse([-S * 0.2, -S * 0.2, S * 1.2, S * 1.2], outline=(0, 0, 0, 0), width=1)

final = base.resize((OUT, OUT), Image.LANCZOS)
os.makedirs(r"D:\games\anyos\src-tauri\icons", exist_ok=True)
final.save(r"D:\games\anyos\src-tauri\icons\source.png")
print("wrote source.png", final.size)
