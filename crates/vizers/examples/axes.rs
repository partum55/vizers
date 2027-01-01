//! Scales, dates, a second axis and a polar chart: `cargo run --release --example axes out.png`.

use vizers::{Date, Figure, Output, Style, Warp};

fn main() -> vizers::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "axes.png".into());
    let mut figure = Figure::subplots(2, 3);
    figure.style = Style::named(&args.next().unwrap_or_else(|| "simple".into()))?;
    figure.size = (14.0, 8.0);

    let n: Vec<f64> = (0..60).map(|i| 10f64.powf(f64::from(i) / 12.0)).collect();
    let ax = figure.ax(0);
    ax.log_log();
    ax.plot(
        &n,
        n.iter()
            .map(|n| n * n.log2() * 2e-3 + 0.01)
            .collect::<Vec<_>>(),
    )?
    .common
    .label = "злиттям".into();
    ax.plot(
        &n,
        n.iter().map(|n| n * n * 1e-4 + 0.01).collect::<Vec<_>>(),
    )?
    .common
    .label = "вставкою".into();
    ax.title = "Час сортування, мс".into();
    ax.legend();

    let days: Vec<Date> = (0..400)
        .map(|i| Date::from_days(20000.0 + f64::from(i)))
        .collect();
    let warm = |i: i32| 9.0 - 13.0 * (f64::from(i - 80) / 58.0).cos() + f64::from(i % 7);
    let ax = figure.ax(1);
    ax.plot(&days, (0..400).map(warm).collect::<Vec<_>>())?;
    ax.title = "Температура у Львові, °C".into();
    let fahrenheit = figure.second_y(1, Warp::new(|c| c * 1.8 + 32.0, |f| (f - 32.0) / 1.8))?;
    figure.axes[fahrenheit].y.label = "°F".into();

    let months: Vec<Date> = (1..=8)
        .map(|m| Date::new(2026, m, 1))
        .collect::<Result<_, _>>()?;
    figure
        .ax(2)
        .bar(&months, [31, 42, 38, 51, 64, 58, 71, 83])?
        .common
        .label = "дохід".into();
    figure.ax(2).title = "Дохід і клієнти".into();
    figure.ax(2).legend();
    let twin = figure.twin_x(2)?;
    let ax = figure.ax(twin);
    ax.plot(&months, [820, 940, 1010, 1230, 1180, 1420, 1610, 1740])?
        .common
        .label = "клієнти".into();
    ax.legend();

    let turn: Vec<f64> = (0..=400)
        .map(|i| f64::from(i) * std::f64::consts::TAU / 400.0)
        .collect();
    let ax = figure.ax(3);
    ax.polar();
    ax.plot(
        &turn,
        turn.iter()
            .map(|t| 1.0 + 0.8 * (5.0 * t).cos())
            .collect::<Vec<_>>(),
    )?;

    let ax = figure.ax(4);
    ax.polar();
    let from: Vec<f64> = (0..12)
        .map(|i| f64::from(i) * std::f64::consts::TAU / 12.0)
        .collect();
    ax.bar(
        &from,
        [3.0, 4.0, 7.0, 5.0, 2.0, 1.0, 2.0, 4.0, 8.0, 9.0, 6.0, 4.0],
    )?;

    let ax = figure.ax(5);
    ax.y.log();
    ax.bar(
        ["вірус", "клітина", "мураха", "людина", "кит"],
        [1e-7, 1e-5, 3e-3, 1.8, 30.0],
    )?;
    ax.title = "Розмір, м".into();
    figure.save_as(path, &Output::new().paper().dpi(100.0))
}
