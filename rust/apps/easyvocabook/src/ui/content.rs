//! The words of a list and how they are arranged into rows. No UI code.

use crate::vocab::{
    Language, Word,
    list::{self, Group, Needle, SortBy},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    pub by: SortBy,
    pub descending: bool,
}

impl Order {
    /// Selecting the same one again turns it.
    pub fn select(&mut self, by: SortBy) {
        self.descending = self.by == by && !self.descending;
        self.by = by;
    }

    /// The name of its icon.
    pub fn arrow(self) -> &'static str {
        if self.descending {
            "arrow-down"
        } else {
            "arrow-up"
        }
    }
}

impl Default for Order {
    fn default() -> Self {
        Self {
            by: SortBy::Word,
            descending: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct Content {
    /// The numbers of the words from top to bottom.
    ids: Vec<i64>,
    groups: Vec<Section>,
    /// How many of the words have been practiced.
    pub practiced: usize,
    /// How many words there are without the filter.
    pub total: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Section {
    pub group: Group,
    /// The row of its header.
    row: usize,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// The place in `groups`.
    Header(usize),
    Word(i64),
}

impl Content {
    pub fn new<'a>(
        words: impl IntoIterator<Item = &'a Word>,
        language: Language,
        order: Order,
        filter: &Needle,
    ) -> Self {
        let mut content = Self::default();
        let mut shown = Vec::new();
        for word in words {
            content.total += 1;
            if filter.matches(word) {
                content.practiced += usize::from(!word.log.is_empty());
                shown.push(word);
            }
        }
        for (group, words) in list::arrange(shown, language, order.by, order.descending) {
            content.groups.push(Section {
                group,
                row: content.ids.len() + content.groups.len(),
                count: words.len(),
            });
            content.ids.extend(words.iter().map(|w| w.id));
        }
        content
    }

    pub fn ids(&self) -> &[i64] {
        &self.ids
    }

    pub fn groups(&self) -> &[Section] {
        &self.groups
    }

    pub fn row_count(&self) -> usize {
        self.ids.len() + self.groups.len()
    }

    pub fn row(&self, row: usize) -> Option<Row> {
        let group = self.group_of(row);
        if self.groups.get(group)?.row == row {
            Some(Row::Header(group))
        } else {
            self.ids.get(row - group - 1).copied().map(Row::Word)
        }
    }

    /// The group that a row belongs to.
    pub fn group_of(&self, row: usize) -> usize {
        let after = self.groups.partition_point(|g| g.row <= row);
        after.saturating_sub(1)
    }

    pub fn row_of_group(&self, group: usize) -> usize {
        self.groups.get(group).map_or(0, |g| g.row)
    }

    pub fn row_of(&self, id: i64) -> Option<usize> {
        let i = self.position(id)?;
        // The header of the group before has a place in front of each of them.
        let groups = self.groups.iter().enumerate();
        let before = groups.take_while(|(n, g)| g.row - n <= i).count();
        Some(i + before)
    }

    fn position(&self, id: i64) -> Option<usize> {
        self.ids.iter().position(|i| *i == id)
    }

    /// The next word up or down, skipping the headers.
    pub fn neighbor(&self, id: Option<i64>, down: bool) -> Option<i64> {
        let last = self.ids.len().checked_sub(1)?;
        let i = match (id.and_then(|id| self.position(id)), down) {
            (Some(i), true) => (i + 1).min(last),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => 0,
        };
        Some(self.ids[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocab::{Date, Entry, Moment};

    fn word(id: i64, text: &str) -> Word {
        Word {
            id,
            entry: Entry {
                word: text.into(),
                ..Entry::default()
            },
            created: Moment::new(Date(20_260_101), 8, 0, 0),
            modified: 0,
            log: Vec::new(),
        }
    }

    fn sample(order: Order, filter: &str) -> Content {
        let words = [word(1, "bank"), word(2, "apple"), word(3, "ant")];
        Content::new(&words, Language::English, order, &Needle::new(filter))
    }

    /// Headers as negative numbers.
    fn rows(content: &Content) -> Vec<i64> {
        let row = |i| match content.row(i).unwrap() {
            Row::Header(group) => -(group as i64) - 1,
            Row::Word(id) => id,
        };
        (0..content.row_count()).map(row).collect()
    }

    #[test]
    fn rows_are_grouped() {
        let content = sample(Order::default(), "");
        assert_eq!(rows(&content), [-1, 3, 2, -2, 1]);
        assert!(content.row(5).is_none());
        assert_eq!(
            [3, 2, 1, 9].map(|id| content.row_of(id)),
            [Some(1), Some(2), Some(4), None]
        );
        assert_eq!([0, 2, 3, 4].map(|row| content.group_of(row)), [0, 0, 1, 1]);
        assert_eq!(content.row_of_group(1), 3);
        assert!(Content::default().row(0).is_none());

        let content = sample(Order::default(), "AN");
        assert_eq!(rows(&content), [-1, 3, -2, 1]);
        assert_eq!((content.ids().len(), content.total), (2, 3));
    }

    #[test]
    fn selecting_the_same_order_turns_it() {
        let mut order = Order::default();
        order.select(SortBy::Word);
        assert!(order.descending);
        assert_eq!(rows(&sample(order, "")), [-1, 1, -2, 2, 3]);
        order.select(SortBy::Skill);
        assert!(!order.descending);
    }

    #[test]
    fn moves_the_selection() {
        let content = sample(Order::default(), "");
        assert_eq!(content.neighbor(None, true), Some(3));
        assert_eq!(content.neighbor(Some(1), true), Some(1));
        assert_eq!(content.neighbor(Some(1), false), Some(2));
        assert_eq!(content.neighbor(Some(3), false), Some(3));
        assert_eq!(Content::default().neighbor(None, true), None);
    }
}
