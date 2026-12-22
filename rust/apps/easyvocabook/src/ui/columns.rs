//! The columns of the table. No UI code.

/// For the scroll bar.
const MARGIN: f32 = 16.;

/// The widths of the columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    pub word: f32,
    pub reading: f32,
    pub class: f32,
    pub meaning: f32,
    /// The form that is learned together with the word.
    pub companion: f32,
    pub skill: f32,
}

const LEAST: Columns = Columns {
    word: 110.,
    reading: 100.,
    class: 50.,
    meaning: 120.,
    companion: 92.,
    skill: 76.,
};

impl Columns {
    fn sum(self) -> f32 {
        self.word + self.reading + self.class + self.meaning + self.companion + self.skill
    }
}

/// `None` when the table does not fit.
pub fn table(room: f32) -> Option<Columns> {
    let rest = room - MARGIN - LEAST.sum();
    if rest < 0. {
        return None;
    }
    let more = (rest / 4.).floor();
    Some(Columns {
        word: LEAST.word + more,
        reading: LEAST.reading + more,
        companion: LEAST.companion + more,
        meaning: LEAST.meaning + rest - 3. * more,
        ..LEAST
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_fill_the_room() {
        let least = LEAST.sum() + MARGIN;
        assert!(table(least - 1.).is_none());
        assert_eq!(table(least), Some(LEAST));
        for room in [600., 751., 1500.] {
            let columns = table(room).unwrap();
            assert_eq!(columns.sum() + MARGIN, room);
            assert!(columns.meaning >= LEAST.meaning);
        }
    }
}
