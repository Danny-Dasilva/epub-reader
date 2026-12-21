//! Reader colors matched to the web theme, with readable secondary text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme { Dark, Sepia, Light }

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: u32, pub text: u32, pub muted: u32, pub heading: u32, pub border: u32,
    pub quote: u32, pub accent: u32, pub bar: u32, pub sheet: u32, pub button: u32,
    pub button_text: u32, pub highlight: u32,
    pub selected_text: u32,
}

#[derive(Clone, Copy)]
pub struct TimelineColors {
    pub played: u32,
    pub current: u32,
    pub timed: u32,
    pub retained: u32,
    pub queued: u32,
    pub partly_sent: u32,
    pub preparing: u32,
    pub waiting: u32,
    pub unavailable: u32,
    pub checking: u32,
    pub prepared_earlier: u32,
    pub pending: u32,
}

pub struct TimelineStatColors {
    pub tts: u32,
    pub stt: u32,
    pub book: u32,
}

fn composite(fg: u32, bg: u32, alpha: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let a = ((fg >> shift) & 255) as f32;
        let b = ((bg >> shift) & 255) as f32;
        out | (((a * alpha + b * (1. - alpha)).round() as u32) << shift)
    })
}

impl Theme {
    pub fn from_name(value: &str) -> Self {
        match value { "sepia" => Self::Sepia, "light" => Self::Light, _ => Self::Dark }
    }
    pub fn name(self) -> &'static str {
        match self { Self::Dark => "dark", Self::Sepia => "sepia", Self::Light => "light" }
    }
    pub fn label(self) -> &'static str {
        match self { Self::Dark => "Dark", Self::Sepia => "Sepia", Self::Light => "Light" }
    }
    pub fn next(self) -> Self {
        match self { Self::Dark => Self::Sepia, Self::Sepia => Self::Light, Self::Light => Self::Dark }
    }
    pub fn palette(self) -> Palette {
        match self {
            Self::Dark => Palette { background: 0x0a0a0a, text: 0xe5e5e5, muted: 0xa3a3a3,
                heading: 0xe5e5e5, border: 0x262626, quote: 0xb5b5b5, accent: 0xa855f7, bar: 0x141414, sheet: 0x1a1a1a,
                button: 0xe5e5e5, button_text: 0x0a0a0a, highlight: 0x592f81, selected_text: 0x0a0a0a },
            Self::Sepia => Palette { background: 0xf5ede3, text: 0x1a1612, muted: 0x5c534a,
                heading: 0x1a1612, border: 0xd4c4a8, quote: 0x5c534a, accent: 0x7437a3, bar: 0xfaf6f0, sheet: 0xfaf6f0,
                button: 0x1a1612, button_text: 0xf5ede3, highlight: 0xe8d48a, selected_text: 0xffffff },
            Self::Light => Palette { background: 0xffffff, text: 0x1a1a1a, muted: 0x595959,
                heading: 0x1a1a1a, border: 0xe0e0e0, quote: 0x595959, accent: 0x7437a3, bar: 0xf8f8f8, sheet: 0xf8f8f8,
                button: 0x1a1a1a, button_text: 0xffffff, highlight: 0xbae6fd, selected_text: 0xffffff },
        }
    }
    pub fn timeline_colors(self) -> TimelineColors {
        match self {
            Self::Dark => TimelineColors { played: 0x8144ba, current: 0xa855f7,
                timed: 0x9da9bf, retained: 0xc06016, queued: 0xf97316, partly_sent: 0x9b811e, preparing: 0xe8741f, waiting: 0x9b4c15, unavailable: 0xef6666, checking: 0x909090, prepared_earlier: 0x4f809d, pending: 0x636363 },
            Self::Sepia | Self::Light => TimelineColors { played: 0x75419d, current: 0x7437a3,
                timed: 0x545c78, retained: 0xa34a0a, queued: 0xb94b06, partly_sent: 0x9b811e, preparing: 0x9b4d10, waiting: 0x723907, unavailable: 0xa12a2a, checking: 0x4f4f4f, prepared_earlier: 0x436381, pending: 0x77716a },
        }
    }
    pub fn timeline_stat_colors(self) -> TimelineStatColors {
        let track = self.timeline_colors();
        match self {
            Self::Dark => TimelineStatColors { tts: track.queued, stt: track.timed, book: 0xc9a227 },
            Self::Sepia | Self::Light => TimelineStatColors { tts: track.retained, stt: track.timed, book: 0x785500 },
        }
    }
    /// The rail uses quieter fills than the status text and seek preview.
    pub fn timeline_fill_colors(self) -> TimelineColors {
        match self {
            Self::Dark => TimelineColors {
                played: 0x746783, current: 0x746783, timed: 0xc5b891,
                retained: 0x9a82b5, queued: 0xb89bd0, partly_sent: 0x8e9bb6,
                preparing: 0xa98775, waiting: 0x51464a, unavailable: 0xb76e78,
                checking: 0x696572, prepared_earlier: 0x786f89, pending: 0x37343d,
            },
            Self::Sepia | Self::Light => TimelineColors {
                played: 0x785693, current: 0x785693, timed: 0x846d36,
                retained: 0x8c76a0, queued: 0x6f5386, partly_sent: 0x786584,
                preparing: 0xa16f57, waiting: 0xb9a394, unavailable: 0xa14152,
                checking: 0x898391, prepared_earlier: 0x778799, pending: 0xd3ccd6,
            },
        }
    }
    pub fn unavailable_sentence_background(self) -> u32 {
        composite(0xef4444, self.palette().background, if self == Self::Dark { 0.12 } else { 0.08 })
    }
    pub fn sentence_underline(self) -> u32 {
        match self {
            Self::Dark => 0x816993,
            Self::Sepia | Self::Light => 0x816d8d,
        }
    }
    /// Search uses a softer purple than the currently spoken word on the web.
    pub fn search_match_background(self) -> u32 {
        match self {
            Self::Dark => composite(0xa855f7, self.palette().background, 0.3),
            _ => self.palette().highlight,
        }
    }
    /// Word timing sources share the same reading treatment.
    pub fn word_background(self) -> u32 {
        match self {
            Self::Dark => 0x594267,
            Self::Sepia => 0xdac8de,
            Self::Light => 0xe2d5ee,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(rgb: u32) -> f64 {
        let linear = |shift: u32| {
            let v = ((rgb >> shift) & 255u32) as f64 / 255.;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
    }
    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    fn composite(fg: u32, bg: u32, alpha: f32) -> u32 {
        [16, 8, 0].into_iter().fold(0, |out, shift| {
            let a = ((fg >> shift) & 255) as f32;
            let b = ((bg >> shift) & 255) as f32;
            out | (((a * alpha + b * (1. - alpha)).round() as u32) << shift)
        })
    }
    #[test]
    fn palettes_keep_text_buttons_and_animated_active_word_legible() {
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] {
            let p = theme.palette();
            assert!(contrast(p.text, theme.search_match_background()) >= 4.5, "{theme:?} search match");
            for (fg, bg) in [(p.text, p.background), (p.muted, p.background),
                (p.heading, p.background), (p.quote, p.background), (p.accent, p.background),
                (p.text, p.bar), (p.muted, p.bar), (p.accent, p.bar),
                (p.text, p.sheet), (p.muted, p.sheet), (p.button_text, p.button),
                (p.button_text, p.muted), (p.selected_text, p.accent),
                (p.text, composite(theme.word_background(), p.background, 0.65)),
                (p.text, theme.word_background())] {
                assert!(contrast(fg, bg) >= 4.5, "{theme:?} {fg:x} on {bg:x}");
            }
            let track = theme.timeline_colors();
            let stats = theme.timeline_stat_colors();
            for color in [stats.tts, stats.stt, stats.book] {
                for background in [p.background, p.bar] {
                    assert!(contrast(color, background) >= 4.5, "{theme:?} statistics {color:x} on {background:x}");
                }
            }
            assert!(contrast(p.text, theme.unavailable_sentence_background()) >= 4.5, "{theme:?} unavailable sentence");
            for color in [track.played, track.current, track.timed, track.retained, track.queued, track.partly_sent, track.preparing, track.waiting, track.unavailable, track.checking, track.prepared_earlier, track.pending] {
                assert!(contrast(color, p.background) >= 3., "{theme:?} timeline {color:x}");
                assert!(contrast(color, p.bar) >= 3., "{theme:?} timeline {color:x} on footer");
                let marker_edge = contrast(color, p.text).max(contrast(color, p.background));
                assert!(marker_edge >= 3., "{theme:?} timeline marker over {color:x}");
            }
        }
    }
    #[test]
    fn theme_names_and_cycle_round_trip() {
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] {
            assert_eq!(Theme::from_name(theme.name()), theme);
            assert_eq!(theme.next().next().next(), theme);
        }
        assert_eq!(Theme::from_name("unknown"), Theme::Dark);
    }
    #[test]
    fn sentence_underline_and_word_mark_remain_legible() {
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] {
            let surface = theme.palette().background;
            assert!(contrast(theme.sentence_underline(), surface) >= 3.);
            assert!(contrast(theme.word_background(), surface) >= 1.3);
        }
    }

    #[test]
    fn queued_work_and_unprepared_track_have_distinct_hues() {
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] {
            let colors = theme.timeline_colors();
            assert_ne!(colors.waiting, colors.pending);
            assert_ne!(colors.current, colors.waiting);
            // Adjacent queued and handoff runs must not collapse to the same
            // color; both also have their own background-contrast checks above.
            assert!(contrast(colors.waiting, colors.queued) >= 1.25, "{theme:?} waiting versus handoff");
        }
    }

    #[test]
    fn rail_states_keep_playback_and_readiness_distinct() {
        for theme in [Theme::Dark, Theme::Sepia, Theme::Light] {
            let rail = theme.timeline_fill_colors();
            assert!(contrast(rail.played, rail.pending) >= 2.);
            assert_ne!(rail.retained, rail.queued);
            assert_ne!(rail.preparing, rail.waiting);
        }
    }
}
