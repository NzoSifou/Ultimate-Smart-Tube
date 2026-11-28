# yt_icons.py <svg_dir> <fonts_dir> [preview.png] : remplace les icônes Material des polices icons-o.ttf / icons-f.ttf par
# celles de YouTube (pack « youtube_outline_experimental » / « youtube_fill_experimental », tracés SVG 24×24 servis
# par fonts.gstatic.com/s/i/youtube_<outline|fill>_experimental/<nom>/v<N>/24px.svg, ceux du site et de l'appli TV).
# Mêmes codes que fonts/icons.txt : le code Rust (ic::*) ne change pas. Sans version pleine, le contour sert aux deux.
import sys, os, re
from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.svgLib.path import parse_path

# nom Material (fonts/icons.txt) -> nom YouTube
MAP = {
    'thumb_up': 'thumb_up', 'thumb_down': 'thumb_down', 'chat': 'text_bubble', 'comment': 'text_bubble',
    'chat_bubble': 'text_bubble', 'mode_comment': 'text_bubble', 'bookmark': 'bookmark', 'closed_caption': 'closed_captions',
    'settings': 'gear', 'notifications': 'bell', 'notifications_active': 'bell', 'notifications_off': 'bell_slash',
    'mic': 'mic', 'search': 'search', 'home': 'home', 'subscriptions': 'subscriptions', 'video_library': 'play_square_stack',
    'sports_esports': 'gaming', 'podcasts': 'podcast', 'sensors': 'live', 'album': 'youtube_music', 'newspaper': 'news',
    'trophy': 'trophy', 'emoji_events': 'trophy', 'skip_previous': 'skip_previous', 'skip_next': 'skip_next',
    'pause': 'pause', 'play_arrow': 'play', 'chevron_right': 'chevron_right', 'chevron_left': 'chevron_left',
    'backspace': 'backspace', 'language': 'globe', 'history': 'history', 'schedule': 'clock', 'playlist_play': 'playlist',
    'account_circle': 'person_circle', 'add': 'add', 'check': 'check', 'more_vert': 'overflow_vertical',
    'replay': 'arrow_counterclockwise', 'speed': 'speedometer', 'volume_up': 'volume_max', 'close': 'x',
    'keyboard': 'keyboard', 'arrow_back': 'arrow_left', 'favorite': 'heart', 'share': 'share', 'playlist_add': 'playlist_add',
    'music_note': 'audio', 'live_tv': 'tv', 'smart_display': 'video', 'explore': 'compass', 'whatshot': 'trending',
    'watch_later': 'clock', 'playlist_add_check': 'playlist_check', 'lightbulb': 'lightbulb', 'person': 'person', 'hd': 'hd',
    'high_quality': 'hd', 'subtitles': 'subtitles', 'queue_music': 'queue', 'visibility': 'eye', 'visibility_off': 'eye_slash',
    'swap_vert': 'sort', 'palette': 'paint_palette', 'repeat': 'repeat', 'bug_report': 'bug', 'bedtime': 'moon', 'flag': 'flag',
    'arrow_upward': 'arrow_up', 'person_remove': 'person_x', 'info': 'info_circle', 'trending_up': 'arrow_trend_up',
    'expand_more': 'chevron_down', 'volume_off': 'volume_mute', 'refresh': 'arrow_clockwise', 'lock': 'lock',
    'lock_open': 'lock_open', 'help': 'help_circle', 'system_update_alt': 'download',
}


def glyph(d):
    tt = TTGlyphPen(None)
    # SVG (y vers le bas, 24 unités) -> police (y vers le haut, boîte de 960 au-dessus de la ligne de base)
    parse_path(d, TransformPen(Cu2QuPen(tt, 0.5, reverse_direction=True), (40, 0, 0, -40, 0, 960)))
    return tt.glyph()


def paths(svg):
    return ' '.join(re.findall(r'<path[^>]* d="([^"]+)"', svg))


def main():
    src, out = sys.argv[1:3]
    cps = {}
    for l in open(os.path.join(out, 'icons.txt'), encoding='utf8'):
        n, c = l.split()
        cps[n] = int(c, 16)
    for suf, kind in (('o', 'outline'), ('f', 'fill')):
        p = os.path.join(out, f'icons-{suf}.ttf')
        f = TTFont(p)
        order = f.getGlyphOrder()
        done = 0
        for mn, yn in MAP.items():
            if mn not in cps:
                continue
            fp = os.path.join(src, f'{yn}.{kind}.svg')
            if not os.path.exists(fp):
                fp = os.path.join(src, f'{yn}.outline.svg')
            if not os.path.exists(fp):
                print('absente :', yn)
                continue
            g = glyph(paths(open(fp, encoding='utf8').read()))
            name = 'yt_' + mn
            if name not in order:
                order.append(name)
            f['glyf'][name] = g
            g.recalcBounds(f['glyf'])
            f['hmtx'][name] = (960, g.xMin if hasattr(g, 'xMin') else 0)
            for t in f['cmap'].tables:
                if t.isUnicode():
                    t.cmap[cps[mn]] = name
            done += 1
        f.setGlyphOrder(order)
        f['maxp'].numGlyphs = len(order)
        f.save(p)
        print(p, done, 'icônes YouTube', os.path.getsize(p))
    if len(sys.argv) > 3:
        from PIL import Image, ImageDraw, ImageFont
        names = list(cps)
        cols, W, H = 4, 480, 64
        im = Image.new('RGB', (W * cols, H * ((len(names) + cols - 1) // cols)), (40, 40, 40))
        d = ImageDraw.Draw(im)
        fo = ImageFont.truetype(os.path.join(out, 'icons-o.ttf'), 40)
        ff = ImageFont.truetype(os.path.join(out, 'icons-f.ttf'), 40)
        for i, n in enumerate(names):
            x, y = (i % cols) * W, (i // cols) * H
            d.text((x + 8, y + 12), chr(cps[n]), font=fo, fill='white')
            d.text((x + 60, y + 12), chr(cps[n]), font=ff, fill='white')
            d.text((x + 116, y + 24), n + (' (YT)' if n in MAP else ''), fill=(255, 255, 0))
        im.save(sys.argv[3])


if __name__ == '__main__':
    main()
