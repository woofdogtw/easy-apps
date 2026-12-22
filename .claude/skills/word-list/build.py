#!/usr/bin/env python3
"""Checks a file of words and writes it as a vocabulary book. See SKILL.md for the format.

build.py WORDS.jsonl                                     only checks
build.py WORDS.jsonl BOOK.db --language ja --descript …  also writes a new book

The table layout and the conjugation rules are read from the program, so there is only one copy.
"""

import argparse
import datetime
import json
import re
import sqlite3
import sys
import time
from pathlib import Path

RUST = Path(__file__).resolve().parents[3] / "rust/apps/easyvocabook"
FORMS = {
    ("en", "verb"): ["past_tense", "past_participle", "gerund"],
    ("en", "noun"): ["plural"],
    ("en", "adjective"): ["comparative", "superlative"],
    ("ja", "verb"): ["masu_form", "te_form", "nai_form"],
    ("ja", "i-adj"): ["te_form", "negative", "past"],
    ("ja", "na-adj"): ["te_form", "negative"],
}
CLASSES = {
    "en": "noun verb adjective adverb pronoun preposition conjunction interjection other",
    "ja": "noun verb i-adj na-adj adverb particle aux-verb conjunction other",
    "other": "noun verb adjective adverb other",
}
KEYS = {"word", "reading", "class", "meanings", "note", "transitivity", "group", "pair", "forms"}
KEYS |= {"sentences", "tags", "lines"}
KANA = re.compile(r"[\u3041-\u309f\u30a1-\u30ff]+")
KANJI = re.compile(r"[\u3400-\u9fff\u3005]")

errors, warnings = [], []


def rules(kind):
    text = (RUST / "data/ja-conjugation.txt").read_text(encoding="utf-8")
    fields = [line.split() for line in text.splitlines()]
    return [f[1:] for f in fields if f and f[0] == kind]


def matches(word, patterns):
    pairs = [p.split(":", 1) for p in patterns]
    return any(word == t if how == "is" else word.endswith(t) for how, t in pairs)


def conjugate(text, word, kind, group):
    """The forms in the order of FORMS, `None` where there is no rule. As in conjugate.rs."""
    if kind == "na-adj":
        return [text + end for end in rules("na-adj")[0]]
    if kind == "i-adj":
        for old, new, *words in rules("good"):
            if text.endswith(old) and matches(word, words):
                text = text[: -len(old)] + new
                break
        group = "i-adj"
    for last, *ends in rules(group):
        if not text.endswith(last):
            continue
        stem = text[: -len(last)]
        if group == "ichidan" and "\u3041" <= stem[-1:] <= "\u3096":
            if stem[-1] not in rules("ichidan-before")[0][0]:
                return None
        forms = [stem + end for end in ends]
        if group == "godan":
            for kind, start in (("except", stem), ("whole", "")):
                for label, end, *words in rules(kind):
                    if matches(word, words):
                        forms[FORMS["ja", "verb"].index(label)] = start + end
        if group == "irregular" and any(
            word.endswith(end) and len(word) == len(end) + 1 and KANJI.match(word)
            for (end,) in rules("unsure")
        ):
            forms[2] = None
        return forms
    return None


def fill_forms(entry, where):
    """Adds the regular Japanese forms, and compares those that are given."""
    word, reading, kind = entry["word"], entry["reading"], entry["class"]
    labels = FORMS.get(("ja", kind))
    if not labels:
        return
    values = conjugate(word, word, kind, entry["group"])
    readings = conjugate(reading, word, kind, entry["group"]) if reading else [""] * 3
    if not values or not readings:
        return errors.append(f"{where}: does not fit the group {entry['group'] or kind}")
    for label, value, sound in zip(labels, values, readings):
        given = entry["forms"].get(label)
        if given and value and given != [value, sound]:
            warnings.append(f"{where}: {label} is {given}, the rule gives {[value, sound]}")
        elif not given and value:
            entry["forms"][label] = [value, sound]
        elif not given:
            warnings.append(f"{where}: no rule for {label}, please add it")


def check(entry, language, where):
    unknown = entry.keys() - KEYS
    if unknown:
        errors.append(f"{where}: unknown fields {sorted(unknown)}")
    if not entry["word"] or not entry["meanings"]:
        errors.append(f"{where}: the word and a meaning are required")
    if entry["class"] not in CLASSES[language].split():
        errors.append(f"{where}: unknown class {entry['class']!r}")
    texts = [entry["word"], entry["reading"], *entry["pair"]]
    if language == "ja" and any(re.search(r"[\s()\[\]{}（）［］〔〕、,/~〜～…・]", t) for t in texts):
        errors.append(f"{where}: brackets, spaces, ～ or several spellings in one field")
    for meaning in entry["meanings"]:
        if re.search(r"[、,，;；]", re.sub(r"[(（].*?[)）]", "", meaning)):
            warnings.append(f"{where}: several meanings in one: {meaning}")
    if language != "ja":
        return
    for word, reading in [(entry["word"], entry["reading"]), (entry["pair"] + ["", ""])[:2]]:
        if KANJI.search(word) and not reading:
            errors.append(f"{where}: {word} needs a reading")
        if reading and not KANA.fullmatch(reading):
            errors.append(f"{where}: the reading {reading} is not all kana")
        if word and word == reading:
            errors.append(f"{where}: {word} is kana, so leave its reading empty")
    is_verb = entry["class"] == "verb"
    if is_verb and entry["group"] not in ("godan", "ichidan", "irregular"):
        errors.append(f"{where}: unknown verb group {entry['group']!r}")
    elif is_verb and not entry["transitivity"] and re.search(r".[をがに].", entry["word"]):
        pass  # A set phrase; the program does not ask for its type then.
    elif is_verb and entry["transitivity"] not in ("intransitive", "transitive", "ambitransitive"):
        errors.append(f"{where}: unknown transitivity {entry['transitivity']!r}")
    elif not is_verb and (entry["group"] or entry["transitivity"] or entry["pair"]):
        errors.append(f"{where}: only verbs have a group, a transitivity and a pair")
    elif entry["pair"] and entry["transitivity"] == "ambitransitive":
        warnings.append(f"{where}: works both ways, so why is there a pair?")


def read(path, language):
    """All words, with repeated ones merged into the first."""
    words, places, sources, source = {}, {}, [], {}
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            entry = json.loads(line)
        except ValueError as error:
            sys.exit(f"line {number}: {error}")
        if "file" in entry:
            source = {"tags": [], "skip": {}, "seen": set(), **entry}
            source["seen"] |= {int(n) for n in source["skip"]}
            sources.append(source)
            continue
        for key in ("word", "reading", "class", "note", "transitivity", "group"):
            entry[key] = entry.get(key, "").strip()
        for key in ("meanings", "sentences", "pair", "lines"):
            entry.setdefault(key, [])
        forms = entry.get("forms", {})
        entry["forms"] = {k: v if isinstance(v, list) else [v, ""] for k, v in forms.items()}
        entry["tags"] = [*source.get("tags", []), *entry.get("tags", [])]
        source.get("seen", set()).update(entry["lines"])
        where = f"line {number} {entry['word']}"
        check(entry, language, where)
        if language == "ja" and not errors:
            fill_forms(entry, where)
        key = (entry["word"].lower(), entry["reading"], entry["class"])
        first = words.setdefault(key, entry)
        places.setdefault(key, where)
        if first is not entry:
            print(f"merged: {where} into {places[key]}")
            for name in ("meanings", "tags", "sentences"):
                first[name] += [v for v in entry[name] if v not in first[name]]
            notes = [n for n in (first["note"], entry["note"]) if n]
            first["note"] = "；".join(dict.fromkeys(notes))
            first["pair"] = first["pair"] or entry["pair"]
    for source in sources:
        text = Path(source["file"]).expanduser().read_text(encoding="utf-8-sig")
        for number, line in enumerate(text.splitlines(), 1):
            if re.search(r"\w", line) and number not in source["seen"]:
                errors.append(f"{source['file']}:{number} has not been used: {line.strip()}")
    return list(words.values())


def check_together(words):
    """What only shows when all words are known."""
    verbs = {}
    for w in words:
        if w["class"] == "verb":
            verbs.setdefault((w["word"], w["reading"]), w)
    opposite = {"transitive": "intransitive", "intransitive": "transitive"}
    for verb in verbs.values():
        other = verbs.get(tuple((verb["pair"] + ["", ""])[:2]))
        if not other:
            continue
        if other["pair"][:1] != [verb["word"]]:
            warnings.append(f"{verb['word']} has the pair {other['word']}, but not the reverse")
        if other["transitivity"] != opposite.get(verb["transitivity"]):
            warnings.append(f"{verb['word']} and its pair {other['word']} have the same type")
    looks = [w for w in verbs.values() if w["group"] == "godan"]
    looks = [w["word"] for w in looks if re.search(r"[いきぎしじちにひびみりえけげせぜてでねへべめれ]る$",
                                                  w["reading"] or w["word"])]
    if looks:
        print("godan verbs that look like ichidan, please check:", " ".join(looks))


def write(path, words, language, descript):
    source = (RUST / "src/vocab/db.rs").read_text(encoding="utf-8")
    schema = re.search(r'const SCHEMA: &str = "(.*?)";', source, re.S)[1]
    version = int(re.search(r"const VERSION: i64 = (\d+);", source)[1])
    if version != 1:
        sys.exit(f"the format has version {version} now, so please update this program first")
    now = int(time.time())
    created = int(datetime.datetime.now().strftime("%Y%m%d%H%M%S"))
    with path.open("xb"):
        pass  # Never replaces a book.
    db = sqlite3.connect(path)
    with db:
        for statement in schema.split(";"):
            db.execute(statement)
        info = ("Easy Vocabulary Book", version, descript, language, now, now, 0)
        db.execute("INSERT INTO db_info VALUES (?,?,?,?,?,?,?)", info)
        for i, w in enumerate(words, now):
            row = (i, w["word"], w["reading"], w["class"], "\n".join(w["meanings"]), w["note"])
            row += (w["transitivity"], w["group"], created, now)
            db.execute("INSERT INTO words VALUES (?,?,?,?,?,?,?,?,?,?)", row)
            forms = {**w["forms"]}
            if w["pair"]:
                forms["transitive_pair"] = (w["pair"] + [""])[:2]
            forms = [(i, n, k, *v) for n, (k, v) in enumerate(forms.items())]
            db.executemany("INSERT INTO word_forms VALUES (?,?,?,?,?)", forms)
            sentences = [(i, n, *(s + [""])[:2]) for n, s in enumerate(w["sentences"])]
            db.executemany("INSERT INTO sentences VALUES (?,?,?,?)", sentences)
            tags = [(i, tag) for tag in dict.fromkeys(w["tags"])]
            db.executemany("INSERT INTO tags VALUES (?,?)", tags)
    db.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("words", type=Path)
    parser.add_argument("book", type=Path, nargs="?")
    parser.add_argument("--language", choices=CLASSES, default="ja")
    parser.add_argument("--descript", default="")
    options = parser.parse_args()
    words = read(options.words, options.language)
    check_together(words)
    for kind, messages in (("warning", warnings), ("error", errors)):
        for message in messages:
            print(f"{kind}: {message}")
    print(f"{len(words)} words, {len(warnings)} warnings, {len(errors)} errors")
    if errors:
        sys.exit(1)
    if options.book:
        write(options.book, words, options.language, options.descript)
        print(f"written: {options.book}")


if __name__ == "__main__":
    main()
