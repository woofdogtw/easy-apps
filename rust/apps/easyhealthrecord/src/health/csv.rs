//! CSV export.

use super::{Kind, Record};
use std::io::{self, Write};

/// Texts in the current language.
#[derive(Debug, Clone)]
pub struct Labels {
    pub id: String,
    pub time: String,
    /// In the order of the fields of the kind.
    pub fields: Vec<String>,
    pub meal: String,
    /// In the order of `Meal::ALL`.
    pub meals: [String; 3],
    pub comment: String,
}

/// UTF-8 with a BOM, so that Excel shows non-ASCII text correctly. The values are the stored ones;
/// what has not been measured is empty.
pub fn write(
    mut out: impl Write,
    kind: Kind,
    records: &[Record],
    labels: &Labels,
) -> io::Result<()> {
    let has_meal = kind == Kind::Glucose;
    let mut header = vec![&labels.id, &labels.time];
    header.extend(&labels.fields);
    if has_meal {
        header.push(&labels.meal);
    }
    header.push(&labels.comment);
    let header: Vec<_> = header.iter().map(|s| s.as_str()).collect();
    write!(out, "\u{feff}{}\r\n", header.join(","))?;
    for r in records {
        let e = &r.entry;
        write!(out, "{},{}", r.id, e.time)?;
        for value in &e.values {
            if value.is_zero() {
                write!(out, ",")?;
            } else {
                write!(out, ",{}", value.normalize())?;
            }
        }
        if has_meal {
            write!(out, ",{}", labels.meals[e.meal as usize])?;
        }
        write!(out, ",{}\r\n", quote(&e.comment))?;
    }
    out.flush()
}

fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}
