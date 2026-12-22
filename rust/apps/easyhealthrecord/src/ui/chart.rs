//! A line chart over time. Unlike the one of the components, its points are placed by their time
//! and it can have several lines.

use super::{app::AppView, text};
use crate::health::{Date, Moment, Number, number};
use gpui_kit::{
    App, Bounds, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    PathBuilder, Pixels, Point, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TextAlign, Window,
    base::TestSupportExt as _,
    canvas,
    component::{ActiveTheme as _, h_flex, v_flex},
    div, fill, point,
    prelude::FluentBuilder as _,
    px, size,
};
use rust_decimal::prelude::ToPrimitive as _;

const HEIGHT: f32 = 200.;
/// The room for the numbers on the left.
const LEFT: f32 = 48.;
/// The room for the dates below.
const BOTTOM: f32 = 24.;
const TOP: f32 = 8.;
/// The space between the outer points and the edges.
const INSET: f32 = 10.;
const FONT: f32 = 12.;
/// More points than this would hide the line.
const MAX_DOTS: usize = 60;
const DAY: i64 = 1440;

pub struct Line {
    pub name: String,
    pub color: Hsla,
    pub points: Vec<(Moment, Number)>,
}

/// A point with the minutes since some fixed time and its value.
type Place = (i64, f64);

/// The range of the values, and what is written beside it.
#[derive(Debug, Clone, PartialEq)]
struct Scale {
    time: (i64, i64),
    value: (f64, f64),
    marks: Vec<f64>,
}

impl Scale {
    /// `None` without any point.
    fn new(points: impl Iterator<Item = Place> + Clone) -> Option<Self> {
        let times = points.clone().map(|p| p.0);
        let time = (times.clone().min()?, times.max()?);
        let values = points.map(|p| p.1);
        let (low, high) = values.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
        let margin = if high > low { (high - low) * 0.12 } else { 1. };
        let (low, high) = (low - margin, high + margin);
        let step = step((high - low) / 5.);
        let first = (low / step).ceil() as i64;
        let last = (high / step).floor() as i64;
        Some(Self {
            time,
            value: (low, high),
            marks: (first..=last).map(|i| i as f64 * step).collect(),
        })
    }

    /// The place between the left and the right edge, from 0 to 1.
    fn across(&self, time: i64) -> f32 {
        let (first, last) = self.time;
        if last == first {
            return 0.5;
        }
        ((time - first) as f64 / (last - first) as f64) as f32
    }

    /// The place between the top and the bottom, from 0 to 1.
    fn down(&self, value: f64) -> f32 {
        let (low, high) = self.value;
        ((high - value) / (high - low)) as f32
    }

    /// Dates at equal distances, with their place from 0 to 1.
    fn dates(&self) -> Vec<(f32, String)> {
        let (first, last) = self.time;
        let long = last - first > 300 * DAY;
        let mut dates: Vec<(f32, String)> = Vec::new();
        for i in 0..4 {
            let time = first + (last - first) * i / 3;
            let Some(date) = Date::from_minutes(time) else {
                continue;
            };
            let label = if long {
                format!("{}/{}", date.year(), date.month())
            } else {
                format!("{}/{}", date.month(), date.day())
            };
            if dates.last().is_none_or(|(_, before)| *before != label) {
                dates.push((self.across(time), label));
            }
        }
        dates
    }
}

/// The next larger number that is 1, 2 or 5 followed by zeros.
fn step(least: f64) -> f64 {
    let power = 10f64.powf(least.log10().floor());
    let round = [1., 2., 5., 10.].map(|n| n * power);
    round.into_iter().find(|n| *n >= least).unwrap_or(round[3])
}

/// The point whose time is the closest to `across`, a place from 0 to 1.
fn nearest(scale: &Scale, points: &[Place], across: f32) -> Option<usize> {
    let distance = |i: &usize| (scale.across(points[*i].0) - across).abs();
    (0..points.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

struct Drawn {
    name: String,
    color: Hsla,
    places: Vec<Place>,
    /// What is shown when the mouse is near a point.
    labels: Vec<(Moment, Number)>,
}

impl Drawn {
    fn new(line: &Line) -> Self {
        let mut drawn = Self {
            name: line.name.clone(),
            color: line.color,
            places: Vec::new(),
            labels: Vec::new(),
        };
        for (time, value) in &line.points {
            // Dates that do not exist have no place.
            if let Some(minutes) = time.minutes() {
                let place = value.to_f64().unwrap_or_default();
                drawn.places.push((minutes, place));
                drawn.labels.push((*time, *value));
            }
        }
        drawn
    }
}

struct Colors {
    text: Hsla,
    muted: Hsla,
    border: Hsla,
    back: Hsla,
}

pub fn chart(lines: &[Line], cx: &Context<AppView>) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = Colors {
        text: theme.foreground,
        muted: theme.muted_foreground,
        border: theme.border,
        back: theme.background,
    };
    let legend = (lines.len() > 1).then(|| {
        let name = |line: &Line| {
            let mark = div().size(px(10.)).rounded(px(2.)).bg(line.color);
            h_flex().gap_1().child(mark).child(line.name.clone())
        };
        h_flex()
            .gap_4()
            .pl(px(LEFT))
            .text_xs()
            .text_color(theme.muted_foreground)
            .children(lines.iter().map(name))
    });
    let names: Vec<_> = lines.iter().map(|line| line.name.to_string()).collect();
    let drawn: Vec<_> = lines.iter().map(Drawn::new).collect();
    v_flex()
        .w_full()
        .gap_1()
        .child(
            div()
                .id("chart")
                .test_support()
                .role(Role::Image)
                .aria_label(names.join(", "))
                .w_full()
                .h(px(HEIGHT))
                // The mouse shows the nearest point.
                .on_mouse_move(cx.listener(|_, _, _, cx| cx.notify()))
                .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| paint(&drawn, &colors, bounds, window, cx),
                    )
                    .size_full(),
                ),
        )
        .when_some(legend, |this, legend| this.child(legend))
}

/// `anchor` is the part of the text that is on the left of `at`, from 0 to 1.
fn write(
    text: String,
    at: Point<Pixels>,
    anchor: f32,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let mut run = window.text_style().to_run(text.len());
    run.color = color;
    let text = SharedString::from(text);
    let line = window
        .text_system()
        .shape_line(text, px(FONT), &[run], None);
    let origin = point(at.x - line.width * anchor, at.y);
    // A missing glyph is no reason to stop.
    let _ = line.paint(origin, px(FONT + 4.), TextAlign::Left, None, window, cx);
}

fn dot(at: Point<Pixels>, radius: f32, color: Hsla, window: &mut Window) {
    let corner = point(at.x - px(radius), at.y - px(radius));
    let bounds = Bounds::new(corner, size(px(radius * 2.), px(radius * 2.)));
    window.paint_quad(fill(bounds, color).corner_radii(px(radius)));
}

fn paint(
    lines: &[Drawn],
    colors: &Colors,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let points = lines.iter().flat_map(|l| l.places.iter().copied());
    let Some(scale) = Scale::new(points) else {
        return;
    };
    let left = bounds.left() + px(LEFT);
    let plot = Bounds::from_corners(
        point(left + px(INSET), bounds.top() + px(TOP)),
        point(bounds.right() - px(INSET), bounds.bottom() - px(BOTTOM)),
    );
    let x = |across: f32| plot.left() + plot.size.width * across;
    let y = |value: f64| plot.top() + plot.size.height * scale.down(value);
    for mark in &scale.marks {
        let line = point(left, y(*mark));
        let width = bounds.right() - left;
        window.paint_quad(fill(Bounds::new(line, size(width, px(1.))), colors.border));
        let label = Number::try_from(*mark).map(number::round);
        let label = label.unwrap_or_default().to_string();
        let at = point(left - px(6.), line.y - px(FONT / 2. + 2.));
        write(label, at, 1., colors.muted, window, cx);
    }
    for (across, label) in scale.dates() {
        let at = point(x(across), plot.bottom() + px(6.));
        write(label, at, across, colors.muted, window, cx);
    }
    for line in lines {
        let place = |p: &Place| point(x(scale.across(p.0)), y(p.1));
        let mut path = PathBuilder::stroke(px(2.));
        for (i, p) in line.places.iter().enumerate() {
            if i == 0 {
                path.move_to(place(p));
            } else {
                path.line_to(place(p));
            }
        }
        if line.places.len() > 1
            && let Ok(path) = path.build()
        {
            window.paint_path(path, line.color);
        }
        if line.places.len() <= MAX_DOTS {
            for p in &line.places {
                dot(place(p), 3., line.color, window);
            }
        }
    }
    let mouse = window.mouse_position();
    if bounds.contains(&mouse) {
        let across = (mouse.x - plot.left()) / plot.size.width;
        paint_nearest(lines, &scale, across, colors, plot, window, cx);
    }
}

/// Marks the points that are the closest to the mouse and writes their values.
fn paint_nearest(
    lines: &[Drawn],
    scale: &Scale,
    across: f32,
    colors: &Colors,
    plot: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut time = None;
    let mut values = Vec::new();
    for line in lines {
        let Some(i) = nearest(scale, &line.places, across) else {
            continue;
        };
        let (minutes, value) = line.places[i];
        // All lines have to be about the same record.
        if time.is_some_and(|(before, _)| before != minutes) {
            continue;
        }
        let (moment, number) = line.labels[i];
        time = Some((minutes, moment));
        values.push(format!("{} {}", line.name, number::round(number)));
        let x = plot.left() + plot.size.width * scale.across(minutes);
        let y = plot.top() + plot.size.height * scale.down(value);
        dot(point(x, y), 5., line.color, window);
        dot(point(x, y), 2.5, colors.back, window);
    }
    let Some((minutes, moment)) = time else {
        return;
    };
    let label = format!("{}  {}", text::moment(moment), values.join("  "));
    let place = scale.across(minutes);
    let x = plot.left() + plot.size.width * place;
    // Behind the text, so that it can be read on top of the lines.
    let run = window.text_style().to_run(label.len());
    let line = window
        .text_system()
        .shape_line(label.clone().into(), px(FONT), &[run], None);
    let origin = point(x - line.width * place - px(6.), plot.top() - px(4.));
    let back = Bounds::new(origin, size(line.width + px(12.), px(FONT + 10.)));
    window.paint_quad(
        fill(back, colors.back)
            .corner_radii(px(4.))
            .border_widths(px(1.))
            .border_color(colors.border),
    );
    let at = point(x, origin.y + px(3.));
    write(label, at, place, colors.text, window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_are_round_numbers() {
        assert_eq!(
            [0.03, 0.2, 3., 7., 11.].map(step),
            [0.05, 0.2, 5., 10., 20.]
        );
        let scale = Scale::new([(0, 70.), (10, 80.)].into_iter()).unwrap();
        assert_eq!(scale.marks, [70., 75., 80.]);
        assert!(Scale::new(std::iter::empty()).is_none());
        // One value alone is in the middle.
        let scale = Scale::new([(5, 70.)].into_iter()).unwrap();
        assert_eq!((scale.across(5), scale.down(70.)), (0.5, 0.5));
        assert_eq!(scale.dates().len(), 1);
    }

    #[test]
    fn points_are_placed_by_their_time() {
        let points = [(0, 1.), (10 * DAY, 2.), (40 * DAY, 3.)];
        let scale = Scale::new(points.into_iter()).unwrap();
        assert_eq!(scale.across(10 * DAY), 0.25);
        let near = |across| nearest(&scale, &points, across);
        assert_eq!([0., 0.2, 0.6, 0.7, 2.].map(near), [0, 1, 1, 2, 2].map(Some));
        let dates: Vec<_> = scale.dates().into_iter().map(|d| d.1).collect();
        assert_eq!(dates, ["1/1", "1/14", "1/27", "2/10"]);
        let long = Scale::new([(0, 1.), (730 * DAY, 2.)].into_iter()).unwrap();
        assert_eq!(long.dates()[3].1, "1972/1");
    }
}
