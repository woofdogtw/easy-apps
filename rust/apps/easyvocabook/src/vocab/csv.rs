//! CSV export.

use super::{Transitivity, VerbGroup, Word, practice, stats};
use std::io::{self, Write};

/// The number of columns.
pub const COLUMNS: usize = 13;

/// UTF-8 with a BOM, so that Excel shows non-ASCII text correctly. Several values in one cell are
/// separated by line breaks.
///
/// `name` translates the keys of classes, forms, types and groups. Names given by the user are to
/// be returned as they are.
pub fn write(
    mut out: impl Write,
    words: &[Word],
    header: &[String; COLUMNS],
    name: impl Fn(&str) -> String,
) -> io::Result<()> {
    write!(out, "\u{feff}")?;
    row(&mut out, header)?;
    for word in words {
        let e = &word.entry;
        let named = |key: &str| {
            if key.is_empty() {
                String::new()
            } else {
                name(key)
            }
        };
        let forms = e.forms.iter().map(|f| {
            let value = if f.value.is_empty() {
                &f.reading
            } else {
                &f.value
            };
            let reading = if f.value.is_empty() { "" } else { &f.reading };
            format!("{}: {}", name(&f.label), with(value, reading))
        });
        let sentences = e.sentences.iter().map(|s| with(&s.text, &s.translation));
        let skill = practice::skill(&word.log);
        let cells = [
            e.word.clone(),
            e.reading.clone(),
            named(&e.class),
            named(e.transitivity.map_or("", Transitivity::key)),
            named(e.group.map_or("", VerbGroup::key)),
            e.meanings.join("\n"),
            forms.collect::<Vec<_>>().join("\n"),
            sentences.collect::<Vec<_>>().join("\n"),
            e.note.clone(),
            e.tags.join("\n"),
            word.created.date().to_string(),
            stats::questions(word).to_string(),
            skill.map_or(String::new(), |s| format!("{:.0}%", s * 100.0)),
        ];
        row(&mut out, &cells)?;
    }
    out.flush()
}

fn with(text: &str, more: &str) -> String {
    if more.is_empty() {
        text.to_owned()
    } else {
        format!("{text} ({more})")
    }
}

fn row(out: &mut impl Write, cells: &[String; COLUMNS]) -> io::Result<()> {
    let quote = |cell: &String| format!("\"{}\"", cell.replace('"', "\"\""));
    let cells = cells.each_ref().map(quote);
    write!(out, "{}\r\n", cells.join(","))
}
