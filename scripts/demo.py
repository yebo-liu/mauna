#!/usr/bin/env python3
"""Play a tour of wodu in a pseudo-terminal and save it as an animated WebP.

    uv run -q --with pyte --with pillow python3 scripts/demo.py \\
        --out assets/demo.webp --home DIR BIN

readme_shots.sh runs it with the invented documents in assets/. GitHub plays a
WebP inside the README; a video file in the repository would only be a link,
and a GIF waits for a click where the system is set to reduce motion. The tour is TOUR below: what the caption says, the keys (as
screenshot.py takes them), and how long to look at the result.
"""
import argparse, copy, os, time  # noqa: E401
from types import SimpleNamespace

from PIL import Image, ImageDraw

import screenshot as shot

TOUR = [
    ('wodu', 'finds any document by a few letters', '', 1.2),
    ('dune v3', 'type parts of its name', 'd u n e SPACE v 3', 0.9),
    ('Enter', 'a Word manuscript, tracked changes and all', 'ENTER', 2.2),
    (']c', 'go to the next change', ']c', 1.3),
    ('R', 'comments, changes and citations beside the text', 'R', 2.0),
    (']a  Enter', 'the next comment; the work it marks is missing from the references', ']a SLEEP:0.5 ENTER', 2.6),
    ('Esc  R', 'close them', 'ESC R', 0.5),
    (']r  Enter', 'a citation, and the full reference', ']r SLEEP:0.5 ENTER', 2.6),
    ('Esc', '', 'ESC', 0.3),
    (']f', 'figures, sharp in Kitty, iTerm2 and WezTerm', ']f', 2.4),
    ('Space f f', 'find another document', 'SPACE f f', 0.9),
    ('spit', 'a Markdown note, in a new tab', 's p i t SLEEP:0.6 ENTER', 2.6),
    (']u  Enter', 'follow a [[link]] to the next note', ']u SLEEP:0.7 ENTER', 2.0),
    ('Ctrl-o', 'and back', 'C-o', 1.4),
    ('Space f f', 'a conversation with Claude Code, saved as Markdown', 'SPACE f f SLEEP:0.5 c l a u d e SLEEP:0.6 ENTER', 2.4),
    ('o', 'its outline: every question, and the parts of each answer', 'o', 2.0),
    ('j  j  Enter', 'jump to the table in the first answer', 'j SLEEP:0.2 j SLEEP:0.4 ENTER', 2.2),
    ('Ctrl-h  j  j  j  Enter', 'to the code in the second', 'C-h SLEEP:0.3 j SLEEP:0.2 j SLEEP:0.2 j SLEEP:0.4 ENTER', 2.4),
    ('Ctrl-h  G  k  Enter', 'and to what it says in the end', 'C-h SLEEP:0.3 G SLEEP:0.3 k SLEEP:0.4 ENTER', 2.6),
    ('Space ,', 'every open tab, the last used first', 'SPACE ,', 2.0),
    ('Enter', 'back where you were', 'ENTER', 1.8),
]


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('bin')
    p.add_argument('--out', required=True)
    p.add_argument('--home', required=True, help='fake HOME directory')
    p.add_argument('--cols', type=int, default=110)
    p.add_argument('--rows', type=int, default=32)
    p.add_argument('--scale', type=float, default=2.0)
    p.add_argument('--quality', type=int, default=80)
    p.add_argument('--fps', type=int, default=12)
    a = p.parse_args()

    s = a.scale
    fonts = shot.Fonts(round(15 * s))
    cw, chh = round(fonts.styles[0].getlength('M')), round(19 * s)
    start, frames, caption = time.time(), [], [TOUR[0][:2]]

    def seen(screen, always=False):
        now = time.time() - start
        if always or not frames or now - frames[-1][0] >= 1 / a.fps:
            frames.append([now, None, None])
        # Within one tick the last state wins, so a frame is never half drawn.
        frames[-1][1:] = [snapshot(screen), caption[0]]

    def snapshot(screen):
        return SimpleNamespace(
            columns=screen.columns, lines=screen.lines,
            buffer={y: copy.copy(screen.buffer[y]) for y in range(screen.lines)},
            cursor=copy.copy(screen.cursor), images=screen.images)

    captions = iter(TOUR)

    def pressed(_):
        caption[0] = next(captions)[:2]

    steps = [f'{keys} SLEEP:{hold}' for _, _, keys, hold in TOUR]
    shot.run(SimpleNamespace(bin=a.bin, doc=None, args='--images', home=a.home, cols=a.cols,
                             rows=a.rows, steps=steps, wait=0.8, delay=0.13, settle=0.3, cell=(cw, chh)),
             seen, pressed)
    end = time.time() - start

    pad, bar, foot = round(12 * s), round(30 * s), round(44 * s)
    big = fonts.styles[1].font_variant(size=round(17 * s))
    small = fonts.styles[0].font_variant(size=round(15 * s))

    def draw(screen, said):
        grid = shot.render_grid(screen, fonts, cw, chh, s, 'block', 4.5)
        img = Image.new('RGB', (grid.width + 2 * pad, bar + grid.height + foot), shot.rgb(shot.BG))
        d = ImageDraw.Draw(img)
        r = round(6 * s)
        for i, c in enumerate(shot.CHROME['dots']):
            cx = round(20 * s + i * 20 * s)
            d.ellipse([cx - r, bar // 2 - r, cx + r, bar // 2 + r], fill=shot.rgb(c))
        img.paste(grid, (pad, bar))
        top = bar + grid.height + round(4 * s)
        d.rectangle([0, top, img.width, img.height], fill=shot.rgb('2b2d3a'))
        keys, text = said
        y = (top + img.height) // 2
        x = pad * 2
        d.text((x, y), keys, font=big, fill=shot.rgb('ffdd8a'), anchor='lm')
        d.text((x + big.getlength(keys) + 2 * cw, y), text, font=small, fill=shot.rgb(shot.FG),
               anchor='lm')
        return img

    pictures, holds = [], []
    for i, (at, screen, said) in enumerate(frames):
        img = draw(screen, said)
        until = frames[i + 1][0] if i + 1 < len(frames) else end
        if pictures and img.tobytes() == pictures[-1].tobytes():
            holds[-1] += until - at
        else:
            pictures.append(img)
            holds.append(until - at)
    pictures[0].save(a.out, save_all=True, append_images=pictures[1:], loop=0, quality=a.quality,
                     method=4, duration=[max(round(h * 1000), 20) for h in holds])
    print(f'{a.out}: {len(pictures)} frames, {end:.0f} s, {os.path.getsize(a.out) / 1e6:.1f} MB')


if __name__ == '__main__':
    main()
