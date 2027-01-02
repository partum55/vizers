//! Charts beside and over other charts, axes along lines of their own, grids of curves and maps of the earth.

use vizers::{
    Affine, Align, Anchored, BarsFor, Course, Curves, Edge, Extremes, Figure, Globe, GridBars,
    Lead, Marking, PictureGrid, Point, Projection, Rail, RailTip, Reach, Scene, Style, Track,
    Transform,
};

/// Where a chart is on the page, in points from its left upper corner.
fn rect(figure: &Figure, i: usize) -> [f64; 4] {
    let r = figure.places()[i];
    [r.x, r.y, r.w, r.h]
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn words(scene: &Scene) -> Vec<&str> {
    let shapes = scene.shapes.iter();
    shapes.filter_map(|s| s.text.as_deref()).collect()
}

fn picture(figure: &mut Figure, i: usize) {
    figure.ax(i).imshow([[1.0, 2.0], [3.0, 4.0]]).unwrap();
}

#[test]
fn a_chart_beside_another_one_is_as_high_as_it() {
    let mut figure = Figure::subplots(1, 1);
    picture(&mut figure, 0);
    let side = Track::Inches(0.5);
    figure
        .beside(0, Edge::Right, side, Some(Track::Inches(0.1)))
        .unwrap();
    figure
        .beside(0, Edge::Above, Track::Inches(0.25), None)
        .unwrap();
    let [main, right, above] = [0, 1, 2].map(|i| rect(&figure, i));
    assert!(
        near(main[2], main[3]),
        "a picture of two by two is a square"
    );
    assert!(near(right[1], main[1]) && near(right[3], main[3]) && near(right[2], 36.0));
    // The numbers of the other chart need more room than that.
    assert!(right[0] > main[0] + main[2] + 7.2);
    figure.ax(1).hide_axes = true;
    let [main, right] = [0, 1].map(|i| rect(&figure, i));
    assert!(near(right[0], main[0] + main[2] + 7.2));
    assert!(near(above[0], main[0]) && near(above[2], main[2]) && near(above[3], 18.0));
    assert!(near(above[1] + above[3], main[1]));
    assert!(
        figure
            .beside(7, Edge::Left, Track::Inches(1.0), None)
            .is_err()
    );
}

#[test]
fn pictures_stand_close_and_share_a_bar() {
    let mut figure = Figure::new();
    let mut grid = PictureGrid::new(2, 2);
    grid.bars = Some(GridBars {
        each: BarsFor::Grid,
        side: Edge::Right,
        size: Reach::Inches(0.1),
        pad: Reach::Inches(0.05),
    });
    let made = figure.picture_grid(&grid).unwrap();
    assert_eq!((made.charts.len(), made.bars.len()), (4, 1));
    made.charts.iter().for_each(|&i| picture(&mut figure, i));
    let at: Vec<_> = made.charts.iter().map(|&i| rect(&figure, i)).collect();
    // As close as asked, or as the numbers of two neighbours let them be.
    let apart = [
        at[1][0] - at[0][0] - at[0][2],
        at[2][1] - at[0][1] - at[0][3],
    ];
    assert!(apart.iter().all(|d| (3.59..20.0).contains(d)), "{apart:?}");
    let bar = rect(&figure, made.bars[0]);
    assert!(near(bar[1], at[0][1]) && near(bar[1] + bar[3], at[2][1] + at[2][3]));
    grid.count = Some(5);
    assert!(figure.picture_grid(&grid).is_err());
}

#[test]
fn a_chart_in_a_corner_has_sides_of_its_own() {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).plot([0.0, 10.0], [0.0, 10.0]).unwrap();
    let size = [Reach::Inches(1.0), Reach::Part(0.5)];
    let corner = (Align::Right, Align::Left);
    figure.anchored(Anchored::new(0, size, corner)).unwrap();
    let (main, small) = (rect(&figure, 0), rect(&figure, 1));
    assert!(near(small[2], 72.0) && near(small[3], main[3] / 2.0));
    assert!(near(small[0] + small[2] + 5.0, main[0] + main[2]) && near(small[1], main[1] + 5.0));
    assert!(figure.anchored(Anchored::new(9, size, corner)).is_err());
}

#[test]
fn rails_take_the_place_of_the_usual_axes() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    ax.plot([0.0, 1.0, 2.0], [-1.0, 3.0, 2.0]).unwrap();
    let mut zero = Rail::new(
        Course::Through {
            axis: 0,
            value: 0.0,
        },
        Lead::Below,
    );
    (zero.label, zero.line.tip) = (Some("нуль".into()), Some(RailTip::Open(1.0)));
    let mut rails: Vec<Rail> = Rail::sides().into();
    rails[2].hidden = true;
    rails.push(zero);
    ax.rails = Some(rails);
    let scene = figure.scene();
    assert!(words(&scene).contains(&"нуль"));
    // Out of the chart it is not there.
    let rails = figure.ax(0).rails.as_mut().unwrap();
    rails[4].course = Course::Through {
        axis: 0,
        value: 50.0,
    };
    assert!(!words(&figure.scene()).contains(&"нуль"));
}

/// Angles in degrees and distances.
fn polar() -> Transform {
    Transform::from(Affine::SAME.scale(1_f64.to_radians(), 1.0)).then(Transform::polar())
}

#[test]
fn a_grid_of_curves_says_where_they_cross_the_sides() {
    let mut figure = Figure::subplots(1, 1);
    let mut curves = Curves::new(polar());
    curves.extremes = Extremes::Seen {
        places: [20, 20],
        cycles: [Some(360.0), None],
        bounds: [(f64::NEG_INFINITY, f64::INFINITY), (0.0, f64::INFINITY)],
    };
    curves.steps[0] = Marking::degrees(12);
    let ax = figure.ax(0);
    ax.set_curves(curves);
    (ax.x.limits, ax.y.limits) = ((Some(-5.0), Some(12.0)), (Some(-5.0), Some(10.0)));
    let rails = ax.rails.as_mut().unwrap();
    // The side above has angles too, and the left one distances.
    rails[3].numbers.hidden = false;
    rails[0].course = Course::Side {
        side: 0,
        marks: Some(1),
    };
    let scene = figure.scene();
    let found = words(&scene);
    assert!(
        found.contains(&"90°") && found.contains(&"-60°".replace('-', "−").as_str()),
        "{found:?}"
    );
    assert!(
        found.contains(&"6") && !found.contains(&"120°"),
        "{found:?}"
    );
}

#[test]
fn a_part_of_a_grid_gives_a_chart_its_shape() {
    let mut figure = Figure::subplots(1, 1);
    let mut curves = Curves::new(polar());
    curves.extremes = Extremes::Fixed([(0.0, 90.0), (0.0, 2.0)]);
    figure.ax(0).set_curves(curves);
    figure.ax(0).aspect = Some(1.0);
    let over = figure
        .lay_through(0, [false; 2], Some(polar()), false)
        .unwrap();
    figure.ax(over).scatter([45.0], [1.0]).unwrap();
    assert!((figure.ends()[0][0].1 - 2.02).abs() < 1e-9);
    // The data of the chart over it is in the coordinates of the grid.
    let at = figure.follow(&Transform::Data(Some(over)), vec![[45.0, 1.0]])[0];
    let same = figure.follow(&Transform::Data(Some(0)), vec![[0.5_f64.sqrt(); 2]])[0];
    assert!(
        near(at[0], same[0]) && near(at[1], same[1]),
        "{at:?} {same:?}"
    );
    assert!(figure.lay_through(over, [false; 2], None, false).is_err());
}

#[test]
fn a_chart_over_another_one_says_its_numbers_in_other_units() {
    let mut figure = Figure::subplots(1, 1);
    (figure.ax(0).x.limits, figure.ax(0).y.limits) =
        ((Some(0.0), Some(10.0)), (Some(0.0), Some(1.0)));
    let halves = Affine::SAME.scale(2.0, 1.0).into();
    let over = figure
        .lay_through(0, [false; 2], Some(halves), true)
        .unwrap();
    assert_eq!(figure.ends()[over][0], (0.0, 5.0));
}

#[test]
fn the_earth_is_twice_as_wide_as_it_is_high() {
    for globe in [
        Globe::Aitoff,
        Globe::Hammer,
        Globe::Mollweide,
        Globe::Lambert(0.0, 0.0),
    ] {
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).globe(globe);
        figure.ax(0).plot([-3.0, 3.0], [1.0, 1.0]).unwrap();
        let [_, _, w, h] = rect(&figure, 0);
        assert!(near(h, w * globe.aspect()), "{globe:?}");
        for style in Style::NAMES {
            let scene = figure.scene_in(&Style::named(style).unwrap());
            assert!(
                words(&scene).iter().any(|w| w.ends_with('°')),
                "{globe:?} in {style}"
            );
        }
    }
}

#[test]
fn lines_on_a_map_are_bent_as_it_is() {
    // Along a parallel the straight way would go under it.
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).globe(Globe::Hammer);
    figure.ax(0).plot([-2.0, 2.0], [1.0, 1.0]).unwrap();
    let scene = figure.scene();
    let line = scene
        .shapes
        .iter()
        .filter(|s| s.stroke.as_ref().is_some_and(|s| s.width == 2.5 || s.round));
    let points: Vec<Point> = line
        .flat_map(|s| s.path.points())
        .map(|p| Point::new(p[0], p[1]))
        .collect();
    assert!(points.len() > 20, "{}", points.len());
}

#[test]
fn a_projection_of_your_own() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    // Temperatures lean to the right with the height, as meteorologists draw them.
    let lean = Affine([1.0, 0.0, 0.5, 1.0, 0.0, 0.0]);
    ax.project(Projection {
        through: lean.into(),
        bounds: [0.0, 1.5, 0.0, 1.0],
        outline: None,
        grid_ends: None,
        numbers_at: [None, None],
        angles: false,
    });
    (ax.x.limits, ax.y.limits) = ((Some(0.0), Some(1.0)), (Some(0.0), Some(1.0)));
    let [x, _, w, _] = rect(&figure, 0);
    let to = figure.follow(&Transform::Data(Some(0)), vec![[0.0, 1.0]])[0];
    let size = figure.dpi / 72.0;
    assert!(near(to[0] / size, x + w / 3.0), "{to:?}");
}

#[test]
fn an_anchor_says_where_a_narrow_chart_stands() {
    let at = |anchor| {
        let mut figure = Figure::subplots(1, 1);
        picture(&mut figure, 0);
        figure.ax(0).anchor = anchor;
        rect(&figure, 0)[0]
    };
    assert!(at(None) < at(Some([0.5, 0.5])) && at(Some([0.5, 0.5])) < at(Some([1.0, 0.5])));
    assert!(near(at(None), at(Some([0.0, 0.5]))));
}
