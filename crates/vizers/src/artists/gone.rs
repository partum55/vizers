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
            visible: false,
            ..Common::plain(0.0)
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
