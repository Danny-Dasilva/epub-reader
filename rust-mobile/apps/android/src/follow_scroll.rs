//! Keeps the spoken line at its resting place, one frame at a time.
use std::{cell::Cell, rc::Rc, time::Instant};

use gpui_kit::gpui;
use gpui::{px, ListState};

use crate::reading_follow::Glide;

#[derive(Default)]
pub struct FollowScroll {
    /// Distance from the spoken line to its resting place, set while painting.
    distance: Rc<Cell<Option<f32>>>,
    glide: Glide,
    scheduled: bool,
    /// Scroll position while heading for a row that is not laid out yet.
    heading_from: Option<(usize, f32)>,
}

impl FollowScroll {
    /// Call while rendering. True when a frame callback has to be scheduled.
    pub fn schedule(&mut self, following: bool) -> bool {
        self.distance.set(None);
        following && !std::mem::replace(&mut self.scheduled, true)
    }

    /// The row holding the spoken line reports its distance here.
    pub fn distance(&self) -> Rc<Cell<Option<f32>>> { self.distance.clone() }

    /// The frame callback. True when the list moved and has to be drawn again.
    pub fn frame(&mut self, list: &ListState, following: bool, row: Option<usize>, animate: bool) -> bool {
        self.scheduled = false;
        let distance = self.distance.take().filter(|_| following)
            .or_else(|| row.filter(|_| following).and_then(|row| self.distance_to_row(list, row)));
        let Some(distance) = distance else {
            self.glide.stop();
            self.heading_from = None;
            return false;
        };
        let step = self.glide.step(distance, Instant::now(), animate);
        if let Some(step) = step { list.scroll_by(px(step)); }
        step.is_some()
    }

    /// An image can keep the next row off the screen. Head for it until it is
    /// painted, and give up once the list no longer moves.
    fn distance_to_row(&mut self, list: &ListState, row: usize) -> Option<f32> {
        let viewport = list.viewport_bounds();
        if let Some(bounds) = list.bounds_for_item(row) {
            return Some(f32::from(bounds.top() - viewport.center().y));
        }
        let top = list.logical_scroll_top();
        let from = (top.item_ix, f32::from(top.offset_in_item));
        if self.heading_from.replace(from) == Some(from) { return None; }
        self.glide.keep_going();
        let height = f32::from(viewport.size.height);
        Some(if row < top.item_ix { -height } else { height })
    }
}
