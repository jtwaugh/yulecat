"""Write the licence notices for the code the game ships.

    python3 tools/build_notices.py

Reads the libraries that go into the web build from cargo and writes
web/licenses.txt, and copies Rust's notices for its standard library to
web/licenses-rust.html. Run it again after changing dependencies or Rust.
"""

import json
import re
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"
NOTICE = re.compile(r"(?i)^(licen[cs]e|copying|copyright|notice|unlicense)")
RULE = "=" * 78

# Notices that a library's source refers to but its package leaves out.
CHROMIUM = """Parts of AccessKit are derived from Chromium's accessibility abstraction.

Copyright 2018 The Chromium Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""


def run(*command: str) -> str:
    return subprocess.check_output(command, cwd=ROOT, text=True)


def shipped() -> list[dict]:
    """The outside packages compiled into the game, without build tools."""
    tree = run("cargo", "tree", "--locked", "-p", "yulecat", "--target", TARGET,
               "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
    wanted = {(w[0], w[1].removeprefix("v")) for w in map(str.split, tree.splitlines()) if w}
    meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                          "--filter-platform", TARGET))
    found = [p for p in meta["packages"] if p["source"] and (p["name"], p["version"]) in wanted]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def main() -> None:
    docs = Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"
    standard = {name: (docs / "licenses" / f"{name}.txt").read_text() for name in ("Apache-2.0", "MIT")}
    texts: dict[str, tuple[str, list[str]]] = {}  # spacing-blind text: (text, who)

    def add(text: str, who: str) -> None:
        text = text.strip("\n")
        texts.setdefault(" ".join(text.split()), (text, []))[1].append(who)

    listed = []
    for p in shipped():
        who = f"{p['name']} {p['version']}"
        authors = ", ".join(p["authors"]) or f"the {p['name']} authors"
        listed.append(f"{who}\n    {p['license']}; {authors}\n    {p['repository'] or ''}".rstrip())
        folder = Path(p["manifest_path"]).parent
        files = sorted(
            f for f in folder.rglob("*")
            if f.is_file() and NOTICE.match(f.name) and f.suffix != ".rs"
        )
        for f in files:
            add(f.read_text(errors="replace"), who)
        if files:
            continue
        # No licence file in the package: give the standard text it names.
        if "Apache-2.0" in p["license"]:
            add(standard["Apache-2.0"], who)
        elif p["license"] == "MIT":
            add(f"Copyright (c) {authors}\n\n{standard['MIT']}", who)
        else:
            raise SystemExit(f"{who}: no licence file, and no standard text for {p['license']}")
    if any(line.startswith("accesskit ") for line in listed):
        add(CHROMIUM, "accesskit")

    out = [
        "Third-party software in Yule Cat",
        "",
        "The game includes the libraries listed below. Their licences and notices",
        "follow the list. Where a library offers a choice of licences, the texts it",
        "ships are all given. Rust's standard library, also included, is covered in",
        "licenses-rust.html.",
        "",
        RULE,
        f"LIBRARIES ({len(listed)})",
        RULE,
        "",
        *listed,
    ]
    for text, who in texts.values():
        out += ["", RULE, "For: " + ", ".join(dict.fromkeys(who)), RULE, "", text]

    # The mark at the start tells browsers it is UTF-8, whatever the host says.
    (ROOT / "web/licenses.txt").write_text("\n".join(out) + "\n", encoding="utf-8-sig")
    shutil.copyfile(docs / "COPYRIGHT-library.html", ROOT / "web/licenses-rust.html")
    print(f"{len(listed)} libraries, {len(texts)} texts")


if __name__ == "__main__":
    main()
