//! The small things that matplotlib's arguments ask for, from Rust.

use vizers::{
    Align, Axes, Cell, Color, Dropped, Every, Figure, Hatch, Marker, Output, Rect, Scale, Scene,
    Shape, Sketch, Subfigure, Ticks, Title,
};

const RED: Color = Color::hex(0xff_00_00);

fn figure(draw: impl Fn(&mut Axes)) -> Figure {
    let mut figure = Figure::subplots(1, 1);
    draw(figure.ax(0));
    figure
}

fn scene(figure: &Figure) -> Scene {
    figure.render(&Output::default())
}

fn named<'a>(scene: &'a Scene, words: &str) -> &'a Shape {
    let mut shapes = scene.shapes.iter();
    let found = shapes.find(|s| s.text.as_deref() == Some(words));
    found.unwrap_or_else(|| panic!("{words:?} is not there"))
}

/// How high a unit of y is for a unit of x.
fn aspect(figure: &Figure) -> f64 {
    let rect = figure.places()[0];
    let [x, y, _] = figure.ends()[0];
    (rect.h / (y.1 - y.0)) / (rect.w / (x.1 - x.0))
}

#[test]
fn limits_give_way_to_an_aspect() {
    let mut f = figure(|ax| {
        ax.plot([0.0, 1.0], [0.0, 1.0]).unwrap();
        ax.aspect = Some(1.0);
    });
    let fixed = (f.ends()[0], f.places()[0]);
    f.ax(0).loose = true;
    let free = (f.ends()[0], f.places()[0]);
    assert!((aspect(&f) - 1.0).abs() < 0.01);
    assert!(free.1.w > 1.3 * fixed.1.w, "the chart keeps its room");
    assert!(free.0[0].0 < fixed.0[0].0 && free.0[0].1 > fixed.0[0].1);
    assert_eq!(free.0[1], fixed.0[1], "only the longer side goes on");
}

#[test]
fn limits_end_at_marks() {
    let mut f = figure(|ax| {
        ax.plot([0.3, 9.2], [1.7, 46.0]).unwrap();
        ax.y.limits.1 = Some(47.5);
    });
    f.round_limits = true;
    let [x, y, _] = f.ends()[0];
    let marks = |axis| -> Vec<f64> { f.marks(0, axis).into_iter().map(|m| m.value).collect() };
    assert_eq!((x.0, x.1), (marks(0)[0], *marks(0).last().unwrap()));
    assert!(x.0 <= 0.3 && x.1 >= 9.2);
    assert!(y.0 <= 1.7 && y.1 == 47.5, "what was asked for stays: {y:?}");
}

#[test]
fn marks_of_a_symmetric_scale_are_the_same_on_both_sides() {
    let mut f = figure(|ax| {
        ax.plot([0.0, 1.0], [-1000.0, 1000.0]).unwrap();
        ax.y.scale(Scale::sym_log(1.0));
        ax.y.ticks = Ticks::Mirrored {
            base: 10.0,
            parts: vec![1.0],
            linear: 1.0,
            most: 15,
        };
    });
    f.size = (6.0, 6.0);
    let marks = f.marks(0, 1).into_iter().filter(|m| !m.minor);
    let marks: Vec<f64> = marks.map(|m| m.value.round()).collect();
    let back: Vec<f64> = marks.iter().rev().map(|v| 0.0 - v).collect();
    assert_eq!(marks, back);
    assert!(marks.contains(&0.0) && marks.contains(&1000.0));
}

#[test]
fn markers_stand_evenly_along_a_line() {
    // Crowded at the start, and rare at the end.
    let x: Vec<f64> = (0..=1000)
        .map(|i| (f64::from(i) / 1000.0).powi(3))
        .collect();
    let f = figure(|ax| {
        let line = ax.plot(x.clone(), x.clone()).unwrap();
        line.marker(Marker::Circle);
        line.every(Every::Along {
            first: 0.0,
            step: 0.1,
        });
    });
    let scene = scene(&f);
    let at = scene.shapes.iter().map(|s| &s.at).max_by_key(|at| at.len());
    let at = at.unwrap();
    assert!((9..=11).contains(&at.len()), "{}", at.len());
    let steps = at
        .windows(2)
        .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y));
    let (low, high) = steps.fold((f64::MAX, 0.0_f64), |(a, b), d| (a.min(d), b.max(d)));
    assert!(high < 1.1 * low, "{low} {high}");
}

#[test]
fn signs_of_a_hatch_have_a_colour_of_their_own() {
    let drawn = |hatch: Hatch| {
        let f = figure(|ax| {
            ax.bar([0.0, 1.0], [1.0, 2.0]).unwrap().hatch(hatch.clone());
        });
        let scene = scene(&f);
        let inked = |s: &&Shape| s.stroke.as_ref().is_some_and(|s| s.color == RED);
        scene.shapes.iter().filter(inked).count()
    };
    let hatch = Hatch::parse("//").unwrap();
    assert_eq!(drawn(hatch.clone()), 0);
    assert_eq!(drawn(hatch.colored(RED)), 2);
}

#[test]
fn points_lead_where_they_are_told() {
    let f = figure(|ax| {
        let points = ax.scatter([1.0, 2.0], [1.0, 2.0]).unwrap();
        points.links = vec![Some("https://example.org/a".into()), None];
    });
    let scene = scene(&f);
    let links: Vec<&str> = (scene.shapes.iter())
        .filter_map(|s| s.link.as_deref())
        .collect();
    assert!(!links.is_empty() && links.iter().all(|l| *l == "https://example.org/a"));
}

#[test]
fn a_chart_has_more_titles_than_one() {
    let mut f = figure(|ax| {
        ax.title = "Left".into();
        ax.more_titles.push(Title {
            words: "Right".into(),
            align: Align::Right,
            ..Title::default()
        });
    });
    f.ax(0).plot([1.0, 2.0], [1.0, 2.0]).unwrap();
    let scene = scene(&f);
    let [left, right] = ["Left", "Right"].map(|w| named(&scene, w).bounds().unwrap());
    let chart = f.places()[0];
    assert!(left.right() < right.x && right.bottom() < chart.y);
    assert!((right.right() - chart.right()).abs() < 2.0);
}

#[test]
fn an_inset_beside_a_chart_has_its_room() {
    let mut f = figure(|ax| {
        ax.plot([0.0, 1.0], [0.0, 1.0]).unwrap();
    });
    let alone = f.places()[0];
    f.inset(0, Rect::new(1.1, 0.0, 0.4, 1.0)).unwrap();
    let boxes = f.places();
    let scene = scene(&f);
    assert!(boxes[0].w < 0.8 * alone.w, "{boxes:?}");
    assert!(boxes[1].x > boxes[0].right() && boxes[1].right() <= scene.width);
}

#[test]
fn a_shadow_falls_from_a_legend() {
    let shadow = Dropped {
        color: Some(RED.into()),
        alpha: 1.0,
        by: [3.0, -3.0],
    };
    let count = |shadow: Option<Dropped>| {
        let f = figure(|ax| {
            ax.plot([0.0, 1.0], [0.0, 1.0]).unwrap().label("a");
            let legend = ax.legend();
            legend.inside = Some((Align::Right, Align::Right));
            legend.shadow = shadow;
        });
        let scene = scene(&f);
        scene.shapes.iter().filter(|s| s.fill == Some(RED)).count()
    };
    assert_eq!((count(None), count(Some(shadow))), (0, 1));
}

#[test]
fn a_panel_moves_with_its_charts() {
    let half = |place: usize| Cell::numbered(1, 2, place).unwrap();
    let mut f = figure(|ax| {
        ax.plot([0.0, 1.0], [0.0, 1.0]).unwrap();
        ax.panel = Some(0);
    });
    let panel = Subfigure {
        cell: half(1),
        ..Subfigure::default()
    };
    f.add_panel(panel).unwrap();
    let before = f.places()[0];
    f.move_panel(0, None, half(2)).unwrap();
    let after = f.places()[0];
    assert!(before.right() < after.x);
    assert!(f.move_panel(0, Some(0), half(1)).is_err());
    assert!(f.move_panel(1, None, half(1)).is_err());
}

#[test]
fn a_whole_figure_is_drawn_by_hand() {
    let mut f = figure(|ax| {
        ax.plot([0.0, 1.0], [0.0, 1.0]).unwrap();
    });
    let straight = scene(&f);
    f.style.sketch = Some(Sketch {
        scale: 1.0,
        length: 100.0,
        randomness: 2.0,
    });
    let (one, two) = (scene(&f), scene(&f));
    assert_eq!(one, two, "the same hand each time");
    assert_ne!(one, straight);
}
