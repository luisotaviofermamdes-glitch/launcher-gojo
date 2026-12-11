from pathlib import Path
import cairosvg
from PIL import Image
root = Path(__file__).resolve().parents[1]
png = root / "dist" / "gojo-icon.png"
ico = root / "dist" / "gojo.ico"
png.parent.mkdir(parents=True, exist_ok=True)
cairosvg.svg2png(url=str(root / "assets" / "gojo-icon.svg"), write_to=str(png), output_width=512, output_height=512)
Image.open(png).save(ico, format="ICO", sizes=[(256,256),(128,128),(64,64),(48,48),(32,32),(16,16)])
print(f"Icon generated: {ico}")