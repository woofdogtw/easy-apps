//! CSV export.

use super::Transaction;
use std::io::{self, Write};

/// Texts in the current language.
#[derive(Debug, Clone)]
pub struct Labels<'a> {
    /// No., date, type, in/exp, money, description, location.
    pub columns: [&'a str; 7],
    /// Income, expense, budget.
    pub kinds: [&'a str; 3],
}

/// UTF-8 with a BOM, so that Excel shows non-ASCII text correctly. Amounts are the stored values,
/// without thousands separators.
pub fn write(mut out: impl Write, transactions: &[Transaction], labels: &Labels) -> io::Result<()> {
    write!(out, "\u{feff}{}\r\n", labels.columns.join(","))?;
    for t in transactions {
        let e = &t.entry;
        write!(
            out,
            "{},{},{},{},{},{},{}\r\n",
            t.no,
            e.date,
            quote(&e.type_name),
            labels.kinds[e.kind as usize],
            e.money.normalize(),
            quote(&e.descript),
            quote(&e.location)
        )?;
    }
    out.flush()
}

fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}
