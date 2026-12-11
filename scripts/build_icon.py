from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parents[1]
out = root / "dist"
out.mkdir(parents=True, exist_ok=True)
size = 512
im = Image.new("RGBA", (size, size), (8, 4, 25, 255))
d = ImageDraw.Draw(im)
d.rounded_rectangle((8, 8, 504, 504), radius=96, fill=(19, 8, 48, 255), outline=(153, 72, 255, 255), width=12)
d.ellipse((70, 42, 442, 414), outline=(137, 55, 255, 255), width=18)
d.polygon([(150,145),(194,65),(256,119),(318,65),(362,145),(316,178),(256,150),(196,178)], fill=(171,83,255,255), outline=(255,255,255,255))
d.polygon([(90,210),(256,155),(422,210),(256,270)], fill=(112,220,63,255), outline=(15,8,28,255))
d.polygon([(90,210),(256,270),(256,410),(90,345)], fill=(116,70,37,255), outline=(15,8,28,255))
d.polygon([(256,270),(422,210),(422,345),(256,410)], fill=(75,42,34,255), outline=(15,8,28,255))
d.line([(90,210),(256,270),(422,210)], fill=(20,10,35,255), width=12)
try:
    font = ImageFont.truetype("arialbd.ttf", 65)
except OSError:
    font = ImageFont.load_default()
d.text((256, 454), "GOJO", font=font, anchor="mm", fill="white", stroke_width=4, stroke_fill=(24,4,50,255))
im.save(out / "gojo-icon.png")
im.save(out / "gojo.ico", format="ICO", sizes=[(256,256),(128,128),(64,64),(48,48),(32,32),(16,16)])
print("Gojo icon generated.")
