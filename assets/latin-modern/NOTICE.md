Rahul TeX uses Latin Modern 2.005 by Bogusław Jackowski and Janusz M. Nowacki under the accompanying GUST Font License. The bundled glyph data retains the outlines, hints, and private dictionaries of the supported characters from seven OpenType faces. Advance widths and glyph bounds come from the corresponding AFM files. Font-relative spacing uses the quad from the TFM files.

The four unmodified 10-point Roman OpenType files provide regular, bold, italic and bold italic faces for explicit font selection. Their original copyright and font names are retained.

To regenerate the glyph data, run `python3 tools/prepare-latin-modern.py /path/to/lm.zip` with FontTools installed. This is only needed for asset updates. The full font distribution includes the original fonts, metrics, sources, and documentation. [Latin Modern distribution](https://mirrors.ctan.org/fonts/lm.zip)
