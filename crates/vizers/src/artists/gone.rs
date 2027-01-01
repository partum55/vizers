use super::{Artist, Common, Scope};
use crate::geom::Rect;
use crate::layout::{Chart, Extent, Marks};
use crate::scene::Shape;

/// Stands where an artist was that was taken out.
#[derive(Clone, Debug)]
pub(super) struct Gone(Common);

impl Gone {
    pub fn new() -> Self {
        Self(Common {
            label: String::new(),
            alpha: 0.0,
            zorder: 0.0,
            visible: false,
            series: 0,
        })
    }
}

impl Artist for Gone {
    fn common(&self) -> &Common {
        &self.0
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.0
    }

    fn extent(&self, _: usize, _: Scope, _: &mut Extent) {}

    fn draw(&self, _: &Chart, _: &mut Marks) {}

    fn sample(&self, _: &Chart, _: Rect, _: &mut Vec<Shape>) {}
}
