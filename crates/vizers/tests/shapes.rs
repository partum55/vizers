//! Shapes, arrows between places and many shapes at once, from Rust.

use vizers::{
    Arrow, Axes, Color, EdgeAt, Figure, Ground, Line, Link, Output, Patch, Path, Rect, Scene,
    Shape, ShapeUnit, Shapes, Spine, Spot, Surround, Transform, Warp,
};

const RED: Color = Color {
    r: 200,
    g: 0,
    b: 0,
    a: 255,
};

fn scene(draw: impl Fn(&mut Axes)) -> Scene {
    let mut figure = Figure::subplots(1, 1);
    figure.ax(0).set_xlim(0.0, 10.0).set_ylim(0.0, 10.0);
    draw(figure.ax(0));
    figure.render(&Output::default())
}

fn red(scene: &Scene) -> Vec<&Shape> {
    let is = |s: &&Shape| s.fill == Some(RED) || s.stroke.as_ref().is_some_and(|l| l.color == RED);
    scene.shapes.iter().filter(is).collect()
}

fn bounds(shape: &Shape) -> Rect {
    shape.path.bounds().expect("it is not empty")
}

#[test]
fn an_arrow_has_a_line_and_a_head() {
    let drawn = scene(|ax| {
        let arrow = Arrow::parse("-|>", "arc3", 20.0).unwrap();
        ax.add_link(Link::between([1.0, 1.0], [9.0, 1.0]))
            .arrow(Arrow {
                color: Some(RED.into()),
                ..arrow
            });
    });
    let parts = red(&drawn);
    assert_eq!(parts.len(), 2);
    let (line, head) = (bounds(parts[0]), bounds(parts[1]));
    assert!(head.w > 5.0 && head.h > 5.0 && line.w > 10.0 * head.w);
    assert!(head.right() > line.right());
}

#[test]
fn an_arrow_goes_from_chart_to_chart_on_the_page() {
    let mut figure = Figure::subplots(1, 2);
    for i in 0..2 {
        figure.ax(i).set_xlim(0.0, 1.0).set_ylim(0.0, 1.0);
    }
    let end = |i: usize| Spot::of([0.5, 0.5], Ground::Through(Transform::Data(Some(i))));
    let link = figure.sheet.add_link(Link::between(end(0), end(1)));
    link.arrow.color = Some(RED.into());
    link.arrow.gaps = [0.0; 2];
    let line = bounds(red(&figure.render(&Output::default()))[0]);
    let [a, b] = [0, 1].map(|i| figure.follow(&Transform::Data(Some(i)), vec![[0.5, 0.5]])[0]);
    let pixel = 72.0 / figure.dpi;
    assert!((line.w - (b[0] - a[0]) * pixel).abs() < 1.0 && line.w > 100.0);
}

#[test]
fn boxes_have_room_for_what_is_in_them() {
    let inner = Rect::new(0.0, 0.0, 40.0, 10.0);
    for style in [
        "square",
        "circle",
        "ellipse",
        "rarrow",
        "larrow",
        "darrow",
        "round",
        "round4",
        "sawtooth",
        "roundtooth",
    ] {
        let outline = Surround::parse(style).unwrap().outline(inner, 10.0, true);
        let all = outline.bounds().unwrap();
        assert!(
            all.x < 0.0 && all.y < 0.0 && all.right() > 40.0 && all.bottom() > 10.0,
            "{style}"
        );
    }
    assert!(Surround::parse("cloud").is_err() && Surround::parse("round,size=2").is_err());
}

#[test]
fn many_shapes_take_their_looks_in_turn() {
    let drawn = scene(|ax| {
        let square = Path::rect(Rect::new(-0.5, -0.5, 1.0, 1.0));
        let shapes = ax.add_shapes(Shapes::new(vec![square]));
        shapes.places(vec![[2.0, 2.0], [4.0, 4.0], [6.0, 6.0]]);
        shapes.colors = vec![RED.into(), Color::hex(0x0000ff).into()];
        shapes.unit = Some(ShapeUnit::X);
    });
    let found: usize = red(&drawn).iter().map(|s| s.at.len().max(1)).sum();
    assert_eq!(found, 2);
}

#[test]
fn a_look_goes_from_one_to_another() {
    let mut figure = Figure::subplots(1, 1);
    let ax = figure.ax(0);
    ax.plot([0, 1], [0, 1])
        .unwrap()
        .width(7.0)
        .label("a")
        .color(RED);
    ax.plot([5, 6], [0, 1]).unwrap().zorder(9.0);
    ax.add_patch(Patch::circle([0.0, 0.0], 1.0));
    let first = ax.artists[0].clone();
    ax.look_like(1, &*first).unwrap();
    let line = ax.artists[1].get::<Line>().unwrap();
    assert_eq!((line.width, line.color), (Some(7.0), Some(RED.into())));
    assert_eq!(
        (line.x.as_slice(), line.common.zorder),
        (&[5.0, 6.0][..], 9.0)
    );
    assert!(ax.look_like(2, &*first).is_err() && ax.look_like(7, &*first).is_err());
}

#[test]
fn an_axis_ends_at_what_is_sticky() {
    let ends = |sticky: Vec<f64>| {
        let mut figure = Figure::subplots(1, 1);
        let patch = figure
            .ax(0)
            .add_patch(Patch::rectangle([1.0, 1.0], 2.0, 2.0));
        patch.common.sticky[1] = sticky;
        figure.ends()[0][1]
    };
    let (low, high) = ends(vec![]);
    assert!(low < 1.0 && high > 3.0);
    assert_eq!(ends(vec![1.0]), (1.0, high));
    assert_eq!(ends(vec![1.0, 3.0]), (1.0, 3.0));
}

#[test]
fn a_name_stays_with_its_axis_inside_of_the_chart() {
    let place = |at: EdgeAt| {
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).set_xlim(0.0, 1.0).set_ylim(-1.0, 1.0);
        let warp = Warp::new(|v| v, |v| v);
        let second = figure.second_x(0, warp).unwrap();
        let ax = figure.ax(second);
        ax.x.side = vizers::AxisSide::Near;
        ax.x.label = "here".into();
        ax.frame[2] = Spine {
            shown: Some(true),
            at,
            ..Spine::default()
        };
        let drawn = figure.render(&Output::default());
        let words = drawn
            .shapes
            .iter()
            .find(|s| s.text.as_deref() == Some("here"));
        let words = words.expect("it is written");
        bounds(words).y + words.at[0].y
    };
    let (middle, low) = (place(EdgeAt::Value(0.0)), place(EdgeAt::Value(-1.0)));
    assert!(low - middle > 50.0);
}
