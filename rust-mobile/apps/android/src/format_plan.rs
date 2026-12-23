//! Precompute immutable paragraph formatting once, then overlay word colors.
use std::ops::Range;

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UNDERLINE: u8 = 4;
/// A note marker: shown as a link and never read out.
pub const NOTE: u8 = 8;
/// A whole sentence that is not read out, such as the text of a note.
pub const QUIET: u8 = 16;

/// Most visible formatting spans have only a few decoration boundaries.
/// Keep those on the stack, but preserve arbitrary-size paragraphs via spill.
struct Cuts {
    inline: [usize; 32],
    len: usize,
    spill: Option<Vec<usize>>,
}
impl Cuts {
    fn new(start: usize, end: usize) -> Self {
        let mut inline = [0; 32];
        inline[0] = start;
        inline[1] = end;
        Self { inline, len: 2, spill: None }
    }
    fn push(&mut self, value: usize) {
        if let Some(spill) = &mut self.spill { spill.push(value); }
        else if self.len < self.inline.len() {
            self.inline[self.len] = value;
            self.len += 1;
        } else {
            let mut spill = Vec::with_capacity(self.inline.len() * 2);
            spill.extend_from_slice(&self.inline);
            spill.push(value);
            self.spill = Some(spill);
        }
    }
    fn sorted(&mut self) -> &[usize] {
        let cuts = match &mut self.spill {
            Some(spill) => spill.as_mut_slice(),
            None => &mut self.inline[..self.len],
        };
        cuts.sort_unstable();
        cuts
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordPaint { None, Active, Previous }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub range: Range<usize>,
    pub formatting: u8,
    pub word: WordPaint,
    pub spoken: bool,
    pub background: Option<u32>,
    pub sentence_active: bool,
    pub played: bool,
}

#[derive(Clone, Debug)]
pub struct FormatPlan {
    spans: Vec<(Range<usize>, u8)>,
}

impl FormatPlan {
    /// Input ranges are row-local, nonempty UTF-8 boundaries validated by the
    /// row planner. Even unknown styles contribute boundaries, matching the
    /// previous painter's segmentation.
    pub fn new<'a>(len: usize, formats: impl IntoIterator<Item = (&'a Range<usize>, &'a str)>) -> Self {
        let mut events = vec![(0usize, 0usize, 0i64), (len, 0, 0)];
        for (range, kind) in formats {
            if range.start >= range.end || range.end > len {
                debug_assert!(false, "invalid row formatting range");
                continue;
            }
            let kind = match kind { "bold" => 1, "italic" => 2, "underline" => 3, "noteref" => 4, "quiet" => 5, _ => 0 };
            events.push((range.start, kind, 1));
            events.push((range.end, kind, -1));
        }
        events.sort_unstable_by_key(|event| event.0);
        let mut active = [0i64; 6];
        let mut spans = Vec::with_capacity(events.len());
        let mut i = 0;
        while i < events.len() {
            let at = events[i].0;
            while i < events.len() && events[i].0 == at {
                let (_, kind, delta) = events[i];
                active[kind] += delta;
                i += 1;
            }
            if i == events.len() { break; }
            let next = events[i].0;
            if at < next {
                let mut mask = 0;
                if active[1] > 0 { mask |= BOLD; }
                if active[2] > 0 { mask |= ITALIC; }
                if active[3] > 0 { mask |= UNDERLINE; }
                if active[4] > 0 { mask |= NOTE; }
                if active[5] > 0 { mask |= QUIET; }
                spans.push((at..next, mask));
            }
        }
        Self { spans }
    }

    /// Preserve every original formatting boundary and split at either word's
    /// boundaries. Active word decoration wins when the two overlap.
    pub fn for_each_segment(&self, active: Option<&Range<usize>>, previous: Option<&Range<usize>>, spoken: Option<&Range<usize>>, sentence_active: Option<&Range<usize>>, played: &[Range<usize>], backgrounds: &[(Range<usize>, u32)], mut emit: impl FnMut(Segment)) {
        // Most visible rows do not contain either highlighted word. Their
        // precomputed formatting can be emitted directly without building and
        // sorting word-boundary cuts for every formatting span.
        if active.is_none() && previous.is_none() && spoken.is_none() && sentence_active.is_none() && played.is_empty() && backgrounds.is_empty() {
            for (span, formatting) in &self.spans {
                if *formatting != 0 {
                    emit(Segment { range: span.clone(), formatting: *formatting, word: WordPaint::None, spoken: false, background: None, sentence_active: false, played: false });
                }
            }
            return;
        }
        for (span, formatting) in &self.spans {
            let mut cuts = Cuts::new(span.start, span.end);
            for range in [active, previous, spoken, sentence_active].into_iter().flatten() {
                for boundary in [range.start, range.end] {
                    if span.start < boundary && boundary < span.end { cuts.push(boundary); }
                }
            }
            for range in played.iter().chain(backgrounds.iter().map(|(range, _)| range)) {
                for boundary in [range.start, range.end] {
                    if span.start < boundary && boundary < span.end { cuts.push(boundary); }
                }
            }
            for pair in cuts.sorted().windows(2) {
                let range = pair[0]..pair[1];
                if range.is_empty() { continue; }
                let contains = |r: &Range<usize>| r.start <= range.start && r.end >= range.end;
                let word = if active.is_some_and(contains) { WordPaint::Active }
                    else if previous.is_some_and(contains) { WordPaint::Previous }
                    else { WordPaint::None };
                let spoken = spoken.is_some_and(contains) && word != WordPaint::Active;
                let background = backgrounds.iter().find_map(|(r, color)| contains(r).then_some(*color));
                let sentence_active = sentence_active.is_some_and(contains);
                let played = !sentence_active && played.iter().any(contains);
                if *formatting != 0 || word != WordPaint::None || spoken || background.is_some() || sentence_active || played {
                    emit(Segment { range, formatting: *formatting, word, spoken, background, sentence_active, played });
                }
            }
        }
    }

    #[cfg(test)]
    fn segments(&self, active: Option<&Range<usize>>, previous: Option<&Range<usize>>) -> Vec<Segment> {
        let mut out = Vec::new();
        self.for_each_segment(active, previous, None, None, &[], &[], |segment| out.push(segment));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn baseline(len:usize, formats:&[(Range<usize>, &str)], active:Option<&Range<usize>>, previous:Option<&Range<usize>>) -> Vec<Segment> {
        let mut cuts=vec![0,len];
        for (f,_) in formats { cuts.extend([f.start,f.end]); }
        for r in [active,previous].into_iter().flatten() { cuts.extend([r.start,r.end]); }
        cuts.sort_unstable(); cuts.dedup();
        cuts.windows(2).filter_map(|c| {
            let range=c[0]..c[1]; if range.is_empty(){return None;}
            let mut formatting=0;
            for (f,kind) in formats.iter().filter(|(f,_)| f.start<=range.start && f.end>=range.end) {
                let _=f;
                formatting |= match *kind {"bold"=>BOLD,"italic"=>ITALIC,"underline"=>UNDERLINE,_=>0};
            }
            let contains=|r:&Range<usize>|r.start<=range.start&&r.end>=range.end;
            let word=if active.is_some_and(contains){WordPaint::Active}else if previous.is_some_and(contains){WordPaint::Previous}else{WordPaint::None};
            (formatting!=0||word!=WordPaint::None).then_some(Segment{range,formatting,word,spoken:false,background:None,sentence_active:false,played:false})
        }).collect()
    }
    #[test]
    fn overlapping_nested_identical_and_unknown_styles_match() {
        let formats=vec![(0..12,"bold"),(2..9,"italic"),(2..9,"bold"),(4..11,"underline"),(5..8,"unknown")];
        let plan=FormatPlan::new(12,formats.iter().map(|(r,k)|(r,*k)));
        for (a,p) in [(Some(3..7),Some(6..11)),(None,Some(2..9)),(Some(0..12),None),(None,None)] {
            assert_eq!(plan.segments(a.as_ref(),p.as_ref()),baseline(12,&formats,a.as_ref(),p.as_ref()));
        }
    }
    #[test]
    fn deterministic_random_intervals_match_previous_painter() {
        let mut state=42u64;
        let mut next=|| {state=state.wrapping_mul(6364136223846793005).wrapping_add(1);(state>>32) as usize};
        for _ in 0..3000 {
            let len=1+next()%80;
            let n=next()%40;
            let mut formats=Vec::new();
            for _ in 0..n {let a=next()%len;let b=a+1+next()%(len-a);let kind=["bold","italic","underline","unknown"][next()%4];formats.push((a..b,kind));}
            let has_active=next()%2==0; let has_previous=next()%2==0;
            let mut range=|| {let a=next()%len; let b=a+1+next()%(len-a); a..b};
            let active=if has_active {Some(range())}else{None};
            let previous=if has_previous {Some(range())}else{None};
            let plan=FormatPlan::new(len,formats.iter().map(|(r,k)|(r,*k)));
            assert_eq!(plan.segments(active.as_ref(),previous.as_ref()),baseline(len,&formats,active.as_ref(),previous.as_ref()));
        }
    }
    #[test]
    fn spoken_color_preserves_formatting_and_active_word_priority() {
        let formats=vec![(0..8,"bold"),(4..12,"italic")];
        let plan=FormatPlan::new(12,formats.iter().map(|(r,k)|(r,*k)));
        let mut out=Vec::new();
        plan.for_each_segment(Some(&(7..10)), Some(&(5..8)), Some(&(0..8)), None, &[], &[], |s| out.push(s));
        assert!(out.iter().any(|s| s.range == (4..5) && s.spoken && s.formatting == (BOLD | ITALIC)));
        assert!(out.iter().any(|s| s.range == (5..7) && s.spoken && s.word == WordPaint::Previous));
        assert!(out.iter().filter(|s| s.word == WordPaint::Active).all(|s| !s.spoken));
        assert!(out.iter().any(|s| s.range == (10..12) && !s.spoken));
    }
    #[test]
    fn sentence_backgrounds_split_at_format_and_word_boundaries() {
        let formats = [(2..9, "bold")];
        let plan = FormatPlan::new(12, formats.iter().map(|(r, k)| (r, *k)));
        let mut out = Vec::new();
        plan.for_each_segment(Some(&(5..7)), None, Some(&(2..5)), Some(&(2..9)), &[], &[(0..8, 0x123456), (9..12, 0x654321)], |s| out.push(s));
        assert!(out.iter().any(|s| s.range == (2..5) && s.spoken && s.formatting == BOLD && s.background == Some(0x123456)));
        assert!(out.iter().any(|s| s.range == (5..7) && s.word == WordPaint::Active && s.sentence_active && s.background == Some(0x123456)));
        assert!(out.iter().any(|s| s.range == (9..12) && s.background == Some(0x654321)));
        assert!(out.iter().all(|s| s.range.start < s.range.end));
    }
    #[test]
    fn played_sentences_dim_without_overriding_the_active_sentence() {
        let plan = FormatPlan::new(12, std::iter::empty::<(&Range<usize>, &str)>());
        let mut out = Vec::new();
        plan.for_each_segment(Some(&(8..10)), None, None, Some(&(7..12)), &[0..5, 7..12], &[], |s| out.push(s));
        assert!(out.iter().any(|s| s.range == (0..5) && s.played && !s.sentence_active));
        assert!(out.iter().filter(|s| s.sentence_active).all(|s| !s.played));
        assert!(out.iter().any(|s| s.range == (8..10) && s.word == WordPaint::Active));
    }
    #[test]
    fn many_sentence_ranges_spill_without_losing_boundaries() {
        let plan = FormatPlan::new(200, std::iter::empty::<(&Range<usize>, &str)>());
        let backgrounds: Vec<_> = (0..100).map(|i| (i * 2..i * 2 + 1, i as u32)).collect();
        let mut out = Vec::new();
        plan.for_each_segment(None, None, None, None, &[], &backgrounds, |s| out.push(s));
        assert_eq!(out.len(), 100);
        for (index, segment) in out.iter().enumerate() {
            assert_eq!(segment.range, index * 2..index * 2 + 1);
            assert_eq!(segment.background, Some(index as u32));
        }
    }
    #[test]
    fn utf8_offsets_remain_unchanged() {
        let text="cafe\u{301} שלום 👩‍🚀";
        let formats=vec![(0..6,"bold"),(7..15,"italic")];
        let active=Some(7..15);let previous=Some(0..6);
        let plan=FormatPlan::new(text.len(),formats.iter().map(|(r,k)|(r,*k)));
        assert_eq!(plan.segments(active.as_ref(),previous.as_ref()),baseline(text.len(),&formats,active.as_ref(),previous.as_ref()));
    }
}
