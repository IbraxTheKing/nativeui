# Régénère nativeui-icons.ttf depuis les tracés de src/icon_paths.rs (pip install fonttools) :
#   python3 icons/build_font.py src/icon.rs src/icon_paths.rs icons/nativeui-icons.ttf
import re, sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.svgLib.path import parse_path
src = open(sys.argv[1]).read()
order = re.findall(r'StandardIcon::([A-Za-z]+)', re.search(r'pub const ALL.*?\];', src, re.S).group(0))
paths = dict(re.findall(r'^\s+([A-Za-z]+) => "([^"]+)",', open(sys.argv[2]).read(), re.M))
names = ['.notdef'] + [f'i{n}' for n in order]
glyphs = {'.notdef': TTGlyphPen(None).glyph()}
cmap = {}
for i, n in enumerate(order):
    pen = TTGlyphPen(None)
    # 256 unités SVG (y vers le bas) -> 1024 unités de police, ligne de base à y=224.
    tp = TransformPen(Cu2QuPen(pen, 1.0, reverse_direction=True), (4, 0, 0, -4, 0, 896))
    parse_path(paths[n], tp)
    glyphs[f'i{n}'] = pen.glyph()
    cmap[0xE000 + i] = f'i{n}'
fb = FontBuilder(1024, isTTF=True)
fb.setupGlyphOrder(names)
fb.setupCharacterMap(cmap)
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({g: (1024, 0) for g in names})
fb.setupHorizontalHeader(ascent=896, descent=-128)
fb.setupNameTable({'familyName': 'NativeUI Icons', 'styleName': 'Regular'})
fb.setupOS2(sTypoAscender=896, sTypoDescender=-128, usWinAscent=896, usWinDescent=128)
fb.setupPost()
fb.save(sys.argv[3])
print(len(order), 'glyphes')
