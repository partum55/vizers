//! What a chart says about itself, under matplotlib's names. All of it is in public fields too: `ax.title = "...".into()` is
//! the same as `ax.set_title("...")`.

use crate::axes::{Align, Axes};
use crate::axis::{Axis, End};
use crate::data::Data;
use crate::error::{Error, Result};
use crate::legend::Legend;
use crate::space::{Camera, View};
use crate::ticks::find::Ticks;

impl Axis {
    /// Ends the axis here. What is `None` stays as it was. If the first end is the greater one, the axis goes the other way.
    pub fn set_limits(&mut self, first: Option<f64>, last: Option<f64>) -> &mut Self {
        if first.is_some() && last.is_some() {
            self.inverted = false;
        }
        // The ends of an axis that is turned round change places when it is drawn.
        let (first, last) = if self.inverted {
            (last, first)
        } else {
            (first, last)
        };
        self.limits = (first.or(self.limits.0), last.or(self.limits.1));
        self
    }

    /// Lets both ends follow the data again. An axis that was turned round stays so.
    pub fn follow(&mut self) -> &mut Self {
        if let (Some(first), Some(last)) = self.limits {
            self.inverted ^= first > last;
        }
        self.limits = (None, None);
        self
    }

    /// Turns the axis round. It still follows the data.
    pub fn invert(&mut self) -> &mut Self {
        self.inverted = !self.inverted;
        self
    }

    /// Whether the greater numbers are at the left, or below.
    pub fn is_inverted(&self) -> bool {
        let turned = matches!(self.limits, (Some(a), Some(b)) if a > b);
        turned != self.inverted
    }

    pub fn set_inverted(&mut self, inverted: bool) -> &mut Self {
        if self.is_inverted() != inverted {
            self.invert();
        }
        self
    }

    /// The least and the greatest number that it shows, whichever way it goes. What is `None` stays as it was.
    pub fn set_bounds(&mut self, least: Option<f64>, most: Option<f64>) -> &mut Self {
        let inverted = self.is_inverted();
        let (first, last) = match self.limits {
            (Some(a), Some(b)) if a > b => (Some(b), Some(a)),
            limits => limits,
        };
        (self.limits, self.inverted) = ((least.or(first), most.or(last)), inverted);
        self
    }

    /// Marks at these values.
    pub fn set_ticks(&mut self, at: impl Into<Data>) -> &mut Self {
        self.ticks = Ticks::At(self.place(at.into()));
        self
    }

    /// Marks at these values, with words in place of the numbers.
    pub fn set_ticks_named<S: Into<String>>(
        &mut self,
        at: impl Into<Data>,
        names: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let at = self.place(at.into());
        let names: Vec<String> = names.into_iter().map(Into::into).collect();
        if at.len() != names.len() {
            return Err(Error::value(format!(
                "{} ticks and {} labels",
                at.len(),
                names.len()
            )));
        }
        self.ticks = Ticks::Named(at, names);
        Ok(self)
    }
}

/// The same function for `x`, `y` and `z`.
macro_rules! each_axis {
    ($($axis:ident $i:literal: $label:ident $limits:ident $ticks:ident $names:ident $invert:ident $inverted:ident $bounds:ident $letter:literal;)*) => {$(
        #[doc = concat!("What `", $letter, "` is.")]
        pub fn $label(&mut self, label: impl Into<String>) -> &mut Self {
            self.$axis.label = label.into();
            self
        }

        #[doc = concat!("Ends the `", $letter, "` axis: `ax.", stringify!($limits), "(0.0, 10.0)`. `None` leaves an end as it is, \
            at the data at first. A date is an end too.")]
        pub fn $limits(
            &mut self,
            first: impl Into<End>,
            last: impl Into<End>,
        ) -> &mut Self {
            self.$axis.set_limits(first.into().0, last.into().0);
            self
        }

        #[doc = concat!("Marks along `", $letter, "` at these values.")]
        pub fn $ticks(&mut self, at: impl Into<Data>) -> &mut Self {
            self.$axis.set_ticks(at);
            self
        }

        #[doc = concat!("Words in place of the numbers at the marks along `", $letter, "`, which were set before or belong to the \
            boxes or violins of the chart.")]
        pub fn $names<S: Into<String>>(
            &mut self,
            names: impl IntoIterator<Item = S>,
        ) -> Result<&mut Self> {
            self.set_tick_labels($i, names)
        }

        #[doc = concat!("Turns the `", $letter, "` axis round.")]
        pub fn $invert(&mut self) -> &mut Self {
            self.$axis.invert();
            self
        }

        #[doc = concat!("Whether the greater numbers of `", $letter, "` come first.")]
        pub fn $inverted(&mut self, inverted: bool) -> &mut Self {
            self.$axis.set_inverted(inverted);
            self
        }

        #[doc = concat!("The least and the greatest number of `", $letter, "` that are shown, whichever way the axis goes.")]
        pub fn $bounds(
            &mut self,
            least: impl Into<Option<f64>>,
            most: impl Into<Option<f64>>,
        ) -> &mut Self {
            self.$axis.set_bounds(least.into(), most.into());
            self
        }
    )*};
}

impl Axes {
    each_axis! {
        x 0: set_xlabel set_xlim set_xticks set_xticklabels invert_xaxis set_xinverted set_xbound "x";
        y 1: set_ylabel set_ylim set_yticks set_yticklabels invert_yaxis set_yinverted set_ybound "y";
        z 2: set_zlabel set_zlim set_zticks set_zticklabels invert_zaxis set_zinverted set_zbound "z";
    }

    /// The title, at the left.
    pub fn set_title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = title.into();
        self
    }

    /// The axis in this direction: 0, 1 or 2.
    pub fn axis_mut(&mut self, i: usize) -> &mut Axis {
        match i {
            0 => &mut self.x,
            1 => &mut self.y,
            _ => &mut self.z,
        }
    }

    /// Words in place of the numbers at the marks of an axis: 0, 1 or 2.
    pub fn set_tick_labels<S: Into<String>>(
        &mut self,
        i: usize,
        names: impl IntoIterator<Item = S>,
    ) -> Result<&mut Self> {
        let names: Vec<String> = names.into_iter().map(Into::into).collect();
        let at = match &self.axis(i).ticks {
            Ticks::At(at) | Ticks::Named(at, _) => at.clone(),
            _ => self.group_ticks(i).into_iter().map(|t| t.0).collect(),
        };
        if at.is_empty() && !names.is_empty() {
            return Err(Error::value("set the ticks before their labels"));
        }
        self.axis_mut(i).set_ticks_named(at, names)?;
        Ok(self)
    }

    /// Draws or hides the lines behind the marks, along all axes.
    pub fn grid(&mut self, shown: bool) -> &mut Self {
        for i in 0..3 {
            self.axis_mut(i).grid = Some(shown);
        }
        self
    }

    /// Leaves out the axes, their words and the grid.
    pub fn set_axis_off(&mut self) -> &mut Self {
        self.hide_axes = true;
        self
    }

    pub fn set_axis_on(&mut self) -> &mut Self {
        self.hide_axes = false;
        self
    }

    /// How long one unit of `y` is, in units of `x`: 1 makes circles round, and `None` fills the room that there is.
    pub fn set_aspect(&mut self, aspect: impl Into<Option<f64>>) -> &mut Self {
        self.aspect = aspect.into();
        self
    }

    /// Names the series inside the chart, at one of matplotlib's places such as `"upper right"`. `"best"` is above the chart,
    /// as [`legend`](Self::legend) has it.
    pub fn legend_at(&mut self, place: &str) -> Result<&mut Legend> {
        Ok(self.legend.insert(Legend::named(place)?))
    }

    /// The camera of a chart in space. The axes become a 3D chart if they were flat.
    pub fn camera(&mut self) -> &mut Camera {
        if !matches!(self.view, View::Orbit(_)) {
            self.view = View::Orbit(Camera::default());
        }
        match &mut self.view {
            View::Orbit(camera) => camera,
            _ => unreachable!("it was just turned"),
        }
    }

    /// Puts the camera so many degrees over the floor and around it.
    pub fn view_init(&mut self, elevation: f64, azimuth: f64) -> Result<&mut Self> {
        if !elevation.is_finite() || !azimuth.is_finite() {
            return Err(Error::value("elev and azim are numbers of degrees"));
        }
        let camera = self.camera();
        (camera.elevation, camera.azimuth) = (elevation, azimuth);
        Ok(self)
    }

    /// How long the sides of the box are beside each other: `[1.0, 1.0, 1.0]` is a cube.
    pub fn set_box_aspect(&mut self, sides: [f64; 3]) -> Result<&mut Self> {
        if !sides.iter().all(|s| s.is_finite() && *s > 0.0) {
            return Err(Error::value(
                "the sides of the box are three numbers over zero",
            ));
        }
        self.camera().sides = sides;
        Ok(self)
    }
}

impl Legend {
    /// A place by matplotlib's name for it.
    pub fn named(place: &str) -> Result<Self> {
        use Align::{Center, Left, Right};
        // Down the chart, the top is where it starts.
        let corner = match place {
            "best" => return Ok(Self::default()),
            "upper left" => (Left, Left),
            "upper center" => (Center, Left),
            "upper right" => (Right, Left),
            "center left" => (Left, Center),
            "center" => (Center, Center),
            "center right" | "right" => (Right, Center),
            "lower left" => (Left, Right),
            "lower center" => (Center, Right),
            "lower right" => (Right, Right),
            _ => {
                return Err(Error::value(format!(
                    "vizers has no place {place:?} for a legend: take 'best', 'center', or 'upper', 'center' or 'lower' with \
                     'left', 'center' or 'right'"
                )));
            }
        };
        Ok(Self {
            inside: Some(corner),
            ..Self::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Figure;

    #[test]
    fn an_axis_that_is_turned_round_still_follows_the_data() {
        let mut f = Figure::subplots(1, 1);
        f.ax(0).plot([0, 10], [0, 10]).unwrap();
        let before = f.ends()[0][0];
        f.ax(0).invert_xaxis();
        assert_eq!(f.ends()[0][0], (before.1, before.0));
        f.ax(0).plot([0, 100], [0, 10]).unwrap();
        assert_eq!(f.ends()[0][0], (102.0, -2.0));
        // The first end is the left one, whichever way the axis goes.
        f.ax(0).set_xlim(50.0, None);
        assert_eq!(f.ends()[0][0], (50.0, -2.0));
        f.ax(0).set_xlim(1.0, 2.0);
        assert_eq!(f.ends()[0][0], (1.0, 2.0));
        f.ax(0).set_xlim(None, 3.0);
        assert_eq!(f.ends()[0][0], (1.0, 3.0));
    }

    #[test]
    fn bounds_keep_the_way_that_an_axis_goes() {
        let mut f = Figure::subplots(1, 1);
        let ends = |f: &Figure| f.ends()[0][0];
        f.ax(0).plot([0, 10], [0, 10]).unwrap();
        f.ax(0).set_xlim(8.0, 2.0);
        assert!(f.ax(0).x.is_inverted());
        f.ax(0).set_xbound(1.0, None);
        assert_eq!(ends(&f), (8.0, 1.0));
        f.ax(0).set_xinverted(false);
        assert_eq!(ends(&f), (1.0, 8.0));
        f.ax(0).set_xinverted(true).set_xbound(0.0, 5.0);
        assert_eq!(ends(&f), (5.0, 0.0));
        f.ax(0).set_xinverted(true);
        assert_eq!(ends(&f), (5.0, 0.0));
    }

    #[test]
    fn names_need_a_place() {
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        assert!(ax.set_xticklabels(["a"]).is_err());
        ax.set_xticks([1.0, 2.0]);
        assert!(ax.set_xticklabels(["a"]).is_err());
        ax.set_xticklabels(["a", "b"]).unwrap();
        // Boxes bring places of their own.
        let mut f = Figure::subplots(1, 1);
        let ax = f.ax(0);
        ax.boxplot(vec![vec![1.0, 2.0], vec![3.0, 4.0]]).unwrap();
        ax.set_xticklabels(["a", "b"]).unwrap();
        let named = Ticks::Named(vec![1.0, 2.0], vec!["a".into(), "b".into()]);
        assert_eq!(ax.x.ticks, named);
    }

    #[test]
    fn places_of_a_legend() {
        let mut f = Figure::subplots(1, 1);
        assert!(f.ax(0).legend_at("somewhere").is_err());
        let at = f.ax(0).legend_at("upper right").unwrap().inside;
        assert_eq!(at, Some((Align::Right, Align::Left)));
    }
}
