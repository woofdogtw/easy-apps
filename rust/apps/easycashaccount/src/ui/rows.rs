//! A long list whose rows have different heights.

use gpui_kit::{
    AnyElement, App, IntoElement, ListAlignment, ListState, ParentElement as _, Pixels,
    Styled as _, Window, canvas, component::scroll::ScrollableElement as _, div, list, px,
};
use std::{cell::Cell, ops::Deref, rc::Rc};

/// Only rows near the visible ones are measured. The scrollbar needs an estimate for the others,
/// otherwise it can only reach those that have been drawn before.
pub struct Rows {
    state: ListState,
    measured: Rc<Cell<Measured>>,
}

#[derive(Clone, Copy)]
struct Measured {
    /// The width of the list.
    width: Pixels,
    /// The usual height of a row.
    height: Pixels,
}

impl Deref for Rows {
    type Target = ListState;

    fn deref(&self) -> &ListState {
        &self.state
    }
}

impl Rows {
    /// `height` is the estimate until something has been drawn.
    pub fn new(height: Pixels) -> Self {
        let width = px(0.);
        Self {
            state: ListState::new(0, ListAlignment::Top, px(200.)),
            measured: Rc::new(Cell::new(Measured { width, height })),
        }
    }

    /// Call after the rows have changed.
    pub fn reset(&self, count: usize) {
        let height = self.measured.get().height;
        self.state.reset_with_uniform_height(count, height);
    }

    pub fn render(
        &self,
        row: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> AnyElement {
        let (state, measured) = (self.state.clone(), self.measured.clone());
        // GPUI forgets all estimates when the width changes, and also when it draws the list for
        // the first time. This comes after the list and before the scrollbar.
        let estimates = canvas(move |_, _, _| estimate(&state, &measured), |_, _, _, _| {});
        div()
            .relative()
            .size_full()
            .child(list(self.state.clone(), row).size_full())
            .child(estimates.absolute().size_0())
            .vertical_scrollbar(&self.state)
            .into_any_element()
    }
}

fn estimate(state: &ListState, measured: &Cell<Measured>) {
    let width = state.viewport_bounds().size.width;
    if width == measured.get().width {
        return;
    }
    let first = state.logical_scroll_top().item_ix;
    let heights = (first..state.item_count()).map_while(|i| state.bounds_for_item(i));
    let (count, sum) = heights.fold((0, px(0.)), |(n, sum), b| (n + 1, sum + b.size.height));
    let height = match count {
        0 => measured.get().height,
        n => sum / n as f32,
    };
    measured.set(Measured { width, height });
    // It has the same rows. Those that have been measured keep their heights.
    let _ = state.clone().with_uniform_item_height(height);
}
