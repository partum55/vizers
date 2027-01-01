/// One axis of an axes: what it is called, where it ends and what is written along it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Axis {
    pub label: String,
    /// The ends; what is `None` follows the data. The first may be the greater one, which turns the axis round.
    pub limits: (Option<f64>, Option<f64>),
    /// Whether the two ends change places.
    pub inverted: bool,
    pub ticks: Ticks,
    /// Degrees that the words at the ticks are turned by; `None` turns long names by themselves.
    pub rotation: Option<f64>,
    /// Whether anything is written at the ticks.
    pub hide_labels: bool,
    /// Lines across the chart at the ticks; `None` leaves it to the style.
    pub grid: Option<bool>,
    /// The names that stand at 0, 1, 2, ... if this is an axis of names.
    pub names: Vec<String>,
}

/// Where the marks along an axis are.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ticks {
    /// At round numbers, or at every name.
    #[default]
    Auto,
    At(Vec<f64>),
    /// With these words in place of the numbers.
    Named(Vec<f64>, Vec<String>),
}

impl Axis {
    /// Where a name stands. A new one goes to the end.
    pub fn place_of(&mut self, name: &str) -> f64 {
        let i = self
            .names
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| {
                self.names.push(name.into());
                self.names.len() - 1
            });
        i as f64
    }
}
