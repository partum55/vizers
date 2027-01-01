//! Bars that go from one year to the next: `cargo run --release --example growth out.gif`. An `.mp4` needs `--features mp4`.

use vizers::{Figure, Style, Transition};

fn main() -> vizers::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "growth.gif".into());
    let style = Style::named(&args.next().unwrap_or_else(|| "simple".into()))?;
    let state = |year: &str, sales: [i32; 5]| {
        let mut figure = Figure::subplots(1, 1);
        figure.style = style.clone();
        let ax = figure.ax(0);
        ax.bar(["Київ", "Львів", "Одеса", "Дніпро", "Харків"], sales)?;
        ax.title = format!("Продажі, {year}");
        Ok::<_, vizers::Error>(figure)
    };
    Transition::new(vec![
        state("2024", [21, 29, 37, 30, 24])?,
        state("2025", [34, 41, 33, 44, 28])?,
        state("2026", [64, 52, 45, 48, 39])?,
    ])
    .save(path)
}
