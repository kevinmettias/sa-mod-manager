//! The colours that lie on the ground of the world: who holds which part of a city, what is
//! closed, and what nobody has been to. They are painted anew only when one of them changes.

use std::sync::Arc;

use sa_mod_manager_world_flight::GroundPaint;

use super::super::map_closed::ClosedShape;
use super::super::map_overlays::{TurfShape, UnseenGround};

/// What is to be seen on the ground, each only when it is switched on.
#[derive(Clone, Default)]
pub(crate) struct GroundColors
{
    pub(crate) turf: Option<Arc<Vec<TurfShape>>>,
    pub(crate) closed: Option<Arc<Vec<ClosedShape>>>,
    pub(crate) unseen: Option<Arc<UnseenGround>>,
}

#[derive(Default)]
pub(crate) struct PaintedGround
{
    of: GroundColors,
    paint: Option<Arc<GroundPaint>>,
}

fn is_same<T>(one: Option<&Arc<T>>, other: Option<&Arc<T>>) -> bool
{
    return match (one, other)
    {
        (Some(one), Some(other)) => Arc::ptr_eq(one, other),
        (one, other) => one.is_none() && other.is_none(),
    };
}

impl GroundColors
{
    fn is_as(&self, other: &Self) -> bool
    {
        return is_same(self.turf.as_ref(), other.turf.as_ref()) && is_same(self.closed.as_ref(), other.closed.as_ref()) && is_same(self.unseen.as_ref(), other.unseen.as_ref());
    }

    fn is_empty(&self) -> bool
    {
        return self.is_as(&Self::default());
    }
}

impl PaintedGround
{
    /// The paint for these colours; `make` paints it when they are others than before.
    pub(crate) fn of(&mut self, colors: &GroundColors, make: impl FnOnce(&GroundColors) -> GroundPaint) -> Option<Arc<GroundPaint>>
    {
        if !self.of.is_as(colors)
        {
            self.paint = (!colors.is_empty()).then(|| return Arc::new(make(colors)));
            self.of = colors.clone();
        }
        return self.paint.clone();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn it_is_painted_once_for_the_same_colours_and_not_at_all_without_any()
    {
        let mut ground = PaintedGround::default();
        let mut times = 0;
        let mut paint = |colors: &GroundColors| {
            return ground.of(colors, |_| {
                times += 1;
                return GroundPaint::over([0.0; 2], [1.0; 2]);
            });
        };
        assert!(paint(&GroundColors::default()).is_none());
        let colors = GroundColors { turf: Some(Arc::default()), ..GroundColors::default() };
        let first = paint(&colors).expect("it is painted");
        assert!(Arc::ptr_eq(&first, &paint(&colors).expect("it is there")));
        let others = GroundColors { turf: Some(Arc::default()), ..GroundColors::default() };
        assert!(!Arc::ptr_eq(&first, &paint(&others).expect("another save has other ground")));
        assert!(paint(&GroundColors::default()).is_none());
        assert_eq!(times, 2);
    }
}
