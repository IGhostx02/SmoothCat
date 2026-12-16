# Cuts the static font weights the app embeds out of Google Fonts' variable files (SIL OFL 1.1).
#   python assets/make_fonts.py <folder with figtree.ttf, fraunces.ttf>
# Sources: github.com/google/fonts/tree/main/ofl/{figtree,fraunces}
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

src, out = Path(sys.argv[1]), Path(__file__).parent / "fonts"
out.mkdir(exist_ok=True)
jobs = [
    ("figtree.ttf", {"wght": 400}, "Figtree-Regular.ttf"),
    ("figtree.ttf", {"wght": 500}, "Figtree-Medium.ttf"),
    ("figtree.ttf", {"wght": 600}, "Figtree-SemiBold.ttf"),
    ("figtree.ttf", {"wght": 700}, "Figtree-Bold.ttf"),
    # WONK 1 is the font's default, so it is what the browser draws (0 changes n, h, m...)
    # the design uses font-optical-sizing: auto (opsz = font size), so cut the sizes it uses:
    # 19 (small titles), 26 (section headings), 38 (page title, drop cap)
    ("fraunces.ttf", {"wght": 600, "opsz": 19, "SOFT": 0, "WONK": 1}, "Fraunces-SemiBold-19.ttf"),
    ("fraunces.ttf", {"wght": 600, "opsz": 26, "SOFT": 0, "WONK": 1}, "Fraunces-SemiBold-26.ttf"),
    ("fraunces.ttf", {"wght": 600, "opsz": 38, "SOFT": 0, "WONK": 1}, "Fraunces-SemiBold-38.ttf"),
]
for file, axes, name in jobs:
    f = instantiateVariableFont(TTFont(src / file), axes, updateFontNames=file.startswith("figtree"))  # real names, so GDI (tray menu) can pick a weight
    f.save(out / name)
    print(name, (out / name).stat().st_size)
# The quote ("A good glide...") in the prototype is drawn by the browser as a *synthesized* italic:
# its italic file never loads, so Chrome slants the roman 14 degrees (skew 0.25). Match what the
# design actually shows: roman Fraunces at opsz 21 (500, as egui draws a touch lighter than Chrome), every outline skewed the same way.
f = instantiateVariableFont(TTFont(src / "fraunces.ttf"), {"wght": 500, "opsz": 21, "SOFT": 0, "WONK": 1})
glyf = f["glyf"]
for name in f.getGlyphOrder():
    g = glyf[name]
    if g.isComposite():
        for c in g.components:
            c.x += round(c.y * 0.25)
    elif g.numberOfContours > 0:
        g.coordinates.transform(((1, 0), (0.25, 1)))  # x' = x + 0.25 y
    g.recalcBounds(glyf)
    if hasattr(g, "xMin"):  # keep the stored side bearing in step with the slanted outline
        f["hmtx"][name] = (f["hmtx"][name][0], g.xMin)
f.save(out / "Fraunces-Italic.ttf")
print("Fraunces-Italic.ttf (slanted roman)", (out / "Fraunces-Italic.ttf").stat().st_size)
for lic in ("figtree-OFL.txt", "fraunces-OFL.txt"):
    (out / lic).write_bytes((src / lic).read_bytes())
