"""Things that hang over somebody's head: skill badges on nameplates (10x10, order: cos_catalog.BADGES) and
the quest marks (12x12, one row per kind, four frames). Letters: ui_small.KEY."""
from __future__ import annotations

import artkit as kit
from cos_catalog import BADGES
from npc_art import MARKS
from redraw.ui_small import art, strip

BADGE = {
    "lantern": [
        "...KKKK...",
        "...KddK...",
        "..KKKKKK..",
        ".KddddccK.",
        ".KKKKKKKK.",
        ".KjlmmljK.",
        ".KjlmmljK.",
        ".KijlljiK.",
        ".KddddccK.",
        ".KKKKKKKK."],
    "blade": [
        "KKK....KKK",
        "K65K..K54K",
        "KK65KK54KK",
        ".KK6554KK.",
        "..KK65KK..",
        "..K5465K..",
        "KKK4KK5KKK",
        "KeeK..KeeK",
        "K8eK..Ke8K",
        "KKKK..KKKK"],
    "hammer": [
        "..KKKKKKK.",
        ".K666555KK",
        ".K655544K.",
        ".K554443K.",
        ".KKK87KKK.",
        "...K87K...",
        "...K87K...",
        "...K87K...",
        "...KddK...",
        "...KKKK..."],
    "staff": [
        "..KKKKKK..",
        ".KdKKKKdK.",
        ".KKFEEDKK.",
        ".KKEEDDKK.",
        ".KdKDCKdK.",
        "..KdddcK..",
        "...K87K...",
        "...K87K...",
        "...K87K...",
        "...KKKK..."],
    "boot": [
        "..KKKKK...",
        "KKKrrqK...",
        "KYYKrqK...",
        "KKYYKqK...",
        "KYYXKqK...",
        ".KKKrqKKK.",
        "..KrrqqqKK",
        "..KrrqqqpK",
        "..KeeddddK",
        "..KKKKKKKK"],
    "shield": [
        "KKKKKKKKKK",
        "KLLLLJJJIK",
        "K99888877K",
        "K998KK877K",
        "K98KfeK77K",
        "K98KedK77K",
        ".K98KK77K.",
        "..K8877K..",
        "...K77K...",
        "....KK...."],
    "heart": [
        "..........",
        ".KKK..KKK.",
        "KrrqKKqqqK",
        "KrsqqqqqpK",
        "KrqqqqqqpK",
        "KqqqqqqppK",
        ".KqqqqppK.",
        "..KqqppK..",
        "...KppK...",
        "....KK...."],
    "anvil": [
        "..........",
        "KKKKKKKKKK",
        "K66665555K",
        "KK5555444K",
        ".KKK444KK.",
        "...K43K...",
        "..KK43KK..",
        ".K554443K.",
        ".K443333K.",
        ".KKKKKKKK."],
    "key": [
        "..KKKKKK..",
        ".KfeeeedK.",
        ".KeKKKKdK.",
        ".KeeeeddK.",
        "..KKedKK..",
        "...KedKKK.",
        "...KeeddK.",
        "...KedKKK.",
        "...KddddK.",
        "...KKKKKK."],
    "coin": [
        "...KKKK...",
        ".KKfeeeKK.",
        ".KfeeeedK.",
        "KfeKKKeddK",
        "KeeKeeeddK",
        "KeeKeeedcK",
        "KeeKKKddcK",
        ".KeddddcK.",
        ".KKdccbKK.",
        "...KKKK..."],
    "compass": [
        "...KKKK...",
        ".KKYYYYKK.",
        ".KYYYYqqK.",
        "KYYYYqqqYK",
        "KYYYKKqYYK",
        "KYYPKKYYYK",
        "KYPPPYYYXK",
        ".KPPYYYXK.",
        ".KKXXXXKK.",
        "...KKKK..."],
    "star": [
        "....KK....",
        "...KffK...",
        "KKKKfeKKKK",
        "KfffeeeedK",
        "KKfeeeedKK",
        ".KKeeedKK.",
        ".KeeeeddK.",
        ".KedKKdcK.",
        ".KKK..KKK.",
        ".........."],
    "crown": [
        "..........",
        "KK..KK..KK",
        "KfKKffKKeK",
        "KfeKeeKedK",
        "KeeeeeeedK",
        "KeqqeeqqdK",
        "KeqpeeqpdK",
        "KdddddddcK",
        "KKKKKKKKKK",
        ".........."],
    "beacon": [
        "...KKKK...",
        "KKKKppKKKK",
        "KLJKMMKJLK",
        "KLJKMMKJLK",
        "KKKKKKKKKK",
        "..KYYXK...",
        "..KppoK...",
        "..KYYXK...",
        ".KYYYXXK..",
        ".KKKKKKK.."],
    "flame": [
        "....KK....",
        "...KjK....",
        "..KjjK....",
        "..KjjjKKK.",
        ".KjjjjKjK.",
        "KiijlljjjK",
        "KiijlmljiK",
        "KhijmmliK.",
        ".KhilliK..",
        "..KKKKK..."],
    "moth": [
        "..K....K..",
        "KKKK..KKKK",
        "KYYYKKYYYK",
        "KXqYddYqXK",
        "KXXXddXXXK",
        ".KXXddXXK.",
        ".KWXddXWK.",
        "KWWWdcWWWK",
        "KKKKccKKKK",
        "...KKKK..."],
    "camera": [
        "..KKKK....",
        "KKK55KKKKK",
        "K55444KeeK",
        "K44KKKKKKK",
        "K4KFEEDK3K",
        "K4KEEDDK3K",
        "K4KEDDCK3K",
        "K33KKKK32K",
        "KKKKKKKKKK",
        ".........."],
    "leaf": [
        "....KKKKKK",
        "..KKLLLMKK",
        ".KLLLLLMLK",
        ".KLLLLMLJK",
        "KLLLLMLJJK",
        "KLLLMLJJK.",
        "KLLMJJJKK.",
        "KKMJJJKK..",
        "KMKKKKK...",
        "KKK......."],
    "gale": [                               # a plume with ragged barbs
        "..KKKK....",
        ".KSSSSKK..",
        ".KSSZSSRK.",
        "KSSSZSRRK.",
        "KKSSZRRKK.",
        "KSSSZRRRK.",
        "KKSSZRRKK.",
        ".KKSZRKK..",
        "..KKZKK...",
        "...KKK...."],
    "fathom": [                             # a line and its lead
        "...KKKK...",
        "...KYXK...",
        "...KYXK...",
        "..KKYXKK..",
        ".KfeeeddK.",
        ".KKKKKKKK.",
        "..K6654K..",
        "..KK54KK..",
        "...K54K...",
        "....KK...."],
    "seal": [                               # wax with a lantern-teal eye, two ribbon ends
        "..KKKKKK..",
        ".KfeeeedK.",
        "KfeKDDKddK",
        "KeKFEDCKdK",
        "KeKEDDCKdK",
        "KeeKDCKdcK",
        ".KddddccK.",
        "KqqKKKKqpK",
        "KqKK..KKpK",
        "KKK....KKK"],
}

AVAILABLE = [
    "...KKKKKK...",
    "...KffeeK...",
    "...KffeeK...",
    "...KfeeeK...",
    "...KfeedK...",
    "...KKedKK...",
    "....KedK....",
    "....KKKK....",
    "....KfeK....",
    "....KedK....",
    "....KKKK...."]
TURN_IN = [                                 # the question is answered: inked on a brass seal
    "...KKKKKK...",
    ".KKffffeeKK.",
    ".KfeKKKKedK.",
    "KffKKeeKKedK",
    "KfeeeeKKeedK",
    "KfeeeKKeeddK",
    "KeeeeeeeeddK",
    "KeeeeKKeeddK",
    ".KeeeKKeddK.",
    ".KKddddccKK.",
    "...KKKKKK..."]
GLASS = [                                   # hourglass; the sand is added per frame
    ".KKKKKKKKKK.",
    ".K55544433K.",
    ".KKYKKKKYKK.",
    "..KYKKKKYK..",
    "..KKYKKYKK..",
    "...KKYYKK...",
    "..KKYKKYKK..",
    "..KYKKKKYK..",
    ".KKYKKKKYKK.",
    ".K55544433K.",
    ".KKKKKKKKKK."]
SAND = (
    ((4, 2), (5, 2), (6, 2), (7, 2), (4, 3), (5, 3), (6, 3), (7, 3), (5, 4), (6, 4)),
    ((4, 3), (5, 3), (6, 3), (7, 3), (5, 4), (6, 4), (5, 6), (6, 6), (5, 8), (6, 8)),
    ((5, 4), (6, 4), (5, 6), (6, 6), (5, 7), (6, 7), (4, 8), (5, 8), (6, 8), (7, 8)),
    ((5, 6), (6, 6), (4, 7), (5, 7), (6, 7), (7, 7), (4, 8), (5, 8), (6, 8), (7, 8)))
SPEECH = [
    ".KKKKKKKKKK.",
    "KZZZZZZZZZZK",
    "KYYYYYYYYYYK",
    "KYYYYYYYYYYK",
    "KYYYYYYYYYYK",
    "KYYYYYYYYYYK",
    "KXXXYYXXXXXK",
    ".KKKYYKKKKK.",
    "...KYK......",
    "...KK......."]


def mark(kind, f):
    dy = (1, 1, 0, 0)[f]
    if kind == "available":
        return art(AVAILABLE, 12, 12, 0, dy)
    if kind == "turn_in":
        return art(TURN_IN, 12, 12, 0, dy)
    if kind == "pending":
        s = art(GLASS, 12, 12, 0, 1)
        s.put(s.px(*[(x, y + 1) for x, y in SAND[f]]), kit.EMBER[4])
        return s
    s = art(SPEECH, 12, 12, 0, 1)
    for k in range(3):                      # the dots appear one by one, then the last one hops
        if k <= f:
            s.put(s.rect(2 + 3 * k, 4, 3 + 3 * k, 5), kit.INK)
    return s


FILES = {
    "ui/cosmetics/badges.png": lambda: strip([art(BADGE[b]) for b in BADGES]),
    "npcs/marks.png": lambda: kit.pack([[mark(k, f) for f in range(4)] for k in MARKS], (12, 12), 4),
}
