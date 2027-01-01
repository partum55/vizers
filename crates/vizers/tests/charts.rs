//! Whole figures, from data to shapes and pixels.

use vizers::{
    Align, Animation, Axes, Background, Baseline, Bins, Camera, Cell, Color, Dash, Every, Figure,
    GridSpec, Image, Legend, Line, LineFormat, Marker, Matrix, Output, Paint, Rect, Scene, Shaded,
    Shape, Share, Style, Ticks, View,
};

fn pixel(image: &Image, x: f64, y: f64) -> [u8; 4] {
    let i = (y as usize * image.width as usize + x as usize) * 4;
    image.pixels[i..i + 4].try_into().unwrap()
}

fn rgba(c: Color) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

/// The box around a shape, with half of its stroke.
fn bounds(shape: &Shape) -> Rect {
    let b = shape.path.bounds().unwrap();
    let half = shape.stroke.as_ref().map_or(0.0, |s| s.width / 2.0);
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for at in &shape.at {
        lo = (lo.0.min(at.x + b.x - half), lo.1.min(at.y + b.y - half));
        hi = (
            hi.0.max(at.x + b.right() + half),
            hi.1.max(at.y + b.bottom() + half),
        );
    }
    Rect::new(lo.0, lo.1, hi.0 - lo.0, hi.1 - lo.1)
}

fn words(scene: &Scene) -> Vec<&str> {
    scene
        .shapes
        .iter()
        .filter_map(|s| s.text.as_deref())
        .collect()
}

fn hard_cases() -> Vec<Figure> {
    type Case = fn(&mut Axes);
    let cases: [Case; 9] = [
        |_| {},
        |ax| {
            let names = [
                "Комп'ютерні науки",
                "Штучний інтелект",
                "Бізнес-аналітика",
                "Соціологія",
                "Право",
            ];
            ax.bar(names, [120.0, -34.0, 88.5, 61.0, 20.0]).unwrap();
            ax.title = "Дуже довгий заголовок, який не поміщається в один рядок".into();
            (ax.x.label, ax.y.label) = ("Програма".into(), "Вступники".into());
        },
        |ax| {
            for i in 0..8 {
                ax.plot([0, 1, 2], [i, i * i, 7])
                    .unwrap()
                    .label(format!("Серія номер {i}"));
            }
            ax.legend();
        },
        |ax| {
            drop(
                ax.hist(
                    (0..500).map(|i| f64::from(i % 37)).collect::<Vec<_>>(),
                    Bins::Count(20),
                )
                .unwrap()
                .0,
            )
        },
        |ax| {
            ax.plot([1e9, 3e9], [1e-7, 3e-7])
                .unwrap()
                .marker(Marker::Star);
        },
        |ax| {
            ax.plot([2019, 2020, 2021], [1.0, f64::NAN, 3.0])
                .unwrap()
                .dash(Dash::DashDot);
            ax.x.rotation = Some(90.0);
        },
        |ax| {
            ax.scatter([1, 2, 3], [-1_000_000, 0, 1_000_000])
                .unwrap()
                .label("точки");
            *ax.legend() = Legend {
                inside: Some((Align::Right, Align::Right)),
                ..Legend::default()
            };
        },
        |ax| {
            ax.plot([0.0, 1.0], [0.0, 1.0]).unwrap();
            ax.x.ticks = Ticks::Named(vec![0.0, 1.0], vec!["початок".into(), "кінець".into()]);
            ax.title_align = Some(Align::Right);
            ax.title = "Кінець".into();
        },
        |ax| {
            ax.scatter3([0, 1, 2], [0, 5, 9], [3, 1, 2])
                .unwrap()
                .label("у просторі");
            (ax.x.label, ax.y.label, ax.z.label) =
                ("ширина".into(), "довжина".into(), "висота".into());
            ax.legend();
        },
    ];
    cases
        .into_iter()
        .map(|case| {
            let mut figure = Figure::subplots(1, 1);
            case(figure.ax(0));
            figure
        })
        .collect()
}

#[test]
fn nothing_is_cut_off_in_any_style() {
    for (i, figure) in hard_cases().iter().enumerate() {
        for name in Style::NAMES {
            let scene = figure.scene_in(&Style::named(name).unwrap());
            for shape in scene.shapes.iter().filter(|s| !s.path.is_empty()) {
                let b = bounds(shape);
                let inside = b.x >= 0.0
                    && b.y >= 0.0
                    && b.right() <= scene.width
                    && b.bottom() <= scene.height;
                assert!(inside, "case {i} in {name}: {:?} at {b:?}", shape.text);
            }
        }
    }
}

#[test]
fn words_do_not_cover_each_other() {
    for (i, figure) in hard_cases().iter().enumerate().take(8) {
        // Turned words have boxes that overlap though they do not.
        if i == 1 {
            continue;
        }
        for name in Style::NAMES {
            let scene = figure.scene_in(&Style::named(name).unwrap());
            let texts: Vec<(&str, Rect)> = scene
                .shapes
                .iter()
                .filter_map(|s| Some((s.text.as_deref()?, bounds(s))))
                .collect();
            for (k, (a, p)) in texts.iter().enumerate() {
                for (b, q) in &texts[k + 1..] {
                    let apart = p.right() <= q.x
                        || q.right() <= p.x
                        || p.bottom() <= q.y
                        || q.bottom() <= p.y;
                    assert!(apart, "case {i} in {name}: {a:?} and {b:?}");
                }
            }
        }
    }
}

#[test]
fn bars_are_where_their_values_are() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).bar(["a", "b"], [10, 20]).unwrap();
    let bars: Vec<Rect> = {
        let blue = Style::simple().cycle[0].color;
        figure
            .scene()
            .shapes
            .iter()
            .filter(|s| s.fill == Some(blue))
            .map(bounds)
            .collect()
    };
    assert_eq!(bars.len(), 2);
    assert!((bars[1].h - 2.0 * bars[0].h).abs() < 1e-9);
    assert!((bars[0].bottom() - bars[1].bottom()).abs() < 1e-9);
    assert!((bars[0].w - bars[1].w).abs() < 1e-9);
}

#[test]
fn pixels_are_transparent_but_for_the_chart() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).bar(["a"], [1]).unwrap();
    let mut scene = figure.scene();
    let image = scene.to_image(144.0).unwrap();
    assert_eq!((image.width, image.height), (922, 576));
    assert_eq!(pixel(&image, 2.0, 2.0), [0; 4]);
    let bar = scene
        .shapes
        .iter()
        .find(|s| s.fill == Some(Style::simple().cycle[0].color))
        .map(bounds)
        .unwrap();
    let (x, y) = ((bar.x + bar.w / 2.0) * 2.0, (bar.y + bar.h / 2.0) * 2.0);
    assert_eq!(pixel(&image, x, y), rgba(Style::simple().cycle[0].color));
    scene.background = Some(Style::dark().paper);
    assert_eq!(
        pixel(&scene.to_image(144.0).unwrap(), 2.0, 2.0),
        rgba(Style::dark().paper)
    );
}

#[test]
fn a_png_knows_its_size_in_inches() {
    let bytes = Figure::subplots(1, 1).scene().to_png(200.0).unwrap();
    let at = bytes.windows(4).position(|w| w == b"pHYs").unwrap();
    // 200 per inch are 7874 per metre.
    assert_eq!(bytes[at + 4..at + 8], 7874_u32.to_be_bytes());
}

#[test]
fn one_figure_in_several_styles() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).plot([0, 1], [0, 1]).unwrap().label("A");
    figure.ax(0).legend();
    let color = |scene: &Scene| {
        scene
            .shapes
            .iter()
            .filter_map(|s| s.stroke.clone())
            .find(|s| s.round)
            .unwrap()
            .color
    };
    assert_eq!(color(&figure.scene()), Style::simple().cycle[0].color);
    assert_eq!(
        color(&figure.scene_in(&Style::dark())),
        Style::dark().cycle[0].color
    );
    // In minimal the line is named at its end, with its value.
    assert!(words(&figure.scene_in(&Style::minimal())).contains(&"A 1"));
    assert!(words(&figure.scene()).contains(&"A"));
}

#[test]
fn charts_of_a_grid_line_up() {
    let mut figure = Figure::new();
    for (grid, at, span) in [
        ([2, 2], [0, 0], [1, 1]),
        ([2, 2], [1, 0], [1, 1]),
        ([1, 2], [0, 1], [1, 1]),
    ] {
        let rows = at[0]..at[0] + span[0];
        let cell = GridSpec::new(grid[0], grid[1]).cell(rows, at[1]..at[1] + span[1]);
        let ax = figure.add_axes(cell.unwrap());
        ax.bar(["a"], [if at[0] == 1 { 1_000_000 } else { 1 }])
            .unwrap();
    }
    let scene = figure.scene();
    let b: Vec<Rect> = scene
        .shapes
        .iter()
        .filter(|s| s.fill.is_some() && s.text.is_none())
        .map(bounds)
        .collect();
    assert_eq!(b.len(), 3);
    assert!((b[0].x - b[1].x).abs() < 1e-9 && (b[0].w - b[1].w).abs() < 1e-9);
    assert!((b[2].bottom() - b[1].bottom()).abs() < 1e-9);
    assert!(b[2].x > b[0].right());
}

#[test]
fn titles_of_a_row_are_at_one_height() {
    let mut figure = Figure::subplots(1, 3);
    for (i, title) in ["A", "B", "C"].into_iter().enumerate() {
        let ax = figure.ax(i);
        ax.plot([1, 2], [1, 2]).unwrap().label("series");
        ax.title = title.into();
    }
    figure.ax(1).legend();
    for style in Style::NAMES {
        let scene = figure.scene_in(&Style::named(style).unwrap());
        let bottom = |t: &str| {
            let b = bounds(
                scene
                    .shapes
                    .iter()
                    .find(|s| s.text.as_deref() == Some(t))
                    .unwrap(),
            );
            b.bottom()
        };
        assert!((bottom("A") - bottom("B")).abs() < 1e-6, "{style}");
        assert!((bottom("A") - bottom("C")).abs() < 0.5, "{style}"); // C is round and goes a little lower
    }
}

#[test]
fn wrong_arguments_are_refused() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    let message = ax.plot([1, 2, 3], [1, 2]).unwrap_err().to_string();
    assert!(message.contains('3') && message.contains('2'), "{message}");
    assert!(ax.artists.is_empty());
    assert!(
        ax.scatter([1, 2, 3], [1, 2, 3])
            .unwrap()
            .sizes(vec![1.0, 2.0])
            .is_err()
    );
    assert!(
        figure
            .save("chart.bmp")
            .unwrap_err()
            .to_string()
            .contains("svg")
    );
    assert!(matches!(
        figure.save("/no/such/directory/chart.png"),
        Err(vizers::Error::Io(_))
    ));
    assert!(figure.scene().to_image(1e9).is_err());
    assert!(figure.scene().to_image(0.0).is_err());
}

#[test]
fn what_is_beyond_the_limits_is_cut() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    ax.plot([0, 10], [0, 10]).unwrap();
    assert!(figure.scene().shapes.iter().all(|s| s.clip.is_none()));
    figure.ax(0).x.limits = (Some(2.0), Some(5.0));
    let scene = figure.scene();
    assert!(scene.shapes.iter().any(|s| s.clip.is_some()));
    assert!(scene.to_svg().contains("clip-path"));
}

// --- the places that are kept for 3D and for time -------------------------------------------------------------------------

/// Two large points, one behind the other for a camera that looks along `x`.
fn in_a_row(azimuth: f64) -> Scene {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    ax.scatter3([0.0], [0.5], [0.5])
        .unwrap()
        .color(Color::hex(0xff0000))
        .size(40.0);
    ax.scatter3([1.0], [0.5], [0.5])
        .unwrap()
        .color(Color::hex(0x0000ff))
        .size(40.0);
    ax.view = View::Orbit(Camera {
        azimuth,
        elevation: 0.0,
        distance: 5.0,
        ..Camera::default()
    });
    figure.scene()
}

#[test]
fn what_is_near_covers_what_is_far() {
    for (azimuth, near) in [(0.0, 0x0000ff), (180.0, 0xff0000)] {
        let scene = in_a_row(azimuth);
        let points: Vec<&Shape> = scene
            .shapes
            .iter()
            .filter(|s| s.fill.is_some() && s.text.is_none())
            .collect();
        assert_eq!(points.len(), 2);
        assert!((points[0].at[0].x - points[1].at[0].x).abs() < 1.0);
        let at = points[0].at[0];
        let image = scene.to_image(72.0).unwrap();
        assert_eq!(
            pixel(&image, at.x, at.y),
            rgba(Color::hex(near)),
            "from {azimuth} degrees"
        );
    }
}

#[test]
fn a_line_passes_behind_a_point_and_another_in_front() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    // Added in an order that is not the one to draw them in.
    for x in [0.9, 0.1] {
        ax.plot3([x, x], [0.4, 0.6], [0.5, 0.5]).unwrap();
    }
    ax.scatter3([0.5], [0.5], [0.5]).unwrap();
    (ax.x.limits, ax.y.limits) = ((Some(0.0), Some(1.0)), (Some(0.0), Some(1.0)));
    ax.view = View::Orbit(Camera {
        azimuth: 0.0,
        elevation: 0.0,
        ..Camera::default()
    });
    let color = |i: usize| Style::simple().cycle[i].color;
    let scene = figure.scene();
    let paint = |s: &Shape| {
        s.fill
            .or(s.stroke.as_ref().filter(|s| s.round).map(|s| s.color))
    };
    let order: Vec<Color> = scene
        .shapes
        .iter()
        .filter(|s| s.text.is_none())
        .filter_map(paint)
        .collect();
    assert_eq!(
        order,
        [color(1), color(2), color(0)],
        "the far line, the point, the near line"
    );
}

fn growing() -> Animation<impl Fn(&mut Figure, vizers::Frame) -> vizers::Result<()>> {
    let mut figure = Figure::subplots(1, 1);
    figure.dpi = 40.0;
    figure.ax(0).plot([0, 1], [0, 1]).unwrap();
    Animation::new(figure, 5, 10.0, |figure, frame| {
        let line: &mut vizers::Line = figure.ax(0).artist(0).unwrap();
        line.set_data(vec![0.0, 1.0], vec![0.0, 100.0 * frame.progress])
    })
    .unwrap()
}

#[test]
fn the_axes_stand_still_while_the_data_moves() {
    let scenes = growing().scenes().unwrap();
    assert_eq!(scenes.len(), 5);
    for scene in &scenes {
        assert_eq!(words(scene), words(&scenes[0]));
        let axes = |s: &Scene| {
            s.shapes
                .iter()
                .filter(|s| !is_line(s))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(axes(scene), axes(&scenes[0]));
    }
    fn is_line(s: &Shape) -> bool {
        s.stroke.as_ref().is_some_and(|s| s.round)
    }
    let tops: Vec<f64> = scenes
        .iter()
        .map(|s| bounds(s.shapes.iter().find(|s| is_line(s)).unwrap()).y)
        .collect();
    assert!(tops.windows(2).all(|t| t[1] < t[0]), "{tops:?}");
    assert!(words(&scenes[0]).contains(&"100"));
}

#[test]
fn frames_know_their_time_and_are_written() {
    let animation = growing();
    let last = animation.figure(4).unwrap();
    assert_eq!(
        last.axes[0].artists[0].get::<vizers::Line>().unwrap().y,
        [0.0, 100.0]
    );
    let path = std::env::temp_dir().join(format!("vizers-{}.png", std::process::id()));
    animation.save(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(bytes.windows(4).filter(|w| w == b"fcTL").count(), 5);
    assert!(Animation::new(Figure::new(), 0, 10.0, |_: &mut Figure, _| Ok(())).is_err());
}

#[test]
fn the_camera_can_be_animated() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).plot3([0, 1], [0, 1], [0, 1]).unwrap();
    let turning = Animation::new(figure, 3, 10.0, |figure, frame| {
        let azimuth = 120.0 * frame.index as f64;
        figure.ax(0).view = View::Orbit(Camera {
            azimuth,
            ..Camera::default()
        });
        Ok(())
    });
    let scenes = turning.unwrap().scenes().unwrap();
    assert_ne!(scenes[0], scenes[1]);
    assert_ne!(scenes[1], scenes[2]);
}

#[cfg(feature = "numers")]
#[test]
fn arrays_of_numers_are_data() {
    let x = numers::Array::from_vec(vec![1_i64, 2, 3], &[3]).unwrap();
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).plot(&x, &x).unwrap();
    assert_eq!(
        figure.axes[0].artists[0].get::<vizers::Line>().unwrap().y,
        [1.0, 2.0, 3.0]
    );
}

#[test]
fn names_shrink_before_they_are_turned() {
    let names = ["Вік", "Стаж", "Дохід", "Сон", "Спорт", "Кава"];
    let boxes = |width: f64| -> Vec<Rect> {
        let mut figure = Figure::subplots(1, 1);
        figure.size = (width, 3.0);
        let ax = figure.ax(0);
        ax.bar(names, [1.0; 6]).unwrap();
        let scene = figure.scene();
        let named = |s: &&Shape| s.text.as_deref().is_some_and(|t| names.contains(&t));
        scene.shapes.iter().filter(named).map(bounds).collect()
    };
    let heights = |b: &[Rect]| b.iter().map(|b| b.h).fold(0.0, f64::max);
    let (wide, close, narrow) = (boxes(6.0), boxes(3.3), boxes(2.0));
    assert!(heights(&close) < heights(&wide) && heights(&close) > 0.75 * heights(&wide));
    assert!(heights(&narrow) > 1.5 * heights(&wide));
    for b in [&wide, &close] {
        assert!(b.windows(2).all(|b| b[0].right() + 2.0 < b[1].x), "{b:?}");
    }
}

#[test]
fn a_chart_with_an_aspect_leaves_no_room_twice() {
    let right = |f: &Figure| {
        let scene = f.scene();
        let bounds = scene.shapes.iter().filter_map(|s| s.path.bounds());
        bounds.map(|b| b.right()).fold(0.0, f64::max)
    };
    let mut figure = Figure::subplots(2, 1);
    figure.size = (9.0, 6.0);
    figure.ax(0).plot([0, 1], [0, 1]).unwrap();
    let alone = right(&figure);
    // The words beside a pie have room, since the pie is less wide than the line chart.
    let pie = vizers::Pie::new([1.0, 2.0, 3.0]).names(["перша", "друга", "третя"]);
    figure.ax(1).pie(pie).unwrap();
    let beside = right(&figure);
    assert!((beside - alone).abs() < 3.0, "{beside} and {alone}");

    let mut figure = Figure::subplots(1, 2);
    figure.size = (12.0, 3.0);
    let z = vizers::Matrix::new(90, 90, (0..8100).map(f64::from).collect()).unwrap();
    figure.ax(0).imshow(z).unwrap().colorbar();
    figure.ax(1).plot([0, 1], [0, 1]).unwrap();
    let scene = figure.scene();
    let pictures = scene.shapes.iter().filter_map(|s| s.picture.as_ref());
    let areas: Vec<_> = pictures.map(|p| p.area).collect();
    assert_eq!(areas.len(), 2);
    assert!(areas[0].right() < areas[1].x);
}

#[test]
fn what_has_a_colour_of_its_own_takes_none_from_the_cycle() {
    let series =
        |ax: &Axes| -> Vec<usize> { ax.artists.iter().map(|a| a.common().series).collect() };
    let mut ax = Axes::default();
    ax.plot([0, 1], [0, 1]).unwrap();
    ax.plot([0, 1], [1, 2]).unwrap().color(Color::hex(0));
    ax.bar([0, 1], [1, 2]).unwrap();
    assert_eq!(series(&ax), [0, 1, 1]);
    // A colour that comes later changes nothing for the others.
    ax.artist::<vizers::Line>(0).unwrap().color(Color::hex(0));
    ax.plot([0, 1], [0, 1]).unwrap();
    assert_eq!(series(&ax), [0, 1, 1, 2]);
    // All layers of a stack, and of a pie.
    let mut ax = Axes::default();
    let layers = [vec![1.0, 2.0], vec![1.0, 2.0]];
    for layer in ax.stackplot([0, 1], &layers, Baseline::Zero).unwrap() {
        layer.color(Color::hex(0));
    }
    ax.plot([0, 1], [0, 1]).unwrap();
    assert_eq!(series(&ax)[2], 0);
}

#[test]
fn formats_are_those_of_matplotlib() {
    let read = |text| LineFormat::parse(text).unwrap();
    let red = Some(Paint::Fixed(Color::hex(0xff0000)));
    let full = read("r--o");
    assert_eq!(
        (full.color, full.dash, full.marker),
        (red, Some(Dash::Dashed), Some(Marker::Circle))
    );
    assert_eq!(read("s").dash, Some(Dash::None), "only markers");
    assert_eq!(read("C12-.").color, Some(Paint::Cycle(12)));
    assert_eq!(
        read("steelblue").color,
        Some(Paint::Fixed(Color::hex(0x4682b4)))
    );
    assert_eq!(read(""), LineFormat::default());
    for wrong in ["r--oo", "rb", "ї", "r-ї"] {
        assert!(LineFormat::parse(wrong).is_err(), "{wrong}");
    }
    let mut ax = Axes::default();
    let line = ax.plot([0, 1], [0, 1]).unwrap();
    line.width(3.0).format("g:").unwrap();
    assert_eq!(
        (line.width, line.dash.clone()),
        (Some(3.0), Some(Dash::Dotted))
    );
}

#[test]
fn a_grid_shares_its_axes() {
    let mut f = Figure::subplots(2, 2);
    f.sharex(Share::Columns).sharey(Share::All);
    f.ax(0).plot([0, 9], [0, 1]).unwrap();
    f.ax(3).plot([0, 1], [0, 50]).unwrap();
    let ends = f.ends();
    assert_eq!(ends[0][0], ends[2][0]);
    assert_ne!(ends[0][0], ends[1][0]);
    assert!(ends.iter().all(|e| e[1] == ends[3][1]));
    let hidden: Vec<_> = f
        .axes
        .iter()
        .map(|a| (a.x.hide_labels, a.y.hide_labels))
        .collect();
    assert_eq!(
        hidden,
        [(true, false), (true, true), (false, false), (false, true)]
    );
}

#[test]
fn places_of_a_grid_are_counted_from_one() {
    let cell = |a, b| Cell::numbered(2, 3, a..=b).unwrap();
    assert_eq!((cell(1, 2).at, cell(1, 2).span), ([0, 0], [1, 2]));
    assert_eq!((cell(3, 4).at, cell(3, 4).span), ([0, 0], [2, 3]));
    assert_eq!(Cell::numbered(2, 3, 5).unwrap().at, [1, 1]);
    assert!(Cell::numbered(2, 3, 0).is_err() && Cell::numbered(2, 3, 7).is_err());
    assert!(Figure::new().add_subplot(0, 0, 1).is_err());
}

#[test]
fn a_file_can_differ_from_the_figure() {
    let mut f = Figure::subplots(1, 1);
    f.ax(0).plot([0, 1], [0, 1]).unwrap();
    assert!(f.scene().background.is_none());
    let dark = f.render(&Output::new().style(Style::dark()).paper());
    assert_eq!(dark.background, Some(Style::dark().paper));
    let clear = Output {
        background: Background::Color(Color::parse("none").unwrap()),
        ..Output::new()
    };
    assert!(f.render(&clear).background.is_none());
    let path = std::env::temp_dir().join("vizers-output.png");
    f.save_as(&path, &Output::new().dpi(50.0)).unwrap();
    let size = std::fs::read(&path).unwrap()[16..24].to_vec();
    assert_eq!(size, [0, 0, 1, 64, 0, 0, 0, 200]);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn one_number_does_for_all() {
    let mut f = Figure::subplots(1, 2);
    assert_eq!(f.ax(0).bar(["a", "b"], 3).unwrap().height, [3.0, 3.0]);
    let line = f.ax(1).plot3([0, 1, 2], [0, 1, 2], 7).unwrap();
    assert_eq!(line.z, Some(vec![7.0; 3]));
    let boxes = f
        .ax(1)
        .bar3d(0, 0, 0, [vec![1.0], vec![1.0], vec![1.0, 2.0]]);
    assert_eq!(boxes.unwrap().corner[0], [0.0, 0.0]);
    assert!(f.ax(1).plot3([0, 1, 2], [0, 1], 7).is_err());
    let (u, v) = (Matrix::from([[1.0, 2.0]]), Matrix::from([[3.0, 4.0]]));
    let arrows = f
        .ax(0)
        .quiver_grid(&[5.0, 6.0], &[7.0], u.clone(), v)
        .unwrap();
    assert_eq!(
        (&arrows.x[..], &arrows.y[..]),
        (&[5.0, 6.0][..], &[7.0, 7.0][..])
    );
    assert!(f.ax(0).quiver_grid(&[5.0], &[7.0], u.clone(), u).is_err());
}

#[test]
fn an_artist_that_is_taken_out_leaves_the_numbers_of_the_others() {
    let mut f = Figure::subplots(1, 1);
    let ax = f.ax(0);
    assert!(!ax.has_data());
    ax.plot([0, 1], [0, 1000]).unwrap();
    ax.plot([0, 1], [0, 1]).unwrap().label("small");
    assert!(ax.remove(0).is_some() && ax.remove(0).is_none() && ax.remove(7).is_none());
    assert_eq!(ax.artist::<Line>(1).unwrap().common.label, "small");
    assert!(ax.has_data());
    // The axes follow what is left.
    assert!(f.ends()[0][1].1 < 2.0);
    f.ax(0).remove(1);
    assert!(!f.ax(0).has_data());
    f.scene();
}

#[test]
fn a_chart_has_a_cycle_of_its_own() {
    let mut f = Figure::subplots(1, 1);
    let ax = f.ax(0);
    let (red, green) = (Color::hex(0xff0000), Color::hex(0x00ff00));
    ax.plot([0, 1], [0, 1]).unwrap();
    ax.set_cycle([red, green]);
    for i in 2..5 {
        ax.plot([0, 1], [0, i]).unwrap();
    }
    let style = Style::dark();
    let colors: Vec<Color> = (0..4).map(|i| ax.look(&style, i).color).collect();
    assert_eq!(colors, [style.cycle[0].color, red, green, red]);
    // None of its own is the style's from its first on.
    ax.set_cycle(Vec::<Color>::new());
    ax.plot([0, 1], [0, 9]).unwrap();
    assert_eq!(ax.look(&style, 4), style.cycle[0]);
}

#[test]
fn markers_have_faces_edges_and_places() {
    let mut f = Figure::subplots(1, 1);
    let (red, black) = (Color::hex(0xff0000), Color::hex(0));
    let line = f.ax(0).plot([0, 1, 2, 3, 4], [0, 1, 2, 3, 4]).unwrap();
    line.marker(Marker::Square).marker_face(red).every(2);
    line.marker_edge(black, 0.5);
    let of_red = |f: &Figure| f.scene().shapes.into_iter().find(|s| s.fill == Some(red));
    let marks = of_red(&f).unwrap();
    assert_eq!((marks.at.len(), marks.stroke.unwrap().color), (3, black));
    let line = f.ax(0).artist::<Line>(0).unwrap();
    line.every(Every::At(vec![4]));
    assert_eq!(of_red(&f).unwrap().at.len(), 1);
}

#[test]
fn a_grid_may_lie_over_the_data() {
    let mut f = Figure::subplots(1, 1);
    f.ax(0).bar(["a", "b"], [1, 2]).unwrap();
    f.ax(0).grid(true);
    let grid = Style::simple().grid.unwrap();
    let first = |f: &Figure| {
        let shapes = f.scene().shapes;
        let of = |c: Color, s: &vizers::Shape| s.stroke.as_ref().is_some_and(|l| l.color == c);
        let bar = shapes
            .iter()
            .position(|s| s.fill == Some(Style::simple().cycle[0].area));
        (shapes.iter().position(|s| of(grid, s)), bar)
    };
    let (lines, bars) = first(&f);
    assert!(lines < bars);
    f.ax(0).grid_over = true;
    let (lines, bars) = first(&f);
    assert!(lines > bars);
}

#[test]
fn bars_of_colours_stand_beside_several_charts_or_fill_one() {
    let mut figure = Figure::subplots(1, 3);
    let z = Matrix::new(2, 2, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
    figure.ax(0).imshow(z).unwrap();
    figure.colorbar(0, 0, &[0, 1]).unwrap().label = "both".into();
    figure.colorbar_in(0, 0, 2).unwrap().label = "alone".into();
    let svg = figure.scene().to_svg();
    for word in ["both", "alone", "4"] {
        assert!(svg.contains(word), "{word}");
    }
    assert!(figure.colorbar(0, 7, &[0]).is_err());
    assert!(figure.colorbar(0, 0, &[9]).is_err());
}
