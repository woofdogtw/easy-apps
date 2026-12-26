#!/usr/bin/env python3
"""Collects the licenses of what the programs are built from into licenses/licenses.json, which
the programs show in About. See licenses/README.md.

Usage, in the rust folder, after the dependencies change: python3 tools/licenses.py

It needs cargo-about 0.9 (cargo install cargo-about), which reads the license files of every crate
and takes some minutes. With `--about FILE`, what cargo-about finds is kept in FILE, and read from
there the next time.
"""

import argparse

import hashlib
import json
import re
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APPS = ["easycashaccount", "easyhealthrecord", "easyvocabook"]
TARGETS = {"linux": "x86_64-unknown-linux-gnu", "windows": "x86_64-pc-windows-msvc"}
OUTPUT = ROOT / "licenses" / "licenses.json"


def run(*args):
    return subprocess.run(args, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout


def lock_fingerprint():
    """What the programs check to tell that this file is out of date: the crates from outside."""
    with open(ROOT / "Cargo.lock", "rb") as file:
        lock = tomllib.load(file)
    lines = sorted(f"{p['name']} {p['version']}" for p in lock["package"] if "source" in p)
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()


# cargo-about also finds licenses in the comments at the top of source files, which it gives whole.
SOURCE_FILE = {
    ".rs", ".c", ".h", ".cc", ".cpp", ".hpp", ".inc", ".s", ".asm", ".pl", ".py", ".js", ".mk",
}
# The marks of comments around the lines of a source file, such as "/*", " * " or "// ".
COMMENT_START = re.compile(r"^\s*(/\*+!?|\*+(?!/)|//+[!/]?|#+|;+)\s?")
COMMENT_END = re.compile(r"\s*\*+/\s*$")


def uncomment(text):
    """The comments at the top of a source file, without their marks: cargo-about gives the whole
    file."""
    lines, in_block = [], False
    for line in text.splitlines():
        bare = line.strip()
        if in_block:
            in_block = "*/" not in bare
        elif bare.startswith("/*"):
            in_block = "*/" not in bare[2:]
        elif bare and not re.match(r"//|#(\s|#|$)|;", bare):
            # The code after the comments.
            break
        # Twice, for comments in comments like " * // ".
        line = COMMENT_START.sub("", COMMENT_START.sub("", line))
        lines.append(COMMENT_END.sub("", line))
    return "\n".join(lines)


# A line that starts like this keeps its own line: an item of a list, or another copyright.
OWN_LINE = re.compile(
    r"[-*\u2022]\s|\(?([0-9]{1,2}|[a-zA-Z]|[ivxIVX]{1,4})[.)]\s|Copyright\s|\([cC]\)|\u00a9"
)


def tidy(text):
    """The lines of a paragraph are joined, because the program wraps them to its own width, and
    the spaces around them do not count: then the same text is the same text."""
    joined = []
    for line in text.strip().splitlines():
        line = line.strip()
        if not line:
            if joined and joined[-1]:
                joined.append("")
        elif joined and joined[-1] and not OWN_LINE.match(line):
            joined[-1] += " " + line
        else:
            joined.append(line)
    return "\n".join(joined).strip()


def used_crates(metadata, app):
    """The crates that go into `app`: those it needs to run, not to build or test."""
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    names = {p["id"]: (p["name"], p["version"]) for p in metadata["packages"]}
    root = next(p["id"] for p in metadata["packages"] if p["name"] == app and not p["source"])
    seen, todo = set(), [root]
    while todo:
        id = todo.pop()
        if id in seen:
            continue
        seen.add(id)
        for dep in nodes[id]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    return {names[id] for id in seen}


def read_about(cache):
    if cache is not None and cache.exists():
        return json.loads(cache.read_text())
    found = run(
        "cargo", "about", "generate", "--workspace", "--locked", "--fail",
        "-c", "licenses/about.toml", "--format", "json",
    )
    if cache is not None:
        cache.write_text(found)
    return json.loads(found)


def choose(found):
    """The texts to show of one license of a crate. Its license files are enough, without the
    comments on top of its Rust files, which repeat them; other source files, such as C ones that
    come with a crate, can have other authors."""
    from_files = [f for f in found if f["file"]]
    if not from_files:
        return found
    return from_files + [f for f in found if not f["file"] and not f["path"].endswith(".rs")]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--about", type=Path, help="keeps what cargo-about finds in this file")
    about = read_about(parser.parse_args().about)
    texts, text_index = [], {}

    def add_text(text):
        text = tidy(text)
        if text not in text_index:
            text_index[text] = len(texts)
            texts.append(text)
        return text_index[text]

    crates = {}
    for entry in about["crates"]:
        package = entry["package"]
        crates[(package["name"], package["version"])] = {
            "name": package["name"],
            "version": package["version"],
            "url": package.get("repository") or package.get("homepage") or "",
            "licenses": [],
            "in": [],
        }
    # By crate and license, what cargo-about has found.
    found = {}
    for license in about["licenses"]:
        path = license.get("source_path") or ""
        # Without a path, cargo-about has written the usual text of the license itself.
        is_file = Path(path).suffix.lower() not in SOURCE_FILE and Path(path).name != "Makefile"
        text = license["text"] if is_file else uncomment(license["text"])
        if not text.strip():
            continue
        for user in license["used_by"]:
            package = user["crate"]
            key = (package["name"], package["version"], license["name"])
            found.setdefault(key, []).append({"text": text, "file": is_file, "path": path})
    for (name, version, license), texts_found in found.items():
        licenses = crates[(name, version)]["licenses"]
        for chosen in choose(texts_found):
            item = {"name": license, "text": add_text(chosen["text"])}
            if item not in licenses:
                licenses.append(item)

    # The icons that gpui-kit-assets bundles come with their own license, and so does FreeType,
    # which freetype-sys builds into the program when the system has no new enough one.
    assets = None
    freetype = None
    for os, target in TARGETS.items():
        metadata = json.loads(
            run("cargo", "metadata", "--format-version", "1", "--locked",
                "--filter-platform", target)
        )
        for app in APPS:
            used = used_crates(metadata, app)
            for key in sorted(used):
                crate = crates.get(key)
                if crate is None:
                    # Our own crates.
                    continue
                crate["in"].append(f"{app}/{os}")
                if key[0] == "gpui-kit-assets":
                    path = next(
                        p["manifest_path"] for p in metadata["packages"]
                        if (p["name"], p["version"]) == key
                    )
                    assets = (Path(path).parent, crate["in"])
                if key[0] == "freetype-sys":
                    path = next(
                        p["manifest_path"] for p in metadata["packages"]
                        if (p["name"], p["version"]) == key
                    )
                    freetype = (Path(path).parent, crate)
    if assets is not None:
        folder, used_in = assets
        version = json.loads((folder / "lucide.json").read_text())["version"]
        text = add_text((folder / "LICENSE-LUCIDE").read_text())
        crates[("Lucide", version)] = {
            "name": "Lucide",
            "version": version,
            "url": "https://lucide.dev",
            "licenses": [{"name": "ISC License (Lucide), MIT License (Feather)", "text": text}],
            "in": used_in,
        }

    if freetype is not None:
        folder, crate = freetype
        text = add_text((folder / "freetype2" / "docs" / "FTL.TXT").read_text(errors="replace"))
        crate["licenses"].append({"name": "FreeType License", "text": text})

    missing = [c["name"] for c in crates.values() if not c["licenses"] and c["in"]]
    if missing:
        raise SystemExit(f"No license found for {', '.join(missing)}")
    listed = sorted(
        (c for c in crates.values() if c["in"]), key=lambda c: (c["name"].lower(), c["version"])
    )
    # Only the texts that are still used, in the order of the list.
    order = {}
    for crate in listed:
        for license in crate["licenses"]:
            license["text"] = order.setdefault(license["text"], len(order))
    used_texts = [None] * len(order)
    for old, new in order.items():
        used_texts[new] = texts[old]
    data = {
        "lock": lock_fingerprint(),
        "crates": listed,
        "texts": used_texts,
    }
    with open(OUTPUT, "w", encoding="utf-8") as file:
        json.dump(data, file, ensure_ascii=False, indent=1)
        file.write("\n")
    print(f"{len(listed)} crates, {len(used_texts)} texts: {OUTPUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
