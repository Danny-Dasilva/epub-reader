//! Keeps the spoken line at its resting place, one frame at a time.
use std::{cell::Cell, rc::Rc, time::Instant};

use gpui_kit::gpui;
use gpui::{px, ListState};

use crate::reading_follow::Glide;

#[derive(Default)]
pub struct FollowScroll {
    /// Distance from the place being read to its resting place, and the line
    /// height, set while painting.
    distance: Rc<Cell<Option<(f32, f32)>>>,
    /// The last of those, and what the glide has moved since. Less than one
    /// screen pixel is not worth drawing, so it waits for the next frame.
    measured: Option<(f32, f32)>,
    pending: f32,
    glide: Glide,
    scheduled: bool,
    /// Scroll position while heading for a row that is not laid out yet.
    heading_from: Option<(usize, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// Nothing to do until the next render.
    Rest,
    /// Call `frame` again on the next frame, without drawing.
    Wait,
    /// The list moved and has to be drawn.
    Draw,
}

impl FollowScroll {
    /// Call while rendering. True when a frame callback has to be scheduled.
    pub fn schedule(&mut self, following: bool) -> bool {
        self.distance.set(None);
        following && !std::mem::replace(&mut self.scheduled, true)
    }

    /// The row holding the spoken line reports its distance here.
    pub fn distance(&self) -> Rc<Cell<Option<(f32, f32)>>> { self.distance.clone() }

    /// The frame callback. `scale` is the number of screen pixels in a pixel.
    pub fn frame(&mut self, list: &ListState, following: bool, row: Option<usize>, animate: bool, scale: f32) -> Frame {
        self.scheduled = false;
        if let Some(painted) = self.distance.take() { self.measured = Some(painted); }
        let measured = self.measured.filter(|_| following)
            .or_else(|| row.filter(|_| following).and_then(|row| self.distance_to_row(list, row)));
        let step = measured.and_then(|(distance, line)|
            self.glide.step(distance - self.pending, line, Instant::now(), animate));
        let Some(step) = step else {
            if measured.is_none() { self.glide.stop(); self.heading_from = None; }
            self.measured = None;
            self.pending = 0.;
            return Frame::Rest;
        };
        self.pending += step;
        if self.pending.abs() * scale < 1. {
            self.measured = measured;
            self.scheduled = true;
            return Frame::Wait;
        }
        list.scroll_by(px(std::mem::take(&mut self.pending)));
        self.measured = None;
        Frame::Draw
    }

    /// An image can keep the next row off the screen. Head for it until it is
    /// painted, and give up once the list no longer moves.
    fn distance_to_row(&mut self, list: &ListState, row: usize) -> Option<(f32, f32)> {
        const LINE: f32 = 40.;
        let viewport = list.viewport_bounds();
        if let Some(bounds) = list.bounds_for_item(row) {
            return Some((f32::from(bounds.top() - viewport.center().y), LINE));
        }
        let top = list.logical_scroll_top();
        let from = (top.item_ix, f32::from(top.offset_in_item));
        if self.heading_from.replace(from) == Some(from) { return None; }
        self.glide.keep_going();
        let height = f32::from(viewport.size.height);
        Some((if row < top.item_ix { -height } else { height }, LINE))
    }
}
