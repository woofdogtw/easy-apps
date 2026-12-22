Database Schema
===============

One database file is one vocabulary book. A book has one language, chosen when the book is created
and never changed.

Times follow one rule:

- Times the user sees, or that are counted in days, are local date times stored as a decimal
  `YYYY*10000000000 + MM*100000000 + DD*1000000 + hh*10000 + mm*100 + ss`. This keeps the day of a
  record as the user saw it, even after a change of time zone.
- Times used only to tell which copy is newer are Unix ticks in seconds.

Only facts are stored. Skill, due dates and practice counts are computed from the practice log
when needed, so the practice rules can change without changing the data.

# Database Information

Descriptions:

- `language`: `en` (English), `ja` (Japanese) or `other`. It decides the parts of speech and the
  word forms that the program offers.
- `last_modify`: Updated by every change, including practice. Two files with the same value are
  the same.
- `words_modify`: Updated by changes to the words, their tags and `descript`. Practice does not
  update it. Sync uses it to decide which copy of the words to keep.
- `practice_clear`: Set when the user clears the practice log. Practice rows at or before this time
  are dropped when logs are merged, so cleared rows do not come back from another device.

```mermaid
erDiagram
    db_info {
        TEXT    name           "Application. `Easy Vocabulary Book`"
        INTEGER version        "Database version. Current is `1`"
        TEXT    descript       "UTF-8. Book description"
        TEXT    language       "en, ja or other"
        INTEGER last_modify    "Last change of any kind, Unix tick in seconds. 0 for a new empty book"
        INTEGER words_modify   "Last change to the words, Unix tick in seconds. 0 for a new empty book"
        INTEGER practice_clear "Last time the practice log was cleared, local date time. 0 if never"
    }
```

# Words

Descriptions:

- `id`: The unique word identifier. Use Unix tick in seconds; if it is taken, add 1 until it is
  free. Importing many words at once therefore takes the following seconds.
- `pos`: A key, not a display name. English: `noun`, `verb`, `adjective`, `adverb`, `pronoun`,
  `preposition`, `conjunction`, `interjection`, `other`. Japanese: `noun`, `verb`, `i-adj`,
  `na-adj`, `adverb`, `particle`, `aux-verb`, `conjunction`, `other`. Other languages: `noun`,
  `verb`, `adjective`, `adverb`, `other`. Empty means not classified.
- `meaning`: One meaning per line. The first line is the main meaning.
- `transitivity`, `verb_group`: Japanese verbs only, otherwise empty.
- The same spelling with another part of speech is another word.

```mermaid
erDiagram
    words {
        INTEGER id           "Unique. Word ID"
        TEXT    word         "The word"
        TEXT    reading      "Reading or pronunciation. May be empty"
        TEXT    pos          "Part of speech key"
        TEXT    meaning      "Meanings, one per line"
        TEXT    note         "Note"
        TEXT    transitivity "intransitive, transitive, ambitransitive or empty"
        TEXT    verb_group   "godan, ichidan, irregular or empty"
        INTEGER created      "Date time the word was added, local date time"
        INTEGER modified     "Last change to this word, Unix tick in seconds"
    }
```

# Word Forms

Descriptions:

- `label`: A key for the standard forms of the language and part of speech, or a name the user
  typed for an extra form. Standard keys:

  | Language and part of speech | Keys |
  |---|---|
  | English verb | `past_tense`, `past_participle`, `gerund` |
  | English noun | `plural` |
  | English adjective | `comparative`, `superlative` |
  | Japanese verb | `masu_form`, `te_form`, `nai_form`, `transitive_pair` |
  | Japanese i-adjective | `te_form`, `negative`, `past` |
  | Japanese na-adjective | `te_form`, `negative` |

- `transitive_pair`: The paired verb. No row, or an empty value, means the verb has no pair.
- `seq`: Display order inside one word.

```mermaid
erDiagram
    words ||--o{ word_forms : has
    word_forms {
        INTEGER word_id "Word ID. Deleted with the word"
        INTEGER seq     "Order"
        TEXT    label   "Form key or user label"
        TEXT    value   "The form"
        TEXT    reading "Reading of the form. May be empty"
    }
```

# Sentences

```mermaid
erDiagram
    words ||--o{ sentences : has
    sentences {
        INTEGER word_id     "Word ID. Deleted with the word"
        INTEGER seq         "Order"
        TEXT    sentence    "Example sentence"
        TEXT    translation "Translation. May be empty"
    }
```

# Tags

Descriptions:

- A word may have several tags, for example the lessons it appeared in. Each pair is unique.

```mermaid
erDiagram
    words ||--o{ tags : has
    tags {
        INTEGER word_id "Word ID. Deleted with the word"
        TEXT    name    "Tag"
    }
```

# Practice

Descriptions:

- One row for each item of an answered question. A question has one or two items; all rows of one
  question have the same `time`.
- `item`: `word` (the word was typed from its meaning), `meaning` (meanings were chosen for the
  word), a standard form key, or `trans` (transitivity).
  `transitive_pair` is used both when it is asked with the word and when it is the whole question.
- `result`: `0` wrong, `1` right, `2` gave up and looked at the answer. A skipped question is not
  recorded.
- `(word_id, time, item)` is unique. When the same word is answered twice in one second, the second
  question takes the next second.
- What the user typed is not stored.
- The table is created `WITHOUT ROWID`, which halves its size.

```mermaid
erDiagram
    words ||--o{ practice : has
    practice {
        INTEGER word_id "Word ID. Deleted with the word"
        INTEGER time    "Answer time, local date time"
        TEXT    item    "What was asked"
        INTEGER result  "0: wrong; 1: right; 2: gave up"
    }
```
