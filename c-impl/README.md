# tdfiglet

Because your figlet ascii sucks.

![screenshot](./screenshot.png)

All known TDF fonts (1198) are included.

## Installation

```
make
sudo make install
```

## Usage

If you're just trying to spam irc `tdfiglet -cm yes hello` will suffice.

Line breaks within an input argument advance by the tallest glyph's declared
height, allowing descenders to overlap the following line as in TheDraw.

```
usage: tdfiglet [options] -f [font] input

    -f [font] Specify font file used.
    -j l|r|c  Justify left, right, or center.  Default is left.
    -w n      Set screen width.  Default is 80.
    -c a|m    Color format ANSI or mirc.  Default is ANSI.
    -e u|a    Encode as unicode or ASCII.  Default is unicode.
    -i        List font blocks.
    -n index|name Select font block (default 0).
    -o 0..18  Outline style (default 9).
    -F 0..255 ANSI foreground for block/outline fonts.
    -b i|b|c  Ignore blink, ANSI blink, or iCE color.
    -r        Use random font.
    -h        Print usage.
```
