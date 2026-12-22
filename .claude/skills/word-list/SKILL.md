---
name: word-list
description: Turns any word list (Markdown tables, notes, text, a photo of a textbook page) into a vocabulary book for EasyVocaBook that the program can import. Use it when the user has words from a lesson, a textbook or their own notes and wants them in the program.
---

# Word lists for EasyVocaBook

The input has no fixed format. You read it, understand each word and write one JSON line per word.
`build.py` in this folder does what follows fixed rules: it conjugates, checks and writes the book.

## Steps

1. Read all of the input with line numbers. Find out what each column or part means. The same
   column may mean different things in different files.
2. Decide on the tags. Use lessons if the input names them, otherwise the topic of the file, such
   as 飲食. Ask only if nothing suggests a tag.
3. Write `words.jsonl` in the scratchpad. For a photo, write its text into a file first.
4. Run `python3 -I build.py words.jsonl` and fix every error. Look at every warning and either fix
   it or know why it is right.
5. Run it again with the book: `build.py words.jsonl new.db --language ja --descript "…"`. It never
   replaces a file. Never write into a book of the user; the program imports the new one, skips
   words that exist and adds their tags.
6. Tell the user where the file is, what you corrected in their list, and what you were unsure of.
   To get it into a book: open that book, choose Import and select the new one. The new book has to
   be in the list for that, which the Restore command does.

## Format

The first line names the source, and the words that follow belong to it. `skip` has the lines that
are not words, with the reason; blank ones need none. `build.py` reports every line that is neither
used nor skipped, so nothing gets lost.

```json
{"file": "~/list.md", "tags": ["第 12 課"], "skip": {"1": "heading", "2": "heading"}}
{"lines": [3], "word": "開ける", "reading": "あける", "class": "verb", "group": "ichidan", "transitivity": "transitive", "pair": ["開く", "あく"], "meanings": ["打開"]}
{"lines": [4], "word": "ゆっくり", "class": "adverb", "meanings": ["慢慢地"]}
```

| Field | Content |
|---|---|
| `word` | Dictionary form, as it is usually written |
| `reading` | Kana of the dictionary form. English: phonetic symbols. Leave it out for words in kana |
| `class` | English: noun, verb, adjective, adverb, pronoun, preposition, conjunction, interjection, other. Japanese: noun, verb, i-adj, na-adj, adverb, particle, aux-verb, conjunction, other. Other languages: noun, verb, adjective, adverb, other |
| `meanings` | One meaning per item, the main one first, in the language of the list |
| `group` | Japanese verbs: godan, ichidan, irregular |
| `transitivity` | Japanese verbs: intransitive, transitive, ambitransitive |
| `pair` | Japanese verbs: the verb and its reading, only for real pairs |
| `forms` | `{"past_tense": "went"}`, or `["書いて", "かいて"]` with a reading. Always for English verbs, for nouns with an irregular plural and for adjectives. Regular Japanese forms are filled in by `build.py` |
| `sentences` | `[["雨が降っています。", "正在下雨。"]]`. Only from the input, or if the user asks for them |
| `note` | Whatever helps and fits nowhere else: origin of a loan word, usage, another spelling |
| `tags` | In addition to those of the file |

## How the program uses the words

These rules explain most decisions:

- It shows one meaning and wants the word. The user has to type `word` or `reading` exactly, so
  neither may contain brackets, `～`, spaces or two spellings.
- Another word with an identical meaning also counts as right. So write the same meaning the same
  way everywhere, and keep words apart that differ: `(燈)關著` and `關(電器)` are better than 關.
  Hints in brackets belong to the meaning they limit.
- It asks for the pair of a verb. A wrong pair teaches something wrong.

## Rules for Japanese

- Lists often show polite forms and their reading. Store 起きる／おきる, not 起きます／おきます.
- Do not trust transitivity, group and pairs of a list. Work them out, and tell the user about
  corrections. Empty often only means that nobody filled it in.
- The group follows the verb, not its sound: 帰る, 切る, 入る, 走る, 知る, 要る are godan, and
  起きる, 借りる, 浴びる, できる, 足りる are ichidan.
- A pair is one intransitive and one transitive verb of the same root and event: 開く／開ける,
  消える／消す. These are not pairs: causatives (食べさせる), potentials (洗える, 置ける), passives
  (捨てられる), and different roles (貸す／借りる). If the list says there is none, but there is one
  (立つ／立てる), leave it out and tell the user: it would add a word that was not learned.
- `する` words: 勉強します is the verb 勉強する, irregular. 紅葉狩り (をします) is the noun 紅葉狩り.
- Several spellings: if the meaning is the same, use the common one and put the other into the
  note (作る, 也寫「造る」). If it differs, make several words (暑い, 熱い), each with its own meaning.
- Several words in one cell (夜、晩) become several words.
- Optional parts such as [お]正月: use the form that is said more often, and note the other.
- Particles and objects in brackets, such as [試合に～]出ます, belong in the note: 試合に出る.
- Set phrases such as 気をつける and 役に立つ are verbs without a `transitivity`. Greetings and sentences are `other`.
- Words of the pattern 〜までに are stored without `～`. The meaning or the note tells the position.
- `なの` adjectives that are also nouns (病気, 元気) get the class with which the list uses them.

## Mistakes in the input

Fix clear mistakes (wrong kana, kana of another word, simplified or Chinese characters in a
Japanese word) and list them for the user. If a word is unusual but may be meant that way, keep it
and ask at the end.
