//! One of everything, to be drawn from Rust and from Python alike: `cargo run --example both directory`.
//!
//! `tests/test_both_languages.py` has the same charts in Python, and compares the files. If you add a kind of chart, add it here
//! and there.

use std::f64::consts::PI;

use vizers::{
    Affine, Align, Anchored, Animation, Arrow, Axes, Baseline, Bins, Camera, Color, Colormap,
    Course, Curves, DartSizes, Dash, Date, Easing, Edge, Every, Extremes, Figure, Globe, Lead,
    Levels, LineLabels, Link, Marker, Marking, Matrix, Norm, Output, Paint, Patch, Pie, Rail,
    Reach, Rect, Result, Rhythm, Scale, Shaded, ShapeUnit, Shapes, Share, Side, Steps, Style,
    Surround, Ticks, Track, Transform, Transition, Unit, Warp, Words, Writing,
};

type Chart = fn() -> Result<Figure>;

/// A page with one chart.
fn one(draw: impl Fn(&mut Axes) -> Result<()>) -> Result<Figure> {
    let mut figure = Figure::subplots(1, 1);
    draw(figure.ax(0))?;
    Ok(figure)
}

fn range(from: f64, to: f64, n: usize) -> Vec<f64> {
    let step = (to - from) / (n - 1) as f64;
    (0..n).map(|i| from + step * i as f64).collect()
}

/// Numbers that look like chance and are the same in every language.
fn chance(n: usize, seed: f64) -> Vec<f64> {
    (0..n)
        .map(|i| ((i as f64 * 12.0 + seed) * 7.0) % 31.0 / 31.0)
        .collect()
}

const CHARTS: &[(&str, Chart)] = &[
    ("scales", || {
        let mut figure = Figure::subplots(2, 2);
        let x = range(1.0, 1000.0, 40);
        let square: Vec<f64> = x.iter().map(|v| v * v).collect();
        figure.ax(0).log_log();
        figure.ax(0).plot(&x, &square)?;
        let ax = figure.ax(1);
        ax.plot(range(-500.0, 500.0, 40), &x)?;
        ax.x.scale(Scale::sym_log(10.0));
        ax.y.margin = Some(0.1);
        let ax = figure.ax(2);
        ax.bar(["a", "b", "c"], [0.02, 3.0, 400.0])?;
        ax.y.log();
        let ax = figure.ax(3);
        ax.plot(&x, &x)?;
        ax.y.scale(Scale::custom(f64::sqrt, |v| v * v));
        ax.x.ticks(Ticks::Every {
            step: 250.0,
            from: 0.0,
        });
        ax.x.minor = Ticks::Parts(0);
        ax.x.writing(Writing::engineering("Hz"));
        Ok(figure)
    }),
    ("dates", || {
        let mut figure = Figure::subplots(1, 2);
        let days: Vec<Date> = (0..90)
            .map(|i| Date::from_days(20_454.0 + f64::from(i)))
            .collect();
        figure.ax(0).plot(&days, range(0.0, 1.0, 90))?;
        let months = (1..=5).map(|m| Date::new(2026, m, 1));
        let months: Vec<Date> = months.collect::<Result<_>>()?;
        let ax = figure.ax(1);
        ax.bar(&months, [3, 5, 4, 6, 8])?;
        ax.x.words(Words::ukrainian())
            .ticks(Ticks::Dates(Rhythm::new(Unit::Month, 1)))
            .writing(Writing::Date("%b %y".into()));
        Ok(figure)
    }),
    ("second axes", || {
        let mut figure = Figure::subplots(1, 2);
        let ax = figure.ax(0);
        ax.bar([1, 2, 3], [4, 6, 5])?.label("сума");
        ax.legend();
        let twin = figure.twin_x(0)?;
        let ax = figure.ax(twin);
        ax.plot([1, 2, 3], [100, 300, 200])?.label("штук");
        ax.set_ylabel("штук");
        ax.legend();
        figure.ax(1).plot([0, 10], [0, 30])?;
        let second = figure.second_y(1, Warp::new(|c| c * 1.8 + 32.0, |f| (f - 32.0) / 1.8))?;
        figure.axes[second].set_ylabel("°F");
        Ok(figure)
    }),
    ("around", || {
        one(|ax| {
            ax.polar().compass();
            let turn = range(0.0, 6.0, 30);
            let far: Vec<f64> = turn.iter().map(|t| 1.0 + t).collect();
            ax.plot(&turn, &far)?;
            ax.bar([0.5, 1.5, 2.5], [2, 4, 3])?;
            ax.set_ylim(None, 8.0);
            Ok(())
        })
    }),
    ("lines", || {
        one(|ax| {
            ax.plot([1, 2, 3, 4], [12, 18, 27, 64])?.label("Дохід");
            ax.plot([1, 2, 3, 4], [20, 24, 29, 41])?
                .label("Витрати")
                .format("s--")?;
            ax.plot([1, 2, 3, 4], [5, 9, 7, 12])?
                .color(Color::parse("tab:green")?)
                .dash(Dash::Dotted)
                .width(3.0);
            // The green line took no colour from the cycle.
            ax.plot([1, 2, 3, 4], [50, 42, 31, 30])?.alpha(0.5);
            ax.set_title("Дохід обігнав витрати")
                .set_xlabel("Квартал")
                .set_ylabel("Тисяч гривень")
                .set_xticks([1.0, 2.0, 3.0, 4.0]);
            ax.set_xticklabels(["I", "II", "III", "IV"])?;
            ax.legend();
            Ok(())
        })
    }),
    ("points", || {
        one(|ax| {
            let (x, y) = (chance(30, 1.0), chance(30, 5.0));
            ax.scatter(&x, &y)?
                .sizes(x.iter().map(|v| (20.0 + 100.0 * v).sqrt()).collect())?
                .marker(Marker::Square)
                .label("a");
            ax.scatter([0.1, 0.5], [0.9, 0.5])?
                .colors(vec![Paint::parse("r")?, Paint::parse("C4")?])?;
            ax.set_xlim(0.0, 1.0)
                .set_ylim(None, 1.2)
                .invert_yaxis()
                .grid(true);
            ax.legend_at("lower left")?;
            Ok(())
        })
    }),
    ("shapes", || {
        one(|ax| {
            let red = Color::parse("crimson")?;
            ax.set_aspect(1.0);
            ax.add_patch(Patch::rectangle([0.0, 0.0], 3.0, 1.5).turned(20.0, [0.0, 0.0]))
                .label("a");
            ax.add_patch(Patch::circle([5.0, 1.0], 1.0))
                .color(Color::parse("gold")?)
                .edge(Color::hex(0), 2.0);
            ax.add_patch(Patch::wedge([2.0, 4.0], 1.2, 30.0, 300.0, 0.5))
                .color(red)
                .alpha(0.8);
            ax.add_patch(Patch::arc([6.0, 4.0], 2.0, 1.0, 0.0, 200.0))
                .edge(red, 2.0)
                .dash(Dash::Dashed);
            // What is cut off at the limits.
            ax.add_patch(Patch::polygon([[6.0, 2.0], [9.0, 2.5], [8.0, 3.0]]))
                .alpha(0.5);
            ax.set_xbound(-1.0, 8.0);
            ax.legend();
            Ok(())
        })
    }),
    ("outlines", || {
        let mut figure = Figure::subplots(1, 2);
        let ax = figure.ax(0);
        let (red, gold) = (Color::parse("crimson")?, Color::parse("gold")?);
        ax.set_xlim(0.0, 1.0);
        ax.set_ylim(0.0, 1.0);
        ax.add_patch(Patch::ring([0.25, 0.75], [0.2, 0.1], 0.05).turned(30.0, [0.25, 0.75]));
        let sizes = DartSizes {
            shaft: 0.05,
            head: 0.15,
            long: 0.1,
            head_inside: true,
            ..DartSizes::default()
        };
        ax.add_patch(Patch::dart([0.1, 0.2], [0.5, 0.2], sizes))
            .color(gold);
        let bow = Arrow {
            gaps: [0.0; 2],
            color: Some(red.into()),
            ..Arrow::parse("-|>", "arc3,rad=0.3", 20.0)?
        };
        ax.add_link(Link::between([0.1, 0.9], [0.9, 0.5]))
            .arrow(bow);
        let around = Surround::parse("round4,pad=0.1")?;
        let outline = around.outline(Rect::new(0.6, 0.7, 0.2, 0.1), 1.0, false);
        ax.add_patch(Patch::new(outline)).color(red).id("box");
        let ax = figure.ax(1);
        ax.see_through = true;
        let triangle = Patch::regular([0.0; 2], 3, 1.0).outline;
        let shapes = ax.add_shapes(Shapes::new(vec![triangle]));
        let size = |area: f64| {
            let r = (area / PI).sqrt();
            Affine([r, 0.0, 0.0, r, 0.0, 0.0])
        };
        shapes.turns = vec![size(400.0), size(900.0)];
        shapes.unit = Some(ShapeUnit::Points);
        shapes
            .places(vec![[1.0, 1.0], [2.0, 3.0], [3.0, 2.0]])
            .color(red)
            .edge(Color::hex(0), 1.0);
        ax.set_xlim(0.0, 4.0);
        ax.set_ylim(0.0, 4.0);
        Ok(figure)
    }),
    ("markers", || {
        one(|ax| {
            let x = range(0.0, 10.0, 41);
            let y = |k: f64| x.iter().map(|v| v * k % 3.0).collect::<Vec<f64>>();
            ax.set_cycle([Color::hex(0x264653), Color::hex(0xe76f51)]);
            ax.plot(&x, y(0.5))?
                .marker(Marker::Circle)
                .every(5)
                .marker_face(Color::parse("white")?)
                .marker_edge(Color::hex(0x264653), 1.5);
            ax.plot(&x, y(0.25))?
                .format("s--")?
                .every(Every::At(vec![0, 7, 30]));
            let gone = ax.artists.len();
            ax.plot([0, 10], [0, 100])?;
            ax.remove(gone);
            ax.grid_over = true;
            ax.grid(true);
            Ok(())
        })
    }),
    ("bars", || {
        let mut figure = Figure::subplots(1, 2);
        let ax = figure.ax(0);
        ax.bar(["Київ", "Львів", "Одеса"], [21, 29, 37])?
            .label("2025");
        ax.bar(["Київ", "Львів", "Одеса"], [5, 4, 8])?
            .bottom(vec![21.0, 29.0, 37.0])?
            .label("2026");
        ax.legend();
        let ax = figure.ax(1);
        ax.barh(["a", "b", "c"], [3, 1, 2])?
            .width(0.8)
            .edge(Color::parse("k")?, 1.0);
        ax.x.rotation = Some(45.0);
        figure.suptitle("Міста");
        Ok(figure)
    }),
    ("histograms", || {
        one(|ax| {
            let data: Vec<f64> = chance(200, 3.0).iter().map(|v| v * v).collect();
            ax.hist(&data, Bins::Count(12))?.1.label("усі").alpha(0.7);
            ax.hist_in(&data, &Bins::Count(5), Some((0.2, 0.8)), false)?;
            Ok(())
        })
    }),
    ("shared axes", || {
        let mut figure = Figure::subplots(2, 2);
        figure.size = (8.0, 6.0);
        figure.sharex(Share::Columns).sharey(Share::All);
        for i in 0..4 {
            figure.ax(i).plot([0, i + 1], [0, 2 * i + 1])?;
        }
        Ok(figure)
    }),
    ("places", || {
        let mut figure = Figure::new();
        figure.add_subplot(2, 2, 1..=2)?.plot([0, 1], [0, 1])?;
        figure.add_subplot(2, 2, 3)?.plot([0, 1], [1, 0])?;
        figure
            .add_subplot(2, 2, 4)?
            .set_axis_off()
            .set_title("Порожньо");
        Ok(figure)
    }),
    ("groups", || {
        let mut figure = Figure::subplots(1, 3);
        figure.size = (12.0, 4.0);
        let groups = || (0..3).map(|i| chance(40, f64::from(i))).collect::<Vec<_>>();
        let boxes = figure.ax(0).boxplot(groups())?;
        boxes.names(["a", "b", "c"])?;
        (boxes.notch, boxes.mean) = (true, true);
        figure.ax(1).violinplot(groups())?;
        // Names can come later.
        figure.ax(1).set_xticklabels(["x", "y", "z"])?;
        figure
            .ax(2)
            .violinplot(groups())?
            .sideways()
            .side(Side::High)
            .at(vec![2.0, 4.0, 6.0])?;
        Ok(figure)
    }),
    ("bands", || {
        let mut figure = Figure::subplots(2, 2);
        let x = range(0.0, 6.0, 13);
        let y: Vec<f64> = x.iter().map(|v| v.sin()).collect();
        let shift = |d: f64| y.iter().map(|v| v + d).collect::<Vec<_>>();
        let ax = figure.ax(0);
        ax.plot(&x, &y)?;
        ax.fill_between(&x, shift(-0.3), shift(0.3))?;
        ax.fill_between(&x, -2, shift(-1.0))?
            .color(Color::parse("grey")?);
        figure
            .ax(1)
            .stackplot(&x, &[chance(13, 1.0), chance(13, 2.0)], Baseline::Sym)?;
        let errors = figure.ax(2).errorbar(&x, &y)?;
        errors.y_errors(&[0.2], &[0.4])?.cap(3.0);
        errors.line.format("o")?;
        figure.ax(3).plot(&x, &y)?.steps(Steps::After);
        figure.ax(3).stem(&x, &y)?.bottom(-1.0);
        Ok(figure)
    }),
    ("pie", || {
        one(|ax| {
            let pie = Pie::new([38.0, 27.0, 19.0, 3.0])
                .names(["Chrome", "Safari", "Edge", "Opera"])
                .percents(0)
                .hole(0.5);
            ax.pie(pie)?;
            Ok(())
        })
    }),
    ("matrix", || {
        let mut figure = Figure::subplots(1, 3);
        figure.size = (13.0, 4.0);
        let m = || Matrix::from_fn(5, 6, |r, c| ((r * 5 + c * 3) % 11) as f64 - 5.0);
        let heat = figure.ax(0).imshow(m())?;
        heat.set_norm(Norm::centered(0.0))?;
        heat.values = Some(true);
        heat.colorbar().label = "Відхилення".into();
        let edges: Vec<f64> = (0..7).map(|i| f64::from(i * i)).collect();
        let mesh = figure.ax(1).pcolormesh(&edges, &edges[..6], m())?;
        mesh.shades_mut().map = Some(Colormap::named("magma_r")?);
        mesh.set_norm(Norm::power(0.5).between(-5.0, None))?;
        let red = Color::parse("red")?;
        let stops = [
            (0.0, Color::parse("w")?),
            (0.2, red),
            (1.0, Color::parse("k")?),
        ];
        let shown = figure.ax(2).imshow(m())?;
        shown.shades_mut().map = Some(Colormap::through("own", &stops, 64)?);
        shown.colorbar();
        Ok(figure)
    }),
    ("fields", || {
        let mut figure = Figure::subplots(1, 3);
        figure.size = (13.0, 4.0);
        let (x, y) = (range(-2.0, 2.0, 30), range(-1.0, 1.0, 20));
        let z = Matrix::from_fn(20, 30, |r, c| x[c] * x[c] - y[r] * y[r]);
        let lines = figure.ax(0).contour(&x, &y, z.clone())?;
        lines.set_levels(Levels::At(vec![-0.5, 0.5, 1.5, 2.5]))?;
        lines.labels = Some(LineLabels::default());
        figure.ax(1).contourf(&x, &y, z)?.colorbar();
        let at = range(-1.0, 1.0, 5);
        let u = Matrix::from_fn(5, 5, |r, _| -at[r]);
        let v = Matrix::from_fn(5, 5, |_, c| at[c]);
        figure
            .ax(2)
            .quiver_grid(&at, &at, u, v)?
            .color(Paint::parse("C2")?);
        Ok(figure)
    }),
    ("space", || {
        one(|ax| {
            let t = range(0.0, 4.0 * PI, 60);
            let x: Vec<f64> = t.iter().map(|t| t.cos()).collect();
            let y: Vec<f64> = t.iter().map(|t| t.sin()).collect();
            ax.plot3(&x, &y, &t)?.label("шлях");
            ax.scatter3(&x[..10], &y[..10], 0)?.label("тінь");
            ax.bar3d(0, 0, 0, [vec![0.5], vec![0.5], vec![6.0]])?;
            ax.view_init(20.0, 45.0)?.set_box_aspect([1.0, 1.0, 1.0])?;
            ax.set_zlabel("час").set_zlim(0.0, 13.0);
            ax.legend();
            Ok(())
        })
    }),
    ("surfaces", || {
        let mut figure = Figure::new();
        let at = range(-2.0, 2.0, 21);
        let z: Vec<f64> = at
            .iter()
            .flat_map(|y| at.iter().map(move |x| (x * y).sin()))
            .collect();
        let ax = figure.add_subplot(1, 2, 1)?;
        ax.plot_surface(&at, &at, &z, 21)?
            .map(Colormap::named("viridis")?);
        ax.camera().distance = f64::INFINITY;
        let ax = figure.add_subplot(1, 2, 2)?;
        ax.plot_wireframe(&at, &at, &z, 21)?.at_most(10, 5);
        figure.set_equal_box(1)?;
        Ok(figure)
    }),
    ("maps and curves", || {
        let mut figure = Figure::subplots(1, 2);
        let ax = figure.ax(0);
        ax.globe(Globe::Mollweide);
        ax.plot(range(-2.0, 2.0, 5), [0.2, 0.9, 0.0, -0.9, 0.4])?
            .label("шлях");
        let degrees = Transform::from(Affine::SAME.scale(PI / 180.0, 1.0));
        let mut curves = Curves::new(degrees.then(Transform::polar()));
        curves.extremes = Extremes::Seen {
            places: [20, 20],
            cycles: [Some(360.0), None],
            bounds: [(f64::NEG_INFINITY, f64::INFINITY), (0.0, f64::INFINITY)],
        };
        curves.steps = [Marking::degrees(12), Marking::round(5)];
        let ax = figure.ax(1);
        ax.set_curves(curves);
        ax.aspect = Some(1.0);
        ax.x.limits = (Some(-5.0), Some(12.0));
        ax.y.limits = (Some(-5.0), Some(10.0));
        let around = Course::Curve {
            fixed: 1,
            value: 6.0,
            ends: (f64::NEG_INFINITY, f64::INFINITY),
        };
        let mut rail = Rail::new(around, Lead::Below);
        rail.label = Some("r = 6".into());
        ax.rails.get_or_insert_default().push(rail);
        Ok(figure)
    }),
    ("charts beside charts", || {
        let mut figure = Figure::subplots(1, 1);
        let ax = figure.ax(0);
        let (x, y) = (chance(30, 1.0), chance(30, 2.0));
        ax.scatter(&x, &y)?;
        ax.aspect = Some(1.0);
        let above = figure.beside(0, Edge::Above, Track::Inches(0.6), Some(Track::Inches(0.1)))?;
        above.hist(&x, Bins::Count(10))?;
        let right = figure.beside(0, Edge::Right, Track::Inches(0.6), Some(Track::Inches(0.1)))?;
        right.plot(&y, &x)?;
        let size = [Reach::Part(0.3), Reach::Inches(0.5)];
        figure.anchored(Anchored::new(0, size, (Align::Right, Align::Left)))?;
        Ok(figure)
    }),
];

fn main() -> Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    for (name, chart) in CHARTS {
        let figure = chart()?;
        figure.save(format!("{out}/{name}.svg"))?;
        for style in Style::NAMES {
            let output = Output::new().style(Style::named(style)?).dpi(60.0).paper();
            figure.save_as(format!("{out}/{name}-{style}.png"), &output)?;
        }
    }

    // Moving ones: bars on their way to another year, and a camera that turns.
    let year = |sales: [i32; 3]| {
        let mut figure = one(|ax| ax.bar(["a", "b", "c"], sales).map(|_| ()))?;
        figure.dpi = 40.0;
        Ok::<_, vizers::Error>(figure)
    };
    let mut transition = Transition::new(vec![year([1, 2, 3])?, year([3, 1, 2])?]);
    (transition.seconds, transition.hold) = (0.4, 0.2);
    transition.easing = Easing::named("linear")?;
    transition.save(format!("{out}/transition.gif"))?;
    transition.save(format!("{out}/transition.mp4"))?;

    let mut figure = one(|ax| ax.plot3([0, 1, 2], [0, 1, 0], [0, 1, 2]).map(|_| ()))?;
    figure.dpi = 40.0;
    Animation::new(figure, 5, 10.0, |figure, frame| {
        *figure.ax(0).camera() = Camera {
            azimuth: 20.0 * frame.index as f64,
            ..Camera::default()
        };
        Ok(())
    })?
    .save(format!("{out}/turn.png"))
}
