//! What is written and marked in a chart, from Rust.

use vizers::{
    Arrow, ArrowKey, Axes, BarLabels, Color, Dash, Figure, Hatch, Output, Scene, Shape, Spot,
    Style, TablePlace, Toward,
};

fn scene(style: &str, draw: impl Fn(&mut Axes)) -> Scene {
    let mut figure = Figure::subplots(1, 1);
    figure.style = Style::named(style).unwrap();
    draw(figure.ax(0));
    figure.render(&Output::default())
}

fn words(scene: &Scene) -> Vec<&str> {
    scene
        .shapes
        .iter()
        .filter_map(|s| s.text.as_deref())
        .collect()
}

fn named<'a>(scene: &'a Scene, words: &str) -> &'a Shape {
    let mut found = scene
        .shapes
        .iter()
        .filter(|s| s.text.as_deref() == Some(words));
    found
        .next()
        .unwrap_or_else(|| panic!("{words:?} is not there"))
}

#[test]
fn bars_say_their_heights_in_every_style() {
    for style in Style::NAMES {
        let scene = scene(style, |ax| {
            let bars = ax.bar(["a", "b"], [1.5, -2.0]).unwrap();
            bars.labels(BarLabels::new().format("{:.1f} кг").unwrap())
                .unwrap();
        });
        assert!(words(&scene).contains(&"1.5 кг"), "{style}");
        assert!(words(&scene).contains(&"−2.0 кг"), "{style}");
        let (up, down) = (named(&scene, "1.5 кг"), named(&scene, "−2.0 кг"));
        assert!(up.path.bounds().unwrap().y < down.path.bounds().unwrap().y);
    }
}

#[test]
fn a_label_stands_beyond_the_error_of_its_bar() {
    let top = |errors: bool| {
        let scene = scene("simple", |ax| {
            ax.bar(["a"], [1.0]).unwrap();
            ax.y.set_limits(Some(0.0), Some(2.0));
            if errors {
                ax.bar_errors(0, &[0.1], &[0.5]).unwrap();
            }
            let bars: &mut vizers::Bars = ax.artist(0).unwrap();
            bars.labels(BarLabels::new()).unwrap();
        });
        // The number on the axis is further to the left.
        let shapes = scene
            .shapes
            .iter()
            .filter(|s| s.text.as_deref() == Some("1"));
        let boxes = shapes.filter_map(|s| s.path.bounds());
        boxes.max_by(|a, b| a.x.total_cmp(&b.x)).unwrap().y
    };
    assert!(top(true) < top(false) - 20.0);
}

#[test]
fn guides_go_from_side_to_side_and_keep_out_of_the_cycle() {
    let scene = scene("simple", |ax| {
        ax.axhline(3.0)
            .color(Color::hex(0xff0000))
            .dash(Dash::Dashed)
            .label("limit");
        ax.axvspan(0.0, 1.0);
        ax.plot([0, 1, 2], [0, 1, 2]).unwrap();
    });
    let red = scene.shapes.iter().find(|s| {
        s.stroke
            .as_ref()
            .is_some_and(|s| s.color == Color::hex(0xff0000))
    });
    let red = red.unwrap();
    assert!(!red.stroke.as_ref().unwrap().dash.is_empty());
    assert!(red.path.bounds().unwrap().w > 0.8 * scene.width);
    let first = Style::simple().cycle[0].color;
    assert!(
        scene
            .shapes
            .iter()
            .any(|s| s.stroke.as_ref().is_some_and(|s| s.color == first))
    );
}

#[test]
fn a_line_without_ends_needs_two_points() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    assert!(ax.axline([1.0, 1.0], Toward::Point([1.0, 1.0])).is_err());
    assert!(ax.axline([1.0, 1.0], Toward::Slope(0.0)).is_ok());
}

#[test]
fn formulas_and_notes_are_written() {
    let scene = scene("dark", |ax| {
        ax.plot([0, 1, 2], [0, 1, 2]).unwrap();
        ax.title = r"$\frac{a}{b}$ і $x^2$".into();
        let note = ax.annotate("тут", [1.0, 1.0]);
        note.at = Some(Spot::from([0.2, 1.8]));
        note.arrow = Some(Arrow::default());
    });
    assert!(words(&scene).contains(&"тут"));
    assert!(words(&scene).iter().any(|w| w.contains(r"\frac")));
}

#[test]
fn a_table_has_its_room_under_the_chart() {
    let draw = |at| {
        scene("simple", |ax| {
            ax.plot([0, 1], [0, 1]).unwrap();
            ax.x.label = "x".into();
            let cells = vec![vec!["один".to_owned(), "два".to_owned()]];
            let table = ax.table(cells).unwrap();
            table.column_names(["а", "б"]).unwrap();
            table.at = at;
        })
    };
    let below = draw(TablePlace::Below);
    let y = |scene: &Scene, w: &str| named(scene, w).path.bounds().unwrap().y;
    assert!(y(&below, "x") < y(&below, "а") && y(&below, "а") < y(&below, "один"));
    assert!(named(&below, "один").path.bounds().unwrap().bottom() < below.height);
    let inside = draw(TablePlace::Inside(0.5, 0.5));
    assert!(y(&inside, "x") > y(&inside, "один"));
}

#[test]
fn patterns_and_keys_are_drawn() {
    let count = |hatch: bool| {
        scene("mono", |ax| {
            let bars = ax.bar(["a"], [1]).unwrap();
            if hatch {
                bars.hatch(Hatch::parse("x.").unwrap());
            }
        })
        .shapes
        .len()
    };
    assert_eq!(count(true), count(false) + 2);
    let keyed = scene("simple", |ax| {
        let arrows = ax.quiver([0, 1], [0, 1], vec![1.0, 2.0], vec![0.0, 1.0]);
        arrows.unwrap().key(ArrowKey::new(2.0, "2 м/с"));
    });
    assert!(words(&keyed).contains(&"2 м/с"));
}

#[test]
fn names_stand_nearest_to_their_own_points() {
    let places = [
        [2.36, 1.03],
        [3.96, 1.55],
        [0.67, 4.02],
        [9.18, 8.0],
        [7.65, 2.22],
        [5.37, 2.77],
        [1.73, 1.06],
        [2.14, 9.27],
        [8.29, 8.07],
        [8.0, 1.93],
        [3.1, 6.27],
        [7.32, 8.55],
    ];
    let name = |i: usize| format!("Місто {i}");
    let scene = scene("simple", |ax| {
        ax.scatter(places.map(|p| p[0]), places.map(|p| p[1]))
            .unwrap();
        for (i, place) in places.into_iter().enumerate() {
            ax.annotate(name(i), place);
        }
    });
    let markers = scene.shapes.iter().find(|s| s.at.len() == places.len());
    let markers = &markers.unwrap().at;
    for i in 0..places.len() {
        let b = named(&scene, &name(i)).path.bounds().unwrap();
        let off = |k: &usize| {
            let p = markers[*k];
            let x = (b.x - p.x).max(p.x - b.right()).max(0.0);
            x.hypot((b.y - p.y).max(p.y - b.bottom()).max(0.0))
        };
        let nearest = (0..places.len()).min_by(|a, b| off(a).total_cmp(&off(b)));
        assert_eq!(nearest, Some(i), "{}", name(i));
    }
}
