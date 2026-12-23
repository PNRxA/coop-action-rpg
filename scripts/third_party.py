#!/usr/bin/env python3
"""THIRD_PARTY.txt: the licence texts of everything of others that a package contains.

  scripts/third_party.py server linux-x86_64 OUT              for the server's package
  scripts/third_party.py game linux-x86_64 OUT --godot GODOT  for the game's (GODOT also exports it)
  scripts/third_party.py check                                both, every platform; writes nothing

The crates come from `cargo metadata`, their texts from the crates' own files, Rust's from the
toolchain, Godot's from the Godot program: no service is asked, and nothing is kept by hand but
scripts/licences. It fails if a crate has a licence we did not allow, or no text of it.

Tests: python3 scripts/test_third_party.py
"""
import argparse
import html.parser
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXTS = ROOT / "scripts/licences"
CRATE = {"game": "coop-client", "server": "coop-server"}
TARGETS = {
    "linux-x86_64": ["x86_64-unknown-linux-gnu"],
    "windows-x86_64": ["x86_64-pc-windows-msvc"],
    "macos-universal": ["aarch64-apple-darwin", "x86_64-apple-darwin"],
}
# Allowed licences, and words that only their full text has. All let us ship the game as we like
# if the text comes along; MPL-2.0 also wants it said where the source is (see HEAD), and changes
# to such a crate published. Before adding one, read what it asks for.
ALLOWED = {
    "0BSD": ["permission to use, copy, modify, and/or distribute this software"],
    "Apache-2.0": ["apache license version 2.0, january 2004", "grant of patent license"],
    "Apache-2.0 WITH LLVM-exception": ["grant of patent license", "llvm exceptions"],
    "BSD-2-Clause": ["redistributions in binary form must reproduce"],
    "BSD-3-Clause": ["redistributions in binary form must reproduce", "endorse or promote"],
    "BSL-1.0": ["boost software license - version 1.0"],
    "CC0-1.0": ["cc0 1.0 universal"],
    "CDLA-Permissive-2.0": ["community data license agreement - permissive - version 2.0"],
    "ISC": ["permission to use, copy, modify, and", "distribute this software for any purpose",
            "the above copyright notice"],
    "MIT": ["permission is hereby granted, free of charge", "the above copyright notice"],
    "MIT-0": ["permission is hereby granted, free of charge"],
    "MPL-2.0": ["mozilla public license version 2.0", "distribution of executable form"],
    "Unicode-3.0": ["unicode license v3"],
    "Unlicense": ["this is free and unencumbered software"],
    "Zlib": ["altered source versions must be plainly marked"],
}
# Crates published without their licence file. These two licences have one text for everybody, so
# the standard one does; others name their authors, so the file is from the crate's repository.
STANDARD = ("Apache-2.0", "MPL-2.0")
FROM_REPOSITORY = {
    "https://github.com/MOZGIII/rustls-cert-utils": "rustls-cert-utils.txt",
    "https://github.com/madsmtm/objc2": "objc2.txt",
}
LICENCE_FILE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)([-_.].*)?", re.I)
NOT_TEXT = {".rs", ".py", ".html", ".toml", ".json", ".sh"}

HEAD = """\
THIRD-PARTY SOFTWARE in this package, with the licences it is under.

The Rust crates below are used as published, unchanged. The address after each is where its
source code can be had; for those under the Mozilla Public License 2.0 this is the notice that
licence asks for.
"""
GODOT_SCRIPT = """\
extends SceneTree
func _init():
	var f := FileAccess.open(OS.get_cmdline_user_args()[0], FileAccess.WRITE)
	f.store_string(JSON.stringify({"version": Engine.get_version_info().string,
		"text": Engine.get_license_text(), "parts": Engine.get_copyright_info(),
		"licences": Engine.get_license_info()}))
	f.close()
	quit()
"""


class Wrong(Exception):
    pass


def met(expression, has):
    """Whether an SPDX expression can be met with the licences `has(name)` says yes to."""
    words = re.findall(r"[()]|[^\s()/]+|/", expression or "")
    at = 0

    def look():
        return words[at] if at < len(words) else ""

    def take():
        nonlocal at
        at += 1
        return words[at - 1] if at <= len(words) else ""

    def one():
        if look() == "(":
            take()
            yes = either()
            if take() != ")":
                raise Wrong(f"can't read the licence '{expression}'")
            return yes
        name = take()
        if not re.match(r"[A-Za-z0-9]", name) or name in ("OR", "AND", "WITH"):
            raise Wrong(f"can't read the licence '{expression}'")
        if look() == "WITH":
            take()
            name += f" WITH {take()}"
        return has(name)

    def both():
        yes = one()
        while look() == "AND":
            take()
            yes = one() and yes
        return yes

    def either():
        yes = both()
        while look() in ("OR", "/"):  # "MIT/Apache-2.0" is the old way to write it
            take()
            yes = both() or yes
        return yes

    yes = either()
    if at != len(words):
        raise Wrong(f"can't read the licence '{expression}'")
    return yes


def plain(text):
    """Without line breaks, comment signs and case."""
    return re.sub(r"(\s|\*|#|//)+", " ", text).lower()


def is_text_of(licence, text):
    return all(words in plain(text) for words in ALLOWED[licence])


def texts_of(crate):
    """The licence texts of one crate, or why it can't be shipped."""
    name, licence = f"{crate['name']} {crate['version']}", crate["license"]
    if not licence:
        raise Wrong(f"{name} doesn't say its licence")
    if not met(licence, lambda one: one in ALLOWED):
        raise Wrong(f"{name} is under '{licence}', which is not allowed (ALLOWED in "
                    "scripts/third_party.py)")
    folder = Path(crate["manifest_path"]).parent
    # Below the top too: ring keeps the licence of code it took over beside that code.
    files = {p for p in folder.rglob("*") if p.is_file() and p.suffix not in NOT_TEXT
             and (LICENCE_FILE.fullmatch(p.name) or p.parent.name.upper() == "LICENSES")}
    if crate.get("license_file"):
        files.add(folder / crate["license_file"])
    texts = [p.read_text(encoding="utf-8", errors="replace") for p in sorted(files)]

    def enough():
        return met(licence, lambda one: one in ALLOWED and any(is_text_of(one, t) for t in texts))

    if not enough() and (file := FROM_REPOSITORY.get(crate.get("repository"))):
        texts.append((TEXTS / file).read_text(encoding="utf-8"))
    for one in STANDARD:
        if not enough() and one in re.split(r"[\s()/]+", licence):
            texts.append((TEXTS / f"{one}.txt").read_text(encoding="utf-8"))
    if not enough():
        raise Wrong(f"{name} ('{licence}') has no file with that licence's text (FROM_REPOSITORY "
                    "in scripts/third_party.py)")
    return texts


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE,
                          encoding="utf-8").stdout


def shipped(metadata, root):
    """What `root` is made of but for our own crates. Build scripts and tests are not shipped;
    macros count, for the code they write is."""
    crates = {p["id"]: p for p in metadata["packages"]}
    needs = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
             for n in metadata["resolve"]["nodes"]}
    todo = [i for i, p in crates.items() if p["name"] == root and p["source"] is None]
    if not todo:
        raise Wrong(f"no crate {root}")
    seen = set(todo)
    while todo:
        new = set(needs[todo.pop()]) - seen
        seen |= new
        todo += new
    return [crates[i] for i in seen if crates[i]["source"] is not None]


def crates_of(package, platform):
    found = {}
    for target in TARGETS[platform]:
        metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                                  "--filter-platform", target))
        found |= {c["id"]: c for c in shipped(metadata, CRATE[package])}
    return sorted(found.values(), key=lambda c: (c["name"], c["version"]))


def source(crate):
    if crate["source"].startswith("registry+"):
        return f"https://crates.io/crates/{crate['name']}/{crate['version']}"
    return crate["source"].removeprefix("git+")


def title(text):
    return f"\n\n{'=' * 90}\n{text}\n{'=' * 90}\n\n"


def crates_part(crates):
    """A list of the crates, then every text once: hundreds have the same."""
    numbers, texts, lines, wrong = {}, [], [], []
    for crate in crates:
        try:
            mine = texts_of(crate)
        except Wrong as why:
            wrong.append(str(why))
            continue
        refs = []
        for text in mine:
            key = " ".join(text.split())
            if key not in numbers:
                numbers[key] = len(texts) + 1
                texts.append((text, []))
            if numbers[key] not in refs:
                refs.append(numbers[key])
                texts[numbers[key] - 1][1].append(crate["name"])
        lines.append(f"{crate['name']} {crate['version']}\n    {crate['license']}; "
                     f"text {', '.join(map(str, refs))}\n    {source(crate)}\n")
    if wrong:
        raise Wrong("\n".join(wrong))
    out = title("RUST CRATES") + "".join(lines)
    for n, (text, names) in enumerate(texts, 1):
        out += title(f"TEXT {n}: {', '.join(dict.fromkeys(names))}") + text.strip() + "\n"
    return out


class Page(html.parser.HTMLParser):
    """The words of a simple page."""
    def __init__(self):
        super().__init__()
        self.words, self.skip = [], 0

    def handle_starttag(self, tag, _):
        self.skip += tag in ("style", "head")

    def handle_endtag(self, tag):
        self.skip -= tag in ("style", "head")

    def handle_data(self, data):
        if not self.skip:
            self.words.append(data)


def rust_part():
    """The standard library is linked into everything. (The file is of the toolchain at hand,
    which is the one that builds.)"""
    file = Path(run("rustc", "--print", "sysroot").strip(),
                "share/doc/rust/COPYRIGHT-library.html")
    if not file.is_file():
        raise Wrong(f"the Rust toolchain has no {file}")
    page = Page()
    page.feed(file.read_text(encoding="utf-8"))
    text = "\n".join(line.rstrip() for line in "".join(page.words).splitlines())
    if "Apache License" not in text:
        raise Wrong(f"{file} looks different from what this script knows")
    return title("RUST STANDARD LIBRARY") + re.sub(r"\n{3,}", "\n\n", text).strip() + "\n"


def godot_part(godot):
    """Godot knows its own notices, those of its fonts too. The export templates are of the same
    version as the editor, or it would not export."""
    with tempfile.TemporaryDirectory() as tmp:
        Path(tmp, "project.godot").write_text("config_version=5\n", encoding="utf-8")
        Path(tmp, "notices.gd").write_text(GODOT_SCRIPT, encoding="utf-8")
        out = Path(tmp, "notices.json")
        home = {f"XDG_{x}_HOME": str(Path(tmp, x)) for x in ("DATA", "CONFIG", "CACHE")}
        subprocess.run([godot, "--headless", "--path", tmp, "--script", "res://notices.gd", "--",
                        str(out)], env=os.environ | home, stdout=subprocess.DEVNULL, timeout=120)
        if not out.is_file():
            raise Wrong(f"{godot} did not say its licences")
        said = json.loads(out.read_text(encoding="utf-8"))
    if len(said["parts"]) < 20 or len(said["licences"]) < 5 or not said["text"]:
        raise Wrong(f"{godot} said too little about its licences")
    text = title(f"GODOT ENGINE {said['version']} (https://godotengine.org)") + said["text"].strip()
    text += "\n\nIt contains (some of it only on other systems than yours, or in the editor):\n"
    for one in said["parts"]:
        for part in one["parts"]:
            text += f"\n{one['name']}\n    {part['license']}\n"
            text += "".join(f"    Copyright {c}\n" for c in part["copyright"])
    for name, words in said["licences"].items():
        text += title(f"GODOT ENGINE: {name}") + words.strip() + "\n"
    return text


def main():
    if sys.argv[1:] == ["check"]:
        for package in CRATE:
            for platform in TARGETS:
                crates = crates_of(package, platform)
                crates_part(crates)
                print(f"{package} {platform}: {len(crates)} crates, all with their licence")
        rust_part()
        return
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("package", choices=CRATE)
    p.add_argument("platform", choices=TARGETS)
    p.add_argument("out", type=Path)
    p.add_argument("--godot")
    a = p.parse_args()
    if (a.package == "game") != bool(a.godot):
        p.error("the game needs --godot, the server has none")
    crates = crates_of(a.package, a.platform)
    text = HEAD + (godot_part(a.godot) if a.godot else "") + crates_part(crates) + rust_part()
    a.out.parent.mkdir(parents=True, exist_ok=True)
    # Windows' older editors want its line ends.
    newline = "\r\n" if a.platform.startswith("windows") else "\n"
    # (`write_text` has no `newline` in Python 3.9, which is the one a Mac may have.)
    with open(a.out, "w", encoding="utf-8", newline=newline) as f:
        f.write(text)
    print(f"{a.out}: {len(crates)} crates, {len(text) // 1024} KB")


if __name__ == "__main__":
    try:
        main()
    except Wrong as why:
        prefix = "::error::" if os.environ.get("GITHUB_ACTIONS") else "error: "
        sys.exit("\n".join(prefix + line for line in str(why).splitlines()))
