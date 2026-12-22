"""HUD icons (10x10, order: frontend_art.HUD_ICONS) and emotes (18x18, order: frontend_art.EMOTE_ART): a
parchment bubble with one picture in it. All pixels are set by hand with the letters of ui_small.KEY."""
from __future__ import annotations

from artkit import BONE, INK, Spr
from frontend_art import EMOTE_ART, HUD_ICONS
from redraw.ui_small import art, cut_box, strip

HUD = {
    "coin": [
        "...KKKK...",
        ".KKfeeeKK.",
        ".KfeeeedK.",
        "KfeeaaeddK",
        "KeeeaaeddK",
        "KeeeaaedcK",
        "KeeeaaddcK",
        ".KeddddcK.",
        ".KKdccbKK.",
        "...KKKK..."],
    "points": [                             # a mastery spark: four long points, not a coin
        "....KK....",
        "...KfeK...",
        "...KfeK...",
        ".KKffeeKK.",
        "KfffffeedK",
        "KeeefeeddK",
        ".KKeeddKK.",
        "...KedK...",
        "...KdcK...",
        "....KK...."],
    "fury": [
        "....KK....",
        "...KjK....",
        "..KjjjK.K.",
        ".KjjjjKKjK",
        ".KijjljjjK",
        "KiijlljjjK",
        "KiijlmljiK",
        "KhijmmliiK",
        ".KhilmliK.",
        "..KKKKKK.."],
    "solo": [
        "...KKKK...",
        "..KZYYXK..",
        "..KYYYXK..",
        "..KYYXWK..",
        "..KKXWKK..",
        ".KKKKKKKK.",
        "KZYYYYYXXK",
        "KYYYYYXXWK",
        "KYYYYXXWWK",
        "KKKKKKKKKK"],
    "online": [
        "......KKK.",
        ".KKK.KEEDK",
        "KZYXKKEDCK",
        "KYYXKKDDCK",
        "KYXWK.KKK.",
        ".KKK.KKKK.",
        "KKKKKKEDDK",
        "KZYYXXKDDK",
        "KYYXXWKDCK",
        "KKKKKKKKKK"],
    "connecting": [                         # rising bars, the last one still dark
        "......KKKK",
        "......K44K",
        "......K22K",
        "...KKKK22K",
        "...KeeK22K",
        "...KeeK22K",
        "KKKKddK22K",
        "KeeKddK22K",
        "KddKccK22K",
        "KKKKKKKKKK"],
    "host": [
        "..........",
        "K...KK...K",
        "KK.KffK.KK",
        "KfKKeeKKeK",
        "KfeKeeKedK",
        "KeeeeeeedK",
        "KeqqeeqqdK",
        "KeqpeeqpdK",
        "KdddddddcK",
        "KKKKKKKKKK"],
    "zone": [                               # a pin
        "..KKKKKK..",
        ".KsrrrrqK.",
        "KsrrKKrqqK",
        "KrrKKKKqqK",
        "KrrKKKKqpK",
        "KrrrKKqqpK",
        ".KrrqqqpK.",
        "..KrqqpK..",
        "...KqpK...",
        "....KK...."],
    "offline": [                            # the dark bars, struck out
        "qqKKqqKKKK",
        "KqqqqKK44K",
        ".KrrK.K33K",
        "KqqqqKK33K",
        "qqKKqqK33K",
        "KK.KKKK33K",
        "...K44K33K",
        "KKKK33K33K",
        "K44K33K33K",
        "KKKKKKKKKK"],
    "chat": [
        ".KKKKKKKK.",
        "KZZZZZZZZK",
        "KYYYYYYYYK",
        "KYKKYKKYKK",
        "KYKKYKKYKK",
        "KYYYYYYYYK",
        "KXXYYXXXXK",
        ".KKXYKKKK.",
        "..KXK.....",
        "..KK......"],
    "potion": [
        "..KKKKKK..",
        "...K87K...",
        "...K65K...",
        "..KK54KK..",
        ".K6KKKK5K.",
        "K6ssrrqq4K",
        "K6srrrqq4K",
        "K5srrqqp4K",
        ".K5qqqp4K.",
        "..KKKKKK.."],
}


# --- emotes ------------------------------------------------------------------------------------
def face(tones, *features):
    """A 12x11 head in three tones; `features` = (letter, (x, y) ...)."""
    hi, mid, lo = tones
    rows = ["....KKKK....", "..KK1112KK..", ".K11222222K.", ".K12222222K.", "K1122222222K", "K1222222223K",
            "K2222222223K", ".K22222223K.", ".K22222233K.", "..KK3333KK..", "....KKKK...."]
    grid = [list(r.replace("1", hi).replace("2", mid).replace("3", lo)) for r in rows]
    for ch, *spots in features:
        for x, y in spots:
            grid[y][x] = ch
    return ["".join(r) for r in grid]


def span(x0, x1, *ys):
    return [(x, y) for y in ys for x in range(x0, x1 + 1)]


PICTURE = {
    "wave": [                               # an open hand
        "....KKKK....",
        "..KK9K9KKK..",
        ".K9K9K9K9K..",
        ".K9K9K9K9K..",
        ".K9K9K9K9KK.",
        ".K999999KK9K",
        ".K9999999K9K",
        ".K99999999K.",
        ".K8999998K..",
        "..K88888K...",
        "...KKKKK...."],
    "heart": [
        "..KKK..KKK..",
        ".KrrqKKqqqK.",
        "KrssqqqqqqpK",
        "KrsqqqqqqppK",
        "KrqqqqqqqppK",
        "KqqqqqqqpppK",
        ".KqqqqqpppK.",
        "..KqqqpppK..",
        "...KqpppK...",
        "....KppK....",
        ".....KK....."],
    "laugh": face("fed", ("K", (2, 4), (3, 3), (4, 4), (7, 4), (8, 3), (9, 4)), ("Z", *span(3, 8, 6)),
                  ("o", *span(3, 8, 7), *span(4, 7, 8))),
    "cheer": [
        ".....KK.....",
        "....KffK....",
        "....KfeK....",
        "KKKKffeeKKKK",
        "KfffffeeeedK",
        ".KffeeeeedK.",
        "..KeeeeedK..",
        "..KeeeeddK..",
        ".KeeeddddcK.",
        ".KddKKKKccK.",
        ".KKK....KKK."],
    "thumbs": [
        ".....KKK....",
        "....K99K....",
        "....K98K....",
        "...K998KKKK.",
        "KKKK9998888K",
        "KQPK999KKKKK",
        "KQPK9998888K",
        "KQPK999KKKKK",
        "KQPK9998888K",
        "KPOK88877KK.",
        "KKKKKKKKK..."],
    "question": [
        "...PPPPPP...",
        "..PPPPPPPP..",
        "..PPP..PPP..",
        ".......PPP..",
        "......PPPP..",
        ".....PPPP...",
        ".....PPP....",
        ".....PPP....",
        "............",
        ".....PPP....",
        ".....PPP...."],
    "alert": [
        "....pppp....",
        "....pppp....",
        "....pppp....",
        "....pppp....",
        "....pppp....",
        "....pppp....",
        ".....pp.....",
        ".....pp.....",
        "............",
        "....pppp....",
        "....pppp...."],
    "sad": face("SRQ", ("K", (2, 4), (3, 3), (9, 4), (8, 3), *span(3, 3, 5), *span(8, 8, 5), *span(4, 7, 7), (3, 8), (8, 8)),
                ("Z", *span(8, 9, 6, 7))),
    "angry": face("rqp", ("K", (2, 3), (3, 3), (3, 4), (4, 4), (9, 3), (8, 3), (8, 4), (7, 4), (4, 5), (7, 5),
                          *span(4, 7, 7), (3, 8), (8, 8))),
    "sleepy": [
        "....0000000.",
        "....0000000.",
        "........000.",
        ".......000..",
        "......000...",
        ".....000....",
        "&&&&.0000000",
        "..&&.0000000",
        ".&&.........",
        "&&..........",
        "&&&&........"],
    "sit": [
        "...KKKK.....",
        "...K99K.....",
        "...K98K.....",
        "..KKKKK.....",
        "..KrqqK.....",
        "..KrqqKKKK..",
        "..KrqQQQPK..",
        ".KKKKKKQPK..",
        ".K8877KQPK..",
        ".KKKKKKQPKK.",
        ".K7KK7KKKKK."],
    "lean": [
        ".....KKKK.K4",
        ".....K99K.K4",
        ".....K98K.K3",
        "....KKKKKKK3",
        "....KrqqqKK4",
        "...KrqqqKKK4",
        "...KqqqK..K3",
        "..KQQPK...K4",
        ".KQQPK....K4",
        ".KQPK.....K3",
        ".KKKK.....K3"],
    "dance": [
        "...000000000",
        "...000000000",
        "...00.....00",
        "...00.....00",
        "...00.....00",
        "...00.....00",
        "...00.....00",
        ".0000..00000",
        "00000.000000",
        "00000.00000.",
        ".000...000.."],
    "photo": [
        "............",
        "...KKKKK....",
        "KKKK555KKKKK",
        "K5544444KeeK",
        "K444KKKKKKKK",
        "K44KFEEDK33K",
        "K44KEEDDK33K",
        "K43KEDDCK32K",
        "K33KKDCKK22K",
        "K3222KK2222K",
        "KKKKKKKKKKKK"],
    # a paw print: come here, you
    "call": [
        "............",
        "...KK..KK...",
        "..K55KK55K..",
        "..K44KK44K..",
        "KK.KK..KK.KK",
        "K5K.KKKK.K5K",
        "K4KK5554KK4K",
        ".KK555444KK.",
        "..K444443K..",
        "..K43KK33K..",
        "...KK..KK..."],
}


def emote(name):
    s = Spr(18)
    s.put(cut_box(s, 0, 0, 17, 14, 2), INK)
    s.put(cut_box(s, 1, 1, 16, 13), BONE[4])
    s.put(s.rect(2, 1, 15, 1), BONE[5])
    s.put(s.rect(2, 13, 15, 13), BONE[3])
    art(["KXYYYK", "KXYYK.", "KXYK..", ".KK..."], x=6, y=14, base=s)
    s.put(s.px((7, 13), (8, 13), (9, 13), (10, 13)), BONE[4])
    return art(PICTURE[name], x=3, y=2, base=s)


FILES = {
    "ui/hud_icons.png": lambda: strip([art(HUD[k]) for k in HUD_ICONS]),
    "ui/emotes.png": lambda: strip([emote(k) for k in EMOTE_ART]),
}
