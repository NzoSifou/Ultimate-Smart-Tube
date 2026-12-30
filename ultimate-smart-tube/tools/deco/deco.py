"""Décorations festives : dessine chaque planche de deco.html avec Chrome (sans fenêtre), réduit ses couleurs et la
range dans assets/deco/<fête>.png. Aperçu : python tools/deco/deco.py --preview sortie.png"""
import subprocess, sys, os, tempfile
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageDraw
H = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(H, '..', '..', 'assets', 'deco')
TH = ['xmas', 'ny', 'epiph', 'lunar', 'valentin', 'carnaval', 'patrick', 'avril', 'paques', 'muguet', 'musique', 'juillet', 'halloween']
CH = r'C:\Program Files\Google\Chrome\Application\chrome.exe'

def render(t):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
        p = os.path.join(d, 'o.png')
        subprocess.run([CH, '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1',
                        '--user-data-dir=' + os.path.join(d, 'u'), '--default-background-color=00000000', '--window-size=360,360',
                        '--screenshot=' + p, 'file:///' + H.replace('\\', '/') + '/deco.html?t=' + t],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60)
        return Image.open(p).convert('RGBA').crop((0, 0, 360, 360))

def compose(a, w=720, h=405, k=1.0):
    """même placement que ui_deco.rs"""
    im = Image.new('RGBA', (w + 160, h + 130), (15, 15, 15, 255)); x, y = 70, 60
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((x - 9, y - 9, x + w + 9, y + h + 9), 22, fill=(241, 241, 241))
    d.rounded_rectangle((x, y, x + w, y + h), 13, fill=(96, 118, 140))
    n = max(1, round((w - 8) / (192 * k))); sw = (w - 8) / n
    for i in range(n):
        s = a.crop((0, 0, 192, 72)).resize((round(sw * (i + 1)) - round(sw * i), round(72 * k)), Image.LANCZOS)
        im.alpha_composite(s, (round(x + 4 + sw * i), round(y - 4.5 - 12 * k)))
    for (cx, cy, cw, ch, ax, ay, px, py) in [(0, 76, 176, 136, 16, 30, x, y), (184, 76, 176, 136, 144, 40, x + w, y), (0, 216, 176, 144, 16, 126, x, y + h)]:
        s = a.crop((cx, cy, cx + cw, cy + ch)).resize((round(cw * k), round(ch * k)), Image.LANCZOS)
        im.alpha_composite(s, (round(px - ax * k), round(py - ay * k)))
    return im

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    pv = sys.argv[sys.argv.index('--preview') + 1] if '--preview' in sys.argv else None
    only = [x for x in sys.argv[1:] if x in TH] or TH
    ims = []
    with ThreadPoolExecutor(4) as ex:
        imgs = list(ex.map(render, only))
    for t, a in zip(only, imgs):
        a.save(os.path.join(OUT, t + '.png'), optimize=True)
        ims.append(compose(a))
    if pv:
        c = 2 if len(ims) > 1 else 1
        W, H2 = ims[0].size
        s = Image.new('RGB', (W * c, H2 * ((len(ims) + c - 1) // c)))
        for i, m in enumerate(ims):
            s.paste(m.convert('RGB'), (W * (i % c), H2 * (i // c)))
        s.save(pv)
    print({t: os.path.getsize(os.path.join(OUT, t + '.png')) for t in only})
