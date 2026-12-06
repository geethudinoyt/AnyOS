"""Dump GL-related strings from libvirglrenderer."""
import re

path = r"C:\Program Files\qemu\libvirglrenderer-1.dll"
data = open(path, "rb").read()

for pat in [rb"Could not", rb"libEGL", rb"libGLES", rb"opengl", rb"vulkan", rb"VENUS", rb"venus"]:
    hits = [m.start() for m in re.finditer(pat, data, re.IGNORECASE)][:3]
    print(pat, "->", len(hits))
    for i in hits:
        print("   ", data[max(0, i - 60):i + 80].replace(b"\x00", b" ").decode("latin-1"))
