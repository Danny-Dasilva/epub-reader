//! Piecewise mapping from independently established audio-frame anchors.
//!
//! A speed ratio or Sonic's buffered input/output counts are not anchors:
//! neither proves which source frame produced a particular output frame. The
//! caller must only insert validated correspondences from its timing method.
use std::{collections::VecDeque, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor { pub source: u64, pub output: u64 }

#[derive(Debug, PartialEq, Eq)]
pub enum MapError { NonMonotonic, Capacity, InvalidRange }

pub struct FrameMap { anchors: VecDeque<Anchor>, capacity: usize, max_source_gap: u64, max_output_gap: u64 }

impl FrameMap {
    pub fn new(capacity: usize, max_source_gap: u64, max_output_gap: u64) -> Option<Self> {
        (capacity >= 2 && max_source_gap > 0 && max_output_gap > 0).then(||
            Self { anchors: VecDeque::new(), capacity, max_source_gap, max_output_gap })
    }

    /// Never silently drop anchors still needed by the presentation clock.
    pub fn push(&mut self, anchor: Anchor) -> Result<(), MapError> {
        if self.anchors.back().is_some_and(|last|
            anchor.source <= last.source || anchor.output <= last.output) {
            return Err(MapError::NonMonotonic);
        }
        if self.anchors.len() == self.capacity { return Err(MapError::Capacity); }
        self.anchors.push_back(anchor);
        Ok(())
    }

    fn interpolate(value: u64, start: u64, end: u64, mapped_start: u64, mapped_end: u64) -> u64 {
        let offset = u128::from(value - start) * u128::from(mapped_end - mapped_start) / u128::from(end - start);
        mapped_start + offset as u64
    }

    fn supported_gap(&self, left: Anchor, right: Anchor) -> bool {
        right.source - left.source <= self.max_source_gap && right.output - left.output <= self.max_output_gap
    }

    /// No extrapolation: unknown output frames must not move a highlight.
    pub fn source_at_output(&self, output: u64) -> Option<u64> {
        let first = *self.anchors.front()?;
        if output == first.output { return Some(first.source); }
        let mut previous = first;
        for &next in self.anchors.iter().skip(1) {
            if output <= next.output {
                if output == next.output { return Some(next.source); }
                return (output >= previous.output && self.supported_gap(previous, next)).then(||
                    Self::interpolate(output, previous.output, next.output, previous.source, next.source));
            }
            previous = next;
        }
        None
    }

    pub fn output_at_source(&self, source: u64) -> Option<u64> {
        let first = *self.anchors.front()?;
        if source == first.source { return Some(first.output); }
        let mut previous = first;
        for &next in self.anchors.iter().skip(1) {
            if source <= next.source {
                if source == next.source { return Some(next.output); }
                return (source >= previous.source && self.supported_gap(previous, next)).then(||
                    Self::interpolate(source, previous.source, next.source, previous.output, next.output));
            }
            previous = next;
        }
        None
    }

    /// Half-open spans are exposed only if both ends are established and the
    /// mapped span remains nonempty after integer rounding.
    pub fn output_range(&self, source: Range<u64>) -> Result<Option<Range<u64>>, MapError> {
        if source.start >= source.end { return Err(MapError::InvalidRange); }
        let Some(start) = self.output_at_source(source.start) else { return Ok(None); };
        let Some(end) = self.output_at_source(source.end) else { return Ok(None); };
        let mut previous = *self.anchors.front().expect("mapped endpoints require anchors");
        for &next in self.anchors.iter().skip(1) {
            if previous.source < source.end && next.source > source.start && !self.supported_gap(previous, next) {
                return Ok(None);
            }
            previous = next;
        }
        Ok((start < end).then_some(start..end))
    }

    /// Retain the anchor immediately before the observed output so a current
    /// position remains interpolable. Old, unpresented anchors are never pruned.
    pub fn prune_presented(&mut self, output: u64) {
        while self.anchors.len() > 2 && self.anchors.get(1).is_some_and(|anchor| anchor.output <= output) {
            self.anchors.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_piecewise_without_guessing_past_observed_anchors() {
        let mut map = FrameMap::new(4, 100, 100).unwrap();
        for anchor in [Anchor { source: 0, output: 0 }, Anchor { source: 100, output: 80 },
                       Anchor { source: 200, output: 130 }] { map.push(anchor).unwrap(); }
        assert_eq!(map.source_at_output(40), Some(50));
        assert_eq!(map.source_at_output(105), Some(150));
        assert_eq!(map.output_at_source(150), Some(105));
        assert_eq!(map.output_range(50..150), Ok(Some(40..105)));
        assert_eq!(map.source_at_output(131), None);
        assert_eq!(map.output_range(150..201), Ok(None));
        assert_eq!(map.output_range(20..20), Err(MapError::InvalidRange));
    }

    #[test]
    fn rejects_regression_and_full_capacity_until_safe_pruning() {
        let mut map = FrameMap::new(3, 10, 5).unwrap();
        for i in 0..3 { map.push(Anchor { source: i * 10, output: i * 5 }).unwrap(); }
        assert_eq!(map.push(Anchor { source: 21, output: 10 }), Err(MapError::NonMonotonic));
        assert_eq!(map.push(Anchor { source: 30, output: 15 }), Err(MapError::Capacity));
        map.prune_presented(4);
        assert_eq!(map.push(Anchor { source: 30, output: 15 }), Err(MapError::Capacity));
        map.prune_presented(5);
        map.push(Anchor { source: 30, output: 15 }).unwrap();
        assert_eq!(map.source_at_output(4), None);
        assert_eq!(map.source_at_output(5), Some(10));
    }

    #[test]
    fn interpolation_handles_large_frame_indices_without_overflow() {
        let mut map = FrameMap::new(2, u64::MAX, u64::MAX).unwrap();
        map.push(Anchor { source: 0, output: 0 }).unwrap();
        map.push(Anchor { source: u64::MAX, output: u64::MAX - 1 }).unwrap();
        assert!(map.source_at_output(u64::MAX / 2).is_some());
        assert!(map.output_at_source(u64::MAX / 2).is_some());
        assert!(FrameMap::new(1, 1, 1).is_none());
        assert!(FrameMap::new(2, 0, 1).is_none());
    }

    #[test]
    fn sparse_anchors_do_not_imply_an_accurate_intervening_span() {
        let mut map = FrameMap::new(4, 20, 20).unwrap();
        for anchor in [Anchor { source: 0, output: 0 }, Anchor { source: 10, output: 10 },
                       Anchor { source: 100, output: 100 }, Anchor { source: 110, output: 110 }] {
            map.push(anchor).unwrap();
        }
        assert_eq!(map.output_at_source(50), None);
        assert_eq!(map.source_at_output(50), None);
        assert_eq!(map.output_at_source(100), Some(100));
        assert_eq!(map.output_range(5..105), Ok(None));
        assert_eq!(map.output_range(100..110), Ok(Some(100..110)));
    }
}
