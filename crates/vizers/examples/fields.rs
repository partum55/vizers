//! Heat maps, contours and arrows in every style: `cargo run --example fields directory`.

use vizers::{Figure, LineLabels, Matrix, Shaded, Style};

fn main() -> vizers::Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let n = 60;
    let x: Vec<f64> = (0..n)
        .map(|i| -3.0 + 6.0 * f64::from(i) / f64::from(n - 1))
        .collect();
    let hill =
        |x: f64, y: f64| (-x * x - y * y).exp() - (-(x - 1.0).powi(2) - (y - 1.0).powi(2)).exp();
    let z = Matrix::from_fn(x.len(), x.len(), |r, c| 2.0 * hill(x[c], x[r]));

    let mut figure = Figure::subplots(2, 3);
    figure.size = (13.0, 7.4);
    let ax = figure.ax(0);
    ax.title = "imshow, 6 на 6".into();
    ax.imshow(Matrix::from_fn(6, 6, |r, c| {
        1.0 / (1.0 + r.abs_diff(c) as f64)
    }))?
    .colorbar();
    let ax = figure.ax(1);
    ax.title = "imshow, 60 на 60".into();
    ax.imshow(z.clone())?.colorbar().label = "Висота, м".into();
    let ax = figure.ax(2);
    ax.title = "pcolormesh".into();
    let edges: Vec<f64> = (0..=12).map(|i| f64::from(i * i) / 24.0).collect();
    ax.pcolormesh(
        &edges,
        &edges,
        Matrix::from_fn(12, 12, |r, c| {
            (r as f64 / 3.0).sin() + (c as f64 / 3.0).cos()
        }),
    )?
    .colorbar();
    let ax = figure.ax(3);
    ax.title = "contour".into();
    let c = ax.contour(&x, &x, z.clone())?;
    c.labels = Some(LineLabels::default());
    let ax = figure.ax(4);
    ax.title = "contourf".into();
    ax.contourf(&x, &x, z)?.colorbar();
    let ax = figure.ax(5);
    ax.title = "quiver".into();
    let (mut px, mut py, mut u, mut v) = (vec![], vec![], vec![], vec![]);
    for i in 0..10 {
        for j in 0..8 {
            let (a, b) = (f64::from(i) - 4.5, f64::from(j) - 3.5);
            px.push(a);
            py.push(b);
            u.push(-b);
            v.push(a);
        }
    }
    let speed = u.iter().zip(&v).map(|(u, v)| f64::hypot(*u, *v)).collect();
    ax.quiver(px, py, u, v)?.set_numbers(speed)?.colorbar();

    for name in Style::NAMES {
        figure.style = Style::named(name)?;
        let mut scene = figure.scene_in(&figure.style);
        scene.background = Some(figure.style.paper);
        scene.save(format!("{out}/{name}.png"), 110.0)?;
        scene.save(format!("{out}/{name}.svg"), 110.0)?;
    }
    Ok(())
}
