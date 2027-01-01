//! Statistical charts, from data to shapes.

use vizers::{
    Area, Axes, Baseline, Boxes, Dash, Figure, Marker, Path, Pie, Rect, Scene, Shape, Side, Steps,
    Style, Ticks, Violins, Whiskers,
};

fn figure(draw: impl Fn(&mut Axes)) -> Figure {
    let mut figure = Figure::subplots(1, 1);
    draw(figure.ax(0));
    figure
}

fn words(scene: &Scene) -> Vec<&str> {
    let shapes = scene.shapes.iter();
    shapes.filter_map(|s| s.text.as_deref()).collect()
}

/// The box around a shape, with half of its stroke.
fn bounds(shape: &Shape) -> Rect {
    let b = shape.path.bounds().unwrap();
    let half = shape.stroke.as_ref().map_or(0.0, |s| s.width / 2.0);
    let (x, y) = (shape.at.iter().map(|p| p.x), shape.at.iter().map(|p| p.y));
    let ends = |v: &mut dyn Iterator<Item = f64>| {
        v.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let ((x0, x1), (y0, y1)) = (ends(&mut { x }), ends(&mut { y }));
    Rect::new(
        x0 + b.x - half,
        y0 + b.y - half,
        x1 - x0 + b.w + 2.0 * half,
        y1 - y0 + b.h + 2.0 * half,
    )
}

fn groups() -> Vec<Vec<f64>> {
    vec![
        vec![1.0, 2.0, 2.5, 3.0, 4.0, 9.0],
        vec![f64::NAN, 5.0, 5.0, 5.0],
        vec![],
        vec![-4.0],
        (0..50).map(|i| f64::from(i * i % 17)).collect(),
    ]
}

const MANY: [&str; 9] = [
    "Комп'ютерні науки",
    "ШІ",
    "Право",
    "Дуже довга назва освітньої програми",
    "Е",
    "Є",
    "Ж",
    "З",
    "И",
];

fn cases() -> Vec<Figure> {
    let x = [0.0, 1.0, 2.0, 3.0];
    vec![
        figure(|ax| {
            let b = ax.boxplot(groups()).unwrap();
            (b.notch, b.caps, b.mean) = (true, true, true);
        }),
        figure(|ax| {
            let b = ax.boxplot(groups()).unwrap().sideways();
            b.filled = false;
            let names = MANY[..5].iter().map(|n| (*n).into()).collect();
            ax.y.ticks = Ticks::Named(vec![1.0, 2.0, 3.0, 4.0, 5.0], names);
        }),
        figure(|ax| {
            let v = ax.violinplot(groups()).unwrap();
            (v.mean, v.ends) = (true, true);
            v.quantiles(vec![vec![0.1, 0.9]; 5]).unwrap();
        }),
        figure(|ax| {
            ax.violinplot(groups()).unwrap().sideways().side(Side::High);
        }),
        figure(|ax| {
            let e = ax.errorbar(x, [1.0, 5.0, f64::NAN, 2.0]).unwrap();
            e.y_errors(&[0.5, 1.0, 1.0, f64::NAN], &[3.0]).unwrap();
            e.x_errors(&[0.5], &[0.5])
                .unwrap()
                .cap(4.0)
                .label("похибки");
            e.line.marker(Marker::Circle).dash(Dash::None);
            ax.legend();
        }),
        figure(|ax| {
            ax.fill_between(x, [0.0; 4], [1.0, f64::NAN, 3.0, 2.0])
                .unwrap();
            ax.fill_betweenx(x, [0.0; 4], [1.0, 2.0, 3.0, 2.0]).unwrap();
        }),
        figure(|ax| {
            let layers = [
                vec![1.0, 2.0, 3.0, 4.0],
                vec![0.0; 4],
                vec![4.0, 1.0, 1.0, 5.0],
            ];
            for (area, name) in ax
                .stackplot(x, &layers, Baseline::WeightedWiggle)
                .unwrap()
                .into_iter()
                .zip(MANY)
            {
                area.label(name);
            }
            ax.legend();
        }),
        figure(|ax| {
            let values = [30.0, 20.0, 2.0, 1.0, 1.0, 0.0, 1.0, 2.0, 40.0];
            ax.pie(Pie::new(values).names(MANY).percents(1)).unwrap();
            ax.title = "Частки".into();
        }),
        figure(|ax| {
            let pie = Pie {
                apart: vec![0.2],
                start: 0.0,
                clockwise: false,
                ..Pie::new([1.0, 2.0])
            };
            ax.pie(pie.names([MANY[3], MANY[3]]).hole(0.6).percents(0))
                .unwrap();
            ax.legend();
        }),
        figure(|ax| {
            ax.barh(MANY, [1, 2, 3, 4, 5, 6, 7, 8, 123_456]).unwrap();
        }),
        figure(|ax| {
            ax.barh(["a", "b"], [-3.0, 4.0]).unwrap();
        }),
        figure(|ax| {
            ax.plot(x, [3.0, 1.0, 2.0, 5.0])
                .unwrap()
                .steps(Steps::Middle)
                .marker(Marker::Square);
        }),
        figure(|ax| {
            ax.stem(x, [3.0, -1.0, f64::NAN, 5.0])
                .unwrap()
                .label("відліки");
            ax.stem(x, [3.0, -1.0, 0.0, 5.0])
                .unwrap()
                .bottom(1.0)
                .sideways = true;
            ax.legend();
        }),
        // Nothing at all.
        figure(|ax| {
            ax.boxplot(vec![]).unwrap();
            ax.violinplot(vec![vec![]]).unwrap();
            ax.stackplot([0.0; 0], &[], Baseline::Zero).unwrap();
            ax.stem([0.0; 0], [0.0; 0]).unwrap();
            ax.fill_between([0.0; 0], [0.0; 0], [0.0; 0]).unwrap();
            ax.errorbar([0.0; 0], [0.0; 0])
                .unwrap()
                .y_errors(&[1.0], &[1.0])
                .unwrap();
        }),
    ]
}

#[test]
fn nothing_is_cut_off_in_any_style() {
    for (i, figure) in cases().iter().enumerate() {
        for name in Style::NAMES {
            let scene = figure.scene_in(&Style::named(name).unwrap());
            for shape in scene.shapes.iter().filter(|s| !s.path.is_empty()) {
                let b = bounds(shape);
                let sound = [b.x, b.y, b.w, b.h].iter().all(|v| v.is_finite());
                let inside = b.x >= 0.0
                    && b.y >= 0.0
                    && b.right() <= scene.width
                    && b.bottom() <= scene.height;
                assert!(
                    sound && inside,
                    "case {i} in {name}: {:?} at {b:?}",
                    shape.text
                );
            }
        }
    }
}

#[test]
fn words_beside_a_pie_do_not_touch() {
    let figure = &cases()[7];
    let scene = figure.scene();
    let placed: Vec<Rect> = scene
        .shapes
        .iter()
        .filter(|s| s.text.is_some())
        .map(bounds)
        .collect();
    for (i, a) in placed.iter().enumerate() {
        for b in &placed[i + 1..] {
            let apart =
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
            assert!(apart, "{a:?} and {b:?}");
        }
    }
    // Shares that fit are on the wedges, and the others go with the name. A wedge of nothing has no words.
    let words = words(&scene);
    assert!(
        words.contains(&"30.9%") && words.contains(&"Право, 2.1%"),
        "{words:?}"
    );
    assert!(!words.iter().any(|w| w.starts_with('Є')), "{words:?}");
}

#[test]
fn a_pie_is_round_and_has_a_legend() {
    let mut figure = figure(|ax| {
        let wedges = ax
            .pie(Pie::new([1.0, 1.0, 2.0]).names(["a", "b", "c"]))
            .unwrap();
        assert_eq!(wedges, 0..3);
    });
    let area = |figure: &Figure| {
        let scene = figure.scene();
        let fills = scene
            .shapes
            .iter()
            .filter(|s| s.fill.is_some() && s.text.is_none());
        fills
            .map(bounds)
            .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |r, b| {
                (
                    r.0.min(b.x),
                    r.1.max(b.right()),
                    r.2.min(b.y),
                    r.3.max(b.bottom()),
                )
            })
    };
    let (x0, x1, y0, y1) = area(&figure);
    // A third control point of a quarter circle is on it, so the box is that of the circle.
    assert!(((x1 - x0) - (y1 - y0)).abs() < 0.5, "{x0} {x1} {y0} {y1}");
    figure.ax(0).legend();
    let scene = figure.scene();
    assert_eq!(words(&scene).iter().filter(|w| **w == "a").count(), 2);
}

#[test]
fn bars_that_lie_have_their_names_at_the_side() {
    let mut figure = figure(|ax| {
        ax.barh(["Київ", "Львів"], [3.0, 4.5]).unwrap();
    });
    assert_eq!(figure.ends()[0][..2], [(0.0, 4.725), (-0.5, 1.5)]);
    let scene = figure.scene();
    let bars: Vec<Rect> = scene
        .shapes
        .iter()
        .filter(|s| s.fill.is_some() && s.text.is_none())
        .map(bounds)
        .collect();
    assert!(
        (bars[1].w / bars[0].w - 1.5).abs() < 1e-9
            && bars[1].y < bars[0].y
            && bars[0].x == bars[1].x
    );
    // Lines of the grid and of the axis go up.
    let upright = |p: &Path| p.bounds().is_some_and(|b| b.h > 0.0);
    assert!(
        scene
            .shapes
            .iter()
            .filter(|s| s.stroke.is_some())
            .all(|s| upright(&s.path))
    );
    // The style with values writes them in place of the numbers under the chart, unless one points to the names.
    figure.style = Style::minimal();
    let mut found = figure
        .scene()
        .shapes
        .iter()
        .filter_map(|s| s.text.clone())
        .collect::<Vec<_>>();
    found.sort();
    assert_eq!(found, ["3", "4.5", "Київ", "Львів"]);
    figure.ax(0).barh(["Київ"], [-1.0]).unwrap();
    assert!(words(&figure.scene()).contains(&"0"));
}

#[test]
fn bands_go_with_their_lines() {
    let figure = figure(|ax| {
        for i in 0..2 {
            ax.plot([0, 1], [i, i]).unwrap();
            ax.fill_between([0, 1], [i, i], [i + 1, i + 1]).unwrap();
        }
    });
    let series: Vec<usize> = figure.axes[0]
        .artists
        .iter()
        .map(|a| a.common().series)
        .collect();
    assert_eq!(series, [0, 0, 1, 1]);
    assert!(
        figure.axes[0].artists[1]
            .get::<Area>()
            .unwrap()
            .common
            .alpha
            < 1.0
    );
}

#[test]
fn a_layer_is_parted_from_the_one_under_it() {
    let figure = figure(|ax| {
        ax.stackplot([0, 1], &[vec![1.0, 1.0], vec![2.0, 2.0]], Baseline::Zero)
            .unwrap();
    });
    let scene = figure.scene();
    let paper = scene.shapes.iter().filter(|s| {
        s.stroke
            .as_ref()
            .is_some_and(|l| l.color == Style::simple().paper)
    });
    let lines: Vec<Rect> = paper.map(|s| s.path.bounds().unwrap()).collect();
    let layer = scene
        .shapes
        .iter()
        .filter(|s| s.fill.is_some() && s.text.is_none())
        .map(bounds)
        .next()
        .unwrap();
    // One flat line along the top of the lower layer.
    assert_eq!(lines.len(), 1);
    assert!(lines[0].h < 1e-9 && (lines[0].y - layer.y).abs() < 1e-9 && lines[0].w == layer.w);
}

#[test]
fn whiskers_can_be_asked_for_again() {
    let mut ax = Axes::default();
    let b: &mut Boxes = ax.boxplot(groups()).unwrap();
    assert_eq!(b.stats()[0].as_ref().unwrap().outliers, [9.0]);
    b.whiskers(Whiskers::Percentiles(0.0, 100.0)).unwrap();
    assert!(b.stats()[0].as_ref().unwrap().outliers.is_empty());
    assert!(b.stats()[2].is_none());
    assert!(b.at(vec![1.0]).is_err() && b.widths(vec![1.0, 2.0]).is_err());
    let v: &mut Violins = ax.violinplot(groups()).unwrap();
    assert!(v.points(1).is_err() && v.quantiles(vec![]).is_err());
}

#[test]
fn wrong_arguments() {
    let mut ax = Axes::default();
    assert!(ax.pie(Pie::new([-1.0])).is_err() && ax.pie(Pie::new([])).is_err());
    assert!(ax.pie(Pie::new([1.0, 2.0]).names(["a"])).is_err());
    assert!(ax.pie(Pie::new([1.0]).hole(1.0)).is_err());
    assert!(ax.fill_between([1, 2], [1, 2, 3], [1, 2]).is_err());
    assert!(ax.fill_between([1, 2], 0, [1, 2]).is_ok());
    ax.clear();
    assert!(ax.stackplot([1, 2], &[vec![1.0]], Baseline::Zero).is_err());
    assert!(
        ax.errorbar([1, 2], [1, 2])
            .unwrap()
            .y_errors(&[1.0, 2.0, 3.0], &[1.0])
            .is_err()
    );
    // A pie that was refused leaves the axes as they were.
    assert!(!ax.hide_axes && ax.aspect.is_none());
}
