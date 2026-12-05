#!/usr/bin/env python3
"""Writes THIRD-PARTY-NOTICES.txt: the copyright notices and license texts of everything OneCoat
is made from that is not its own (GPL-3.0-or-later). Run from onecoat-viewer/ after changing
dependencies:  python3 tools/third_party_notices.py

Covers: the xnotes app (code ported from it), the icon outlines (Lucide, Feather), the fonts egui
puts in the binary, the phone's fonts shipped in fonts/, and every Rust crate linked into a Linux build, each with the license files
it ships (texts that are the same word for word are printed once, with every crate using them).
"""
import json
import os
import re
import subprocess

TARGET = "x86_64-unknown-linux-gnu"
OUT = "THIRD-PARTY-NOTICES.txt"
RULE = "=" * 78

LUCIDE = """ISC License

Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT).
All other copyright (c) for Lucide are held by Lucide Contributors 2022.

Permission to use, copy, modify, and/or distribute this software for any purpose with or without
fee is hereby granted, provided that the above copyright notice and this permission notice appear
in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS
SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE
AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT,
NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE
OF THIS SOFTWARE.
"""

FEATHER = """The MIT License (MIT)

Copyright (c) 2013-2023 Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
"""

LICENSE_FILE = re.compile(r"^(LICEN[SC]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE|AUTHORS)", re.I)


def section(title, body):
    return f"{RULE}\n{title}\n{RULE}\n\n{body.strip()}\n\n"


meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET]))
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
seen, stack = set(), [meta["resolve"]["root"]]
while stack:  # what is linked: normal and build dependencies, not dev ones
    i = stack.pop()
    if i not in seen:
        seen.add(i)
        stack += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] in (None, "build") for k in d["dep_kinds"])]
crates = sorted((p for p in meta["packages"] if p["id"] in seen and p["name"] != "onecoat-viewer"), key=lambda p: (p["name"], p["version"]))

out = [
    "OneCoat is free software under the GNU General Public License, version 3 or later (LICENSE).\n"
    "It contains, or is built from, the works below, which keep their own licenses. All of them\n"
    "allow being combined into a GPL-3.0 program; their notices must stay with it.\n\n",
    section(
        "xnotes-android (https://github.com/shardulvs/xnotes-android) — MIT",
        "OneCoat reads and writes the xnotes app's files, and much of its code is ported from the\n"
        "app's Kotlin: the flow text (FlowXml, TextFlow, FlowTable), page templates (Template*), page\n"
        "style and margins, PDF import and page room, stroke shaping, the stroke eraser's rule and the\n"
        "toolbar icons (XnotesIcons). The sample notes come from the same repository.\n\n"
        + open("../LICENSE").read(),
    ),
    section("Lucide icons (https://lucide.dev) — ISC; outlines used by the toolbar icons", LUCIDE),
    section("Feather icons (https://feathericons.com) — MIT; Lucide's origin", FEATHER),
]

fonts = next(os.path.dirname(p["manifest_path"]) for p in crates if p["name"] == "epaint_default_fonts") + "/fonts"
font_body = ""
for name, about in [("UFL.txt", "Ubuntu-Light.ttf — Ubuntu Font Licence 1.0"), ("OFL.txt", "NotoEmoji-Regular.ttf — SIL Open Font License 1.1"),
                    ("Hack-Regular.txt", "Hack-Regular.ttf — MIT and public domain (DejaVu)"),
                    ("emoji-icon-font-mit-license.txt", "emoji-icon-font.ttf — MIT"), ("egui-icons.txt", "egui-icons.ttf")]:
    font_body += f"--- {about} ---\n\n{open(os.path.join(fonts, name), errors='replace').read().strip()}\n\n"
out.append(section("Fonts built into the program (egui's epaint_default_fonts)", font_body))

# The phone's fonts, shipped as files in fonts/ (one folder per family, each with its licence).
shipped = "fonts"
families = sorted(d for d in os.listdir(shipped) if os.path.isdir(os.path.join(shipped, d)))
shipped_body = (
    "The phone's font families, unmodified copies of the xnotes app's assets/fonts, shipped as\n"
    "files beside the program for the flow text. Each folder keeps its licence as LICENSE.txt;\n"
    "here they are in full.\n"
)
for d in families:
    t = open(os.path.join(shipped, d, "LICENSE.txt"), errors="replace").read().strip()
    shipped_body += f"\n--- fonts/{d}/ ---\n\n{t}\n"
out.append(section(f"Fonts shipped beside the program (fonts/, {len(families)} families)", shipped_body))

listing = "".join(f"{p['name']} {p['version']}  —  {p['license'] or 'see its license file'}  {p.get('repository') or ''}\n" for p in crates)
out.append(section(f"Rust crates linked into OneCoat ({len(crates)}, Linux build)", listing))

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""

BSD3 = """Redistribution and use in source and binary forms, with or without modification, are permitted
provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions
   and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of
   conditions and the following disclaimer in the documentation and/or other materials provided
   with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to
   endorse or promote products derived from this software without specific prior written
   permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT
OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""

# The full Apache-2.0 text, as some crate ships it.
APACHE = None
for p in crates:
    d = os.path.dirname(p["manifest_path"])
    for f in ("LICENSE-APACHE", "LICENSE-APACHE2", "LICENSE-APACHE-2.0"):
        if APACHE is None and os.path.isfile(os.path.join(d, f)):
            APACHE = open(os.path.join(d, f), errors="replace").read().strip()


def standard(p):
    """For a crate that ships no license file: its authors and the standard text of each license
    it names."""
    lic = p["license"] or ""
    if p["name"] == "epaint_default_fonts":
        return f"License: {lic}. Its fonts and their licenses are listed above, under \"Fonts\"."
    who = ", ".join(a.split(" <")[0] for a in p.get("authors") or []) or f"the {p['name']} authors"
    body = f"License: {lic}. The crate ships no license file; the standard texts follow.\n\n"
    if "MIT" in lic:
        body += f"MIT License\n\nCopyright (c) {who}\n\n{MIT}\n\n"
    if "BSD-3-Clause" in lic:
        body += f"BSD 3-Clause License\n\nCopyright (c) {who}\n\n{BSD3}\n\n"
    if "Apache-2.0" in lic:
        body += f"Apache License 2.0 (copyright {who})\n\n{APACHE}\n\n"
    return body


texts = {}  # text -> crates shipping it
for p in crates:
    d = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(d) if LICENSE_FILE.match(f) and os.path.isfile(os.path.join(d, f)))
    if not files:
        texts.setdefault(standard(p), []).append(f"{p['name']} {p['version']}")
    for f in files:
        t = open(os.path.join(d, f), errors="replace").read().strip()
        texts.setdefault(t, []).append(f"{p['name']} {p['version']} ({f})")
for t, who in texts.items():
    out.append(section("Used by: " + ", ".join(who), t))

with open(OUT, "w") as f:
    f.write("".join(out))
print(f"{OUT}: {len(crates)} crates, {len(texts)} distinct license texts, {os.path.getsize(OUT) // 1024} KiB")
