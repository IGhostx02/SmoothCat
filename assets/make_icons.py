# Regenerates the app's icon files from the designer's exports in handoff-new/assets.
#   python assets/make_icons.py
# page-surfer       -> exe (.ico), taskbar and the Try page icons
# head-and-mouse    -> the "Default (all apps)" profile glyph, title-bar and tray icons
import shutil
from pathlib import Path
from PIL import Image

here = Path(__file__).parent
src = here.parent / "handoff-new" / "assets"

def rgba(name, n):
    return Image.open(src / f"{name}-{n}.png").convert("RGBA").tobytes()

shutil.copy(src / "app-icon.ico", here / "app.ico")
shutil.copy(src / "app-icon-page-surfer-512.png", here / "icon-512.png")
shutil.copy(src / "app-icon-page-surfer-32.png", here / "tray.png")
(here / "surfer.rgba").write_bytes(rgba("app-icon-page-surfer", 256))  # Try page hero + end card
(here / "tray.rgba").write_bytes(rgba("default-profile-icon-head-and-mouse", 32))
(here / "window.rgba").write_bytes(rgba("app-icon-page-surfer", 256))  # taskbar / Alt+Tab
(here / "profile.rgba").write_bytes(rgba("default-profile-icon-head-and-mouse", 64))
# scrollbar-slide  -> the big in-app icon (header, Try page hero, end card)
# the export has a faint haze round the tile: drop it, then crop to the tile itself
im = Image.open(here / "icons" / "01-scrollbar-slide.webp").convert("RGBA")
im.putalpha(im.getchannel("A").point(lambda a: 0 if a < 60 else a))
im = im.crop(im.getchannel("A").point(lambda a: 255 if a > 128 else 0).getbbox())
(here / "inside.rgba").write_bytes(im.resize((256, 256), Image.LANCZOS).tobytes())
print("ok")
