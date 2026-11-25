# shorts_glyph.py <fonts_dir> : ajoute le logo officiel des Shorts (tracés SVG 24×24 du site YouTube, contour et plein)
# aux polices d'icônes icons-o.ttf / icons-f.ttf, au code U+E900 (ic::SHORTS). Relancé par icons.py.
import sys, os
from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.svgLib.path import parse_path

CP = 0xE900
PATHS = {
    'o': 'm13.467 1.19-8 4.7a5 5 0 00-.255 8.46 5 5 0 005.32 8.462l8-4.7a5 5 0 00.258-8.462 5 5 0 001.641-6.464l-.12-.217a5 5 0 00-6.844-1.78m5.12 2.79a2.999 2.999 0 01-1.067 4.107l-1.327.78a1 1 0 00.096 1.775l.943.423a3 3 0 01.288 5.323l-8 4.7a3 3 0 01-3.039-5.173l1.327-.78a1 1 0 00-.097-1.775l-.942-.423a3 3 0 01-.288-5.323l8-4.7a3 3 0 014.106 1.066ZM15 12l-5-3v6l5-3Z',
    'f': 'm13.974 2.052-8 4.7a4 4 0 00.385 7.097l.942.423-1.327.78a4 4 0 004.052 6.897l8-4.7a4.001 4.001 0 00-.384-7.096L16.7 9.73l1.326-.78a4 4 0 10-4.052-6.897ZM10 15V9l5 3-5 3Z',
}


def add(path, d):
    f = TTFont(path)
    name = 'shorts'
    tt = TTGlyphPen(None)
    # SVG (y vers le bas, 24 unités) -> police (y vers le haut, boîte de 960 au-dessus de la ligne de base)
    parse_path(d, TransformPen(Cu2QuPen(tt, 0.5, reverse_direction=True), (40, 0, 0, -40, 0, 960)))
    g = tt.glyph()
    order = f.getGlyphOrder()
    if name not in order:
        f.setGlyphOrder(order + [name])
    f['glyf'][name] = g
    g.recalcBounds(f['glyf'])
    f['hmtx'][name] = (960, g.xMin)
    for t in f['cmap'].tables:
        if t.isUnicode():
            t.cmap[CP] = name
    f['maxp'].numGlyphs = len(f.getGlyphOrder())
    f.save(path)
    print(path, os.path.getsize(path))


if __name__ == '__main__':
    out = sys.argv[1]
    for suf, d in PATHS.items():
        add(os.path.join(out, f'icons-{suf}.ttf'), d)
