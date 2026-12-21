//! Bound cover work to the visible part of the desktop library, with overscan.
pub const WINDOW: usize = 64;
const STEP: usize = 16;

pub fn start(top_child: usize, header_children: usize, books: usize) -> usize {
    let first = top_child.saturating_sub(header_children).min(books);
    (first.saturating_sub(STEP) / STEP * STEP).min(books.saturating_sub(WINDOW))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_visible_region_in_a_bounded_window() {
        assert_eq!(start(0, 2, 200), 0);
        assert_eq!(start(45, 2, 200), 16);
        assert_eq!(start(usize::MAX, 2, 200), 136);
        assert_eq!(start(100, 2, 5), 0);
    }
}
