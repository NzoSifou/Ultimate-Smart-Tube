# icons.py <dl_dir> <out_dir> <preview.png> : instancie Material Symbols Rounded (FILL 0/1, wght 400, opsz 24) et ne garde que les icônes utiles
import sys, os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset
from PIL import Image, ImageDraw, ImageFont
dl, out, prev = sys.argv[1:4]
NAMES = """thumb_up thumb_down chat comment chat_bubble mode_comment bookmark closed_caption settings notifications
notifications_active notifications_off mic search home subscriptions video_library sports_esports podcasts sensors album
newspaper trophy emoji_events skip_previous skip_next pause play_arrow chevron_right chevron_left backspace language history
schedule playlist_play account_circle add logout check more_vert replay forward_10 replay_10 speed volume_up close keyboard
space_bar arrow_back favorite share playlist_add music_note live_tv smart_display explore whatshot watch_later
playlist_add_check lightbulb person tune hd high_quality subtitles queue_music radio_button_checked
visibility visibility_off swap_vert palette dns view_list exit_to_app repeat bug_report aspect_ratio bedtime record_voice_over flag feedback add_comment arrow_upward person_remove info trending_up expand_more volume_off refresh lock lock_open login help system_update_alt""".split()
cp = {}
for l in open(os.path.join(dl, 'rounded.codepoints'), encoding='utf8'):
    n, c = l.split()
    cp.setdefault(n, int(c, 16))
missing = [n for n in NAMES if n not in cp]
print('absentes :', missing)
names = [n for n in NAMES if n in cp]
for fill, suf in ((0, 'o'), (1, 'f')):
    f = TTFont(os.path.join(dl, 'rounded.ttf'))
    f = instancer.instantiateVariableFont(f, {'FILL': fill, 'wght': 400, 'GRAD': 0, 'opsz': 24})
    o = subset.Options(); o.layout_features = []; o.name_IDs = ['*']; o.notdef_outline = False; o.hinting = False
    s = subset.Subsetter(o); s.populate(unicodes=[cp[n] for n in names]); s.subset(f)
    p = os.path.join(out, f'icons-{suf}.ttf'); f.save(p); print(p, os.path.getsize(p))
# aperçu : nom + glyphe contour + plein
cols = 4; W = 480; H = 64
im = Image.new('RGB', (W * cols, H * ((len(names) + cols - 1) // cols)), (40, 40, 40)); d = ImageDraw.Draw(im)
fo = ImageFont.truetype(os.path.join(out, 'icons-o.ttf'), 40); ff = ImageFont.truetype(os.path.join(out, 'icons-f.ttf'), 40)
for i, n in enumerate(names):
    x, y = (i % cols) * W, (i // cols) * H
    d.text((x + 8, y + 12), chr(cp[n]), font=fo, fill='white'); d.text((x + 60, y + 12), chr(cp[n]), font=ff, fill='white')
    d.text((x + 116, y + 24), n, fill=(255, 255, 0))
im.save(prev)
open(os.path.join(out, 'icons.txt'), 'w').write(''.join(f'{n} {cp[n]:04x}\n' for n in names))

# logo officiel des Shorts (U+E900), absent de Material Symbols
import subprocess
subprocess.run([sys.executable, os.path.join(os.path.dirname(__file__), "shorts_glyph.py"), out], check=True)
open(os.path.join(out, "icons.txt"), "a").write("shorts e900
")
