//! Scales, dates, second axes and polar charts, as a Rust program asks for them.

use vizers::{
    Axis, AxisSide, Date, EdgeAt, Figure, Rhythm, Scale, Scene, Spine, Style, Ticks, Unit, Warp,
    Words, Writing, Zone,
};

fn words(figure: &Figure, axis: usize) -> Vec<String> {
    let marks = figure.marks(0, axis).into_iter().filter(|m| !m.minor);
    marks.map(|m| m.words).collect()
}

fn texts(scene: &Scene) -> Vec<&str> {
    scene
        .shapes
        .iter()
        .filter_map(|s| s.text.as_deref())
        .collect()
}

fn line(x: impl Into<vizers::Data>, y: impl Into<vizers::Data>) -> Figure {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).plot(x, y).unwrap();
    figure
}

#[test]
fn a_logarithmic_axis_has_powers_and_small_marks() {
    let mut figure = line([1.0, 1e5], [1.0, 1000.0]);
    figure.ax(0).log_log();
    assert_eq!(
        words(&figure, 0),
        ["1", "10", "100", "1000", "10\u{202f}000", "100\u{202f}000"]
    );
    figure.size.0 = 4.7;
    assert_eq!(
        words(&figure, 0),
        ["1", "10", "100", "1000", "10\u{202f}000"]
    );
    let small = figure.marks(0, 1).into_iter().filter(|m| m.minor);
    assert!(small.map(|m| m.value).any(|v| v == 20.0));
    // What has no place on the axis does not move its ends.
    figure.ax(0).plot([1.0, 2.0], [-5.0, 0.0]).unwrap();
    assert!(figure.ends()[0][1].0 > 0.5);
}

#[test]
fn both_ends_may_be_far_apart() {
    for scale in [Scale::log(10.0), Scale::sym_log(1e-9)] {
        let mut figure = line([1e-300, 1e300], [0.0, 1.0]);
        figure.ax(0).x.scale(scale);
        assert!(!figure.scene().shapes.is_empty());
    }
}

#[test]
fn nothing_to_draw_is_no_trouble_on_any_axis() {
    let scales = [
        Scale::log(2.0),
        Scale::sym_log(1.0),
        Scale::logit(),
        Scale::Asinh { linear: 1.0 },
        Scale::custom(f64::sqrt, |v| v * v),
    ];
    for scale in scales {
        for data in [
            vec![],
            vec![f64::NAN],
            vec![-1.0],
            vec![0.5],
            vec![0.0, 0.0],
        ] {
            let mut figure = line(data.clone(), data);
            figure.ax(0).x.scale(scale.clone());
            figure.ax(0).y.scale(scale.clone());
            figure.ax(0).bar([1, 2], [0.0, -1.0]).unwrap();
            let [x, y, _] = figure.ends()[0];
            assert!(x.0 < x.1 && y.0 < y.1, "{scale:?} {x:?} {y:?}");
            figure.scene();
        }
    }
    let mut figure = line(Vec::<Date>::new(), Vec::<f64>::new());
    figure.scene();
    figure.ax(0).clear();
    figure.ax(0).polar();
    figure.scene();
}

#[test]
fn months_stand_under_dates() {
    let days: Vec<Date> = (0..200)
        .map(|i| Date::from_days(20_454.0 + f64::from(i)))
        .collect();
    let mut figure = line(&days, vec![1.0; 200]);
    assert_eq!(words(&figure, 0)[..2], ["Jan\n2026", "Feb"]);
    figure.ax(0).x.words(Words::ukrainian());
    assert_eq!(words(&figure, 0)[0], "січ\n2026");
    figure
        .ax(0)
        .x
        .ticks(Ticks::Dates(Rhythm::new(Unit::Month, 3)));
    figure.ax(0).x.writing(Writing::Date("%d.%m".into()));
    assert_eq!(words(&figure, 0), ["01.01", "01.04", "01.07"]);
}

#[test]
fn whole_days_have_no_hours() {
    let day = |d: u32| Date::new(2026, 1, d).unwrap();
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).bar(vec![day(1)], [1]).unwrap();
    assert_eq!(words(&figure, 0), ["1\nJan 2026"]);
    let figure = line([day(1), day(2)], [0, 1]);
    assert_eq!(words(&figure, 0), ["1\nJan 2026", "2"]);
    let noon = day(1).at(12, 0, 0.0).unwrap();
    assert!(words(&line([day(1), noon], [0, 1]), 0).len() > 2);
}

#[test]
fn clocks_are_those_of_the_place() {
    let hour = |h: u32| Date::new(2026, 7, 1).unwrap().at(h, 0, 0.0).unwrap();
    let mut figure = line([hour(0), hour(6)], [0, 1]);
    figure.ax(0).x.zone(Zone::hours(3.0));
    figure.ax(0).x.ticks(Ticks::At(vec![hour(3).days()]));
    assert_eq!(words(&figure, 0), ["06:00\nJul 1"]);
}

#[test]
fn a_second_chart_goes_on_with_the_colours() {
    let mut figure = line([0, 10], [0, 1]);
    let twin = figure.twin_x(0).unwrap();
    figure.ax(twin).plot([0, 20], [0, 500]).unwrap();
    let ends = figure.ends();
    assert_eq!(ends[0][0], ends[twin][0]);
    assert!(ends[twin][1].1 >= 500.0 && ends[0][1].1 < 2.0);
    let scene = figure.scene();
    let lines = scene.shapes.iter().filter_map(|s| s.stroke.as_ref());
    let wide: Vec<_> = lines.filter(|s| s.width > 1.5).map(|s| s.color).collect();
    assert_eq!(wide.len(), 2);
    assert_ne!(wide[0], wide[1]);
    // The first is over the second if it is asked to be.
    figure.ax(0).zorder = 1.0;
    let turned = figure.scene();
    let lines = turned.shapes.iter().filter_map(|s| s.stroke.as_ref());
    let after: Vec<_> = lines.filter(|s| s.width > 1.5).map(|s| s.color).collect();
    assert_eq!(after, [wide[1], wide[0]]);
    // Both stand in one place, with room for both axes.
    let places = figure.places();
    assert_eq!(places[0], places[twin]);
    assert!(places[0].right() < 6.4 * 72.0 - 20.0);
    assert!(figure.twin_x(99).is_err());
    figure.ax(0).polar();
    assert!(figure.twin_x(0).is_err());
}

#[test]
fn an_axis_in_other_units_follows() {
    let mut figure = line([0, 100], [0, 1]);
    figure.ax(0).set_xlim(0.0, 100.0);
    let warp = Warp::new(|c| c * 1.8 + 32.0, |f| (f - 32.0) / 1.8);
    let second = figure.second_x(0, warp).unwrap();
    assert_eq!(figure.ends()[second][0], (32.0, 212.0));
    assert!(figure.twin_x(second).is_err());
}

#[test]
fn legends_of_charts_over_each_other_are_one() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).plot([1, 2], [1, 2]).unwrap().label("one");
    figure.ax(0).legend();
    let twin = figure.twin_x(0).unwrap();
    figure.ax(twin).plot([1, 2], [5, 2]).unwrap().label("two");
    figure.ax(twin).legend();
    let scene = figure.scene();
    let named = |name| {
        let shapes = scene.shapes.iter();
        let shape = shapes.clone().find(|s| s.text.as_deref() == Some(name));
        shape.and_then(|s| s.path.bounds()).unwrap()
    };
    assert!((named("one").bottom() - named("two").bottom()).abs() < 1.0);
    assert!(named("one").right() < named("two").x);
}

#[test]
fn lines_around_go_where_they_are_told() {
    let mut figure = line([-1, 1], [-1, 1]);
    let before = figure.places()[0];
    for edge in [0, 2] {
        figure.ax(0).frame[edge] = Spine {
            shown: Some(true),
            at: EdgeAt::Value(0.0),
            ..Spine::default()
        };
    }
    // The numbers are inside now, and the chart has their room.
    assert!(figure.places()[0].w > before.w);
    figure.ax(0).y.side = AxisSide::Far;
    assert!(figure.places()[0].x <= before.x);
}

#[test]
fn a_circle_has_angles_around_it() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).polar().compass();
    figure.ax(0).plot([0.0, 3.0, 6.0], [1, 2, 3]).unwrap();
    figure.ax(0).bar([0.0, 1.0], [1, 2]).unwrap();
    for style in Style::NAMES {
        let scene = figure.scene_in(&Style::named(style).unwrap());
        let texts = texts(&scene);
        assert!(texts.contains(&"45°") && texts.contains(&"315°"), "{style}");
        assert!(!texts.contains(&"360°"));
    }
}

#[test]
fn an_axis_follows_again() {
    let mut axis = Axis::default();
    axis.set_limits(Some(5.0), Some(1.0)).follow();
    assert_eq!(axis.limits, (None, None));
    assert!(axis.inverted);
}

#[cfg(feature = "numers")]
#[test]
fn dates_of_numers_are_dates() {
    let unit = numers::TimeUnit::new(numers::TimeBase::Day, 1).unwrap();
    let days = numers::Array::from_vec(vec![20_454_i64, i64::MIN], &[2]).unwrap();
    let days = days.astype(numers::DType::Datetime(unit)).unwrap();
    let vizers::Data::Dates(days, None) = vizers::Data::from(&days) else {
        panic!("these are dates")
    };
    assert_eq!(days[0], 20_454.0);
    assert!(days[1].is_nan());
}

#[cfg(feature = "chrono")]
#[test]
fn dates_of_chrono_are_dates() {
    use chrono::{FixedOffset, NaiveDate, TimeZone};
    let day = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    assert_eq!(Date::from(day), Date::new(2026, 1, 1).unwrap());
    assert_eq!(words(&line(vec![day], [1]), 0).len(), 3);
    let kyiv = FixedOffset::east_opt(2 * 3600).unwrap();
    let moment = kyiv.with_ymd_and_hms(2026, 1, 1, 2, 0, 0).unwrap();
    assert_eq!(Date::from(moment), Date::new(2026, 1, 1).unwrap());
}
