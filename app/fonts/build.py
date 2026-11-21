"""Builds the app's fonts from Instrument Sans and Instrument Serif.

Paceless Sans has static instances of Instrument Sans in the weights of the app and Paceless Serif
is Instrument Serif. Both get digits of equal width by default, since Slint can't turn on `tnum`,
so times, durations and the focus clock don't shift while they change.

    python3 -m venv venv && venv/bin/pip install fonttools
    venv/bin/python build.py InstrumentSans[wdth,wght].ttf InstrumentSerif-Regular.ttf

The sources come from https://github.com/google/fonts/tree/main/ofl.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

OUT = Path(__file__).parent
DIGITS = "0123456789"
# The weights of `Theme.regular`, `Theme.medium` and `Theme.semibold`
WEIGHTS = {400: "Regular", 500: "Medium", 600: "SemiBold"}


def tabular_from_feature(font):
    """Maps the digits to their glyphs of the `tnum` feature."""
    gsub = font["GSUB"].table
    swaps = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag != "tnum":
            continue
        for index in record.Feature.LookupListIndex:
            for subtable in gsub.LookupList.Lookup[index].SubTable:
                swaps.update(getattr(subtable, "mapping", {}))
    for table in font["cmap"].tables:
        for code, glyph in table.cmap.items():
            if chr(code) in DIGITS and glyph in swaps:
                table.cmap[code] = swaps[glyph]


def tabular_by_centering(font):
    """Gives the digits the width of the widest one and centers them in it."""
    cmap = font.getBestCmap()
    metrics = font["hmtx"].metrics
    glyphs = font["glyf"]
    width = max(metrics[cmap[ord(digit)]][0] for digit in DIGITS)
    for digit in DIGITS:
        name = cmap[ord(digit)]
        advance, bearing = metrics[name]
        shift = (width - advance) // 2
        glyph = glyphs[name]
        if glyph.isComposite():
            for component in glyph.components:
                component.x += shift
        else:
            glyph.coordinates.translate((shift, 0))
        glyph.recalcBounds(glyphs)
        metrics[name] = (width, bearing + shift)


def rename(font, family, style):
    """Renames the font, as the license reserves the original names for unmodified fonts."""
    full = f"{family} {style}" if style != "Regular" else family
    postscript = f"{family}-{style}".replace(" ", "")
    names = font["name"]
    # The typographic names of the variable font would group the instances under the old family
    names.names = [n for n in names.names if n.nameID not in (16, 17, 21, 22, 25)]
    regular = style in ("Regular", "Bold")
    for id, value in {
        1: family if regular else f"{family} {style}",
        2: style if regular else "Regular",
        3: f"{postscript};paceless",
        4: full,
        6: postscript,
        16: family,
        17: style,
    }.items():
        names.setName(value, id, 3, 1, 0x409)
        names.setName(value, id, 1, 0, 0)


def save(font, family, style):
    rename(font, family, style)
    path = OUT / f"{family.replace(' ', '')}-{style}.ttf"
    font.save(path)
    print(path.name, path.stat().st_size // 1024, "KiB")


def main(sans, serif):
    for weight, style in WEIGHTS.items():
        font = instantiateVariableFont(TTFont(sans), {"wght": weight, "wdth": 100}, updateFontNames=False)
        font["OS/2"].usWeightClass = weight
        tabular_from_feature(font)
        save(font, "Paceless Sans", style)

    font = TTFont(serif)
    tabular_by_centering(font)
    save(font, "Paceless Serif", "Regular")


if __name__ == "__main__":
    main(*sys.argv[1:])
