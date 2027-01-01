//! A 3D chart whose camera turns: `cargo run --example space out.png` writes an animated PNG, which browsers play.

use vizers::{Animation, Camera, Figure, View};

fn main() -> vizers::Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "space.png".into());
    let t: Vec<f64> = (0..200).map(|i| f64::from(i) / 199.0).collect();
    let turn = |v: &f64| v * 6.0 * std::f64::consts::PI;

    let mut figure = Figure::subplots(1, 1);
    figure.dpi = 100.0;
    let ax = figure.ax(0);
    let x: Vec<f64> = t.iter().map(|v| v * turn(v).cos()).collect();
    let y: Vec<f64> = t.iter().map(|v| v * turn(v).sin()).collect();
    ax.plot3(&x, &y, &t)?.label("шлях");
    let some = |v: &[f64]| v.iter().step_by(10).copied().collect::<Vec<_>>();
    ax.scatter3(some(&x), some(&y), some(&t))?.label("виміри");
    ax.title = "Спіраль".into();
    ax.z.label = "час".into();
    ax.legend();

    Animation::new(figure, 48, 24.0, |figure, frame| {
        let azimuth = -60.0 + 360.0 * frame.index as f64 / frame.count as f64;
        figure.ax(0).view = View::Orbit(Camera {
            azimuth,
            ..Camera::default()
        });
        Ok(())
    })?
    .save(path)
}
