//! How the values of a record are placed: in a table if every column has enough room, otherwise
//! below each other. No UI code.

use crate::health::Kind;

/// For the scroll bar.
const MARGIN: f32 = 16.;
/// The most that a column of numbers gets. The comments take the rest.
const WIDEST: f32 = 80.;
/// Names of four Chinese characters need this to fit into one line.
const ONE_LINE: f32 = 72.;
const WIDEST_CELL: f32 = 110.;

/// The least width of each column.
struct Minimum {
    time: f32,
    values: &'static [f32],
    meal: Option<f32>,
    comment: f32,
}

fn minimum(kind: Kind) -> Minimum {
    match kind {
        Kind::Weight => Minimum {
            time: 134.,
            values: &[50., 46., 46., 46., 50., 44., 50., 46., 46., 44.],
            meal: None,
            comment: 120.,
        },
        Kind::Pressure => Minimum {
            time: 134.,
            values: &[64., 64., 56.],
            meal: None,
            comment: 140.,
        },
        Kind::Glucose => Minimum {
            time: 134.,
            values: &[72.],
            meal: Some(78.),
            comment: 140.,
        },
    }
}

/// The widths of a table.
#[derive(Debug, Clone, PartialEq)]
pub struct Columns {
    pub time: f32,
    pub values: Vec<f32>,
    pub meal: Option<f32>,
    pub comment: f32,
    /// The names need two lines.
    pub two_lines: bool,
}

/// `None` when the table does not fit.
pub fn table(kind: Kind, room: f32) -> Option<Columns> {
    let least = minimum(kind);
    let meal = least.meal.unwrap_or_default();
    let needed = least.time + least.values.iter().sum::<f32>() + meal + least.comment + MARGIN;
    if room < needed {
        return None;
    }
    let more = ((room - needed) / 2. / least.values.len() as f32).floor();
    let widen = |width: &f32| (width + more).min(WIDEST).max(*width);
    let values: Vec<_> = least.values.iter().map(widen).collect();
    let rest = room - MARGIN - least.time - meal - values.iter().sum::<f32>();
    Some(Columns {
        time: least.time,
        two_lines: values.iter().any(|w| *w < ONE_LINE),
        values,
        meal: least.meal,
        comment: rest,
    })
}

/// The width of a value when the table does not fit.
pub fn cell(kind: Kind, room: f32) -> f32 {
    let columns = match kind {
        Kind::Weight => 5.,
        Kind::Pressure => 3.,
        Kind::Glucose => 2.,
    };
    (room / columns).floor().min(WIDEST_CELL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_decides_by_itself() {
        let fits = |room| Kind::ALL.map(|kind| table(kind, room).is_some());
        assert_eq!(fits(750.), [true; 3]);
        assert_eq!(fits(720.), [false, true, true]);
        assert_eq!(fits(450.), [false, false, true]);
        assert_eq!(fits(420.), [false; 3]);
    }

    #[test]
    fn the_columns_fill_the_room() {
        for kind in Kind::ALL {
            for room in [760., 900., 1500.] {
                let c = table(kind, room).unwrap();
                assert_eq!(c.values.len(), kind.fields().len());
                assert!(c.values.iter().all(|w| *w <= WIDEST));
                let sum = c.time + c.values.iter().sum::<f32>() + c.meal.unwrap_or_default();
                assert_eq!(sum + c.comment + MARGIN, room);
                assert!(c.comment >= minimum(kind).comment);
            }
        }
        assert!(table(Kind::Weight, 760.).unwrap().two_lines);
        assert!(!table(Kind::Weight, 1500.).unwrap().two_lines);
        assert!(!table(Kind::Glucose, 440.).unwrap().two_lines);
    }

    #[test]
    fn the_cells_fit_into_narrow_windows() {
        assert_eq!(cell(Kind::Weight, 330.), 66.);
        assert_eq!(cell(Kind::Glucose, 700.), WIDEST_CELL);
    }
}
