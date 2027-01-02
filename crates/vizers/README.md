# vizers

Charts for presentations behind matplotlib's names, in pure Rust.

```rust
use vizers::{Figure, Style};

# fn main() -> vizers::Result<()> {
let mut figure = Figure::subplots(1, 1);
let ax = figure.ax(0);
ax.plot([1, 2, 3, 4], [12, 18, 27, 64])?.label("Дохід");
ax.plot([1, 2, 3, 4], [20, 24, 29, 41])?.label("Витрати");
ax.title = "Дохід обігнав витрати".into();
ax.legend();

let svg = figure.scene().to_svg();
let dark = figure.scene_in(&Style::dark()).to_png(200.0)?;
# assert!(svg.starts_with("<svg") && !dark.is_empty());
# Ok(())
# }
```

Moving charts are made by `Animation` and `Transition`, and saved as `.gif`, `.mp4`, animated `.png` or `.html`.

Write a file with `figure.save("chart.pdf")?`: the ending says whether it is PDF, SVG, PNG, EPS, JPEG, TIFF or WebP. With the
feature `window`, `figure.show()?` opens one to zoom in, and to turn charts in space. `Settings` has matplotlib's `rcParams`, and
reads styles from files. A table is a chart
in one line: `table.vizers().line("month", "sold")?.by("city")?.save("chart.png")?`, for `Columns` of your own and, with the feature
`polars`, for a `DataFrame`. The
[repository](https://github.com/partum55/vizers) has the Python package, the styles and what works so far.

The built-in font is [Inter](https://github.com/rsms/inter), under the
[SIL Open Font License](https://github.com/partum55/vizers/blob/main/crates/vizers/fonts/OFL.txt).
