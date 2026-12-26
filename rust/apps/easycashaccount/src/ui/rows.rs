//! A long list whose rows have different heights.

use gpui_kit::{
    AnyElement, App, Bounds, IntoElement, ListAlignment, ListState, ParentElement as _, Pixels,
    Point, Size, Styled as _, Window, canvas,
    component::{
        ActiveTheme as _,
        scroll::{ScrollableElement as _, ScrollbarHandle},
    },
    div, list, px,
};
use std::{cell::Cell, ops::Deref, rc::Rc};

/// Only rows near the visible ones are measured. The scrollbar needs an estimate for the others,
/// otherwise it can only reach those that have been drawn before.
pub struct Rows {
    state: ListState,
    scrollbar: Held<ListState>,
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
        let state = ListState::new(0, ListAlignment::Top, px(200.));
        Self {
            scrollbar: Held::new(state.clone()),
            state,
            measured: Rc::new(Cell::new(Measured { width, height })),
        }
    }

    /// Call after the rows have changed.
    pub fn reset(&self, count: usize) {
        let height = self.measured.get().height;
        self.state.reset_with_uniform_height(count, height);
    }

    /// `over` is drawn over the list, under the scrollbar.
    pub fn render(
        &self,
        row: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
        over: Vec<AnyElement>,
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
            .children(over)
            .vertical_scrollbar(&self.scrollbar)
            .into_any_element()
    }

    /// See [`Held::bubble`].
    pub fn bubble(&self, label: impl IntoElement, cx: &App) -> Option<AnyElement> {
        self.scrollbar.bubble(label, cx)
    }
}

const BUBBLE_HEIGHT: f32 = 32.;

/// A scroll handle that knows when the thumb of its scrollbar is held.
#[derive(Clone)]
pub struct Held<H> {
    handle: H,
    held: Rc<Cell<bool>>,
}

impl<H> Held<H> {
    pub fn new(handle: H) -> Self {
        let held = Rc::default();
        Self { handle, held }
    }
}

impl<H: ScrollbarHandle> Held<H> {
    /// While the thumb is held, a bubble beside it that tells where the list is. Goes over the
    /// list, under the scrollbar.
    pub fn bubble(&self, label: impl IntoElement, cx: &App) -> Option<AnyElement> {
        if !self.held.get() {
            return None;
        }
        let height = self.handle.viewport_bounds().size.height;
        let room = self.handle.content_size().height - height;
        let at = match room > px(0.) {
            true => (self.handle.offset().y.abs() / room).clamp(0., 1.),
            false => 0.,
        };
        let top = (height - px(BUBBLE_HEIGHT)).max(px(0.)) * at;
        let theme = cx.theme();
        let bubble = div()
            .absolute()
            .top(top)
            .right(px(24.))
            .h(px(BUBBLE_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .rounded_md()
            .shadow_md()
            .bg(theme.primary)
            .text_color(theme.primary_foreground)
            .whitespace_nowrap()
            .child(label);
        Some(bubble.into_any_element())
    }
}

impl<H> Deref for Held<H> {
    type Target = H;

    fn deref(&self) -> &H {
        &self.handle
    }
}

impl<H: ScrollbarHandle> ScrollbarHandle for Held<H> {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.handle.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.handle.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        self.handle.content_size()
    }

    fn start_drag(&self) {
        self.held.set(true);
        self.handle.start_drag();
    }

    fn end_drag(&self) {
        self.held.set(false);
        self.handle.end_drag();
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
