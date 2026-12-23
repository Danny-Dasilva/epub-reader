mod audio;
mod timeline;
mod volume_settings;
mod voice_settings;
mod theme_settings;
mod text_size_settings;
mod highlight_motion;
mod follow_settings;
mod generation_settings;
mod playback_speed;
mod timing_settings;
mod background_playback;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod media_session;
mod preparation_history;
mod library_cover;
mod library_cover_window;
mod sleep_timer;
#[cfg(feature = "experimental-desktop-stretch")]
mod sonic_stream;
#[cfg(feature = "experimental-desktop-stretch")]
mod stretch_timing;
mod live_rate;
mod tempo;
mod chapter_output_gate;
#[path = "../../android/src/library_recent.rs"]
mod library_recent;
#[path = "../../android/src/cover_gate.rs"]
mod cover_gate;
#[path = "../../android/src/generation_speed.rs"]
mod generation_speed;
#[allow(unexpected_cfgs)]
#[path = "../../android/src/prefetch_stage.rs"]
mod prefetch_stage;
#[path = "../../android/src/reader_theme.rs"]
mod reader_theme;
#[path = "../../android/src/pace_estimate.rs"]
mod pace_estimate;
#[path = "../../android/src/reading_progress.rs"]
mod reading_progress;
#[path = "../../android/src/page_indicator.rs"]
mod page_indicator;
#[path = "../../android/src/chapter_seek.rs"]
mod chapter_seek;
#[path = "../../android/src/search_context.rs"]
mod search_context;
#[path = "../../android/src/reading_layout.rs"]
#[allow(dead_code)]
mod reading_layout;
#[path = "../../android/src/format_plan.rs"]
mod format_plan;
mod espeak_bundle;
mod audio_smoke;
#[path = "../../android/src/playback_status.rs"]
mod playback_status;
#[path = "../../android/src/reading_follow.rs"]
mod reading_follow;
#[path = "../../android/src/follow_scroll.rs"]
mod follow_scroll;
#[path = "../../android/src/keyboard_shortcuts.rs"]
mod keyboard_shortcuts;
#[path = "../../android/src/player_icons.rs"]
mod player_icons;
mod panel_keyboard;
use player_icons::{player_icon, player_loading_icon, reader_header_icon, PlayerIcon, ReaderHeaderIcon};

use base64::{engine::general_purpose::STANDARD, Engine};
use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::{prelude::*, *};
use reader_epub::{Book, Chapter, speech_cursor::adjacent_reading_sentence};
use reader_library::{BookEntry, BookFormat, Library, Progress, ProgressPreview};
use reader_library::web_appearance::{self, WebAppearance, WebFollow, WebPlayback, WebVoice};
use reader_search::SearchIndex;
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, Weak,
    },
    time::{Duration, Instant},
};

const COMPACT_CHAPTER_DETAILS_WIDTH: f32 = 768.;

fn short_landscape(viewport: Size<Pixels>) -> bool {
    viewport.width >= px(540.) && viewport.height <= px(360.)
}

fn chapter_details_replace_prose(viewport: Size<Pixels>) -> bool {
    short_landscape(viewport) && viewport.height <= px(260.)
}

/// Use the same bundled reader and interface families as the Android client.
/// A failed font registration leaves GPUI's platform fallback in place.
fn register_reader_fonts(cx: &App) -> (Option<&'static str>, Option<&'static str>) {
    use std::borrow::Cow;
    let reading = vec![
        Cow::Borrowed(include_bytes!("../../android/assets/fonts/CrimsonPro.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../android/assets/fonts/CrimsonPro-Italic.ttf").as_slice()),
    ];
    let interface = vec![Cow::Borrowed(include_bytes!("../../android/assets/fonts/DMSans.ttf").as_slice())];
    let reading_ok = cx.text_system().add_fonts(reading).is_ok();
    let interface_ok = cx.text_system().add_fonts(interface).is_ok();
    let names = cx.text_system().all_font_names();
    ( (reading_ok && names.iter().any(|name| name == "Crimson Pro")).then_some("Crimson Pro"),
      (interface_ok && names.iter().any(|name| name == "DM Sans")).then_some("DM Sans") )
}

use reading_layout::FormatRange;

fn overlay_pending_progress(entries: &mut [BookEntry], pending: Option<(String, Progress)>) {
    if let Some((id, progress)) = pending {
        if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
            entry.progress = Some(progress);
        }
    }
}

fn progress_revision_is_current(revisions: &HashMap<String, u64>, id: &str, expected: Option<u64>) -> bool {
    expected.is_some() && revisions.get(id).copied() == expected
}

fn library_refresh_is_current(request_id: u64, refresh_id: u64, book_open: bool) -> bool {
    request_id == refresh_id && !book_open
}

#[derive(Default)]
struct ImportedPreferences {
    appearance: Option<WebAppearance>,
    follow: Option<WebFollow>,
    voice: Option<WebVoice>,
    playback: Option<WebPlayback>,
}

impl ImportedPreferences {
    fn load(library: &Library) -> Self {
        let Some(preferences) = library.web_preferences().ok().flatten() else {
            return Self::default();
        };
        Self {
            appearance: web_appearance::from_preferences(&preferences),
            follow: web_appearance::follow_from_preferences(&preferences),
            voice: web_appearance::voice_from_preferences(&preferences),
            playback: web_appearance::playback_from_preferences(&preferences),
        }
    }
}

#[derive(Clone, Copy)]
enum ImportedPlaybackSetting {
    Volume(u32),
    Speed(u32),
    Background(bool),
    Generation(u32),
    WordTiming(bool),
}

impl ImportedPlaybackSetting {
    fn label(self) -> String {
        match self {
            Self::Volume(value) => format!("volume {value}%"),
            Self::Speed(value) => format!("playback speed {}×", f64::from(value) / 100.),
            Self::Background(true) => "background playback on".into(),
            Self::Background(false) => "background playback off".into(),
            Self::Generation(value) => format!("generation speed {}×", f64::from(value) / 100.),
            Self::WordTiming(true) => "precise word timing on".into(),
            Self::WordTiming(false) => "precise word timing off".into(),
        }
    }
}

fn import_backup_file(
    library: &Library,
    path: &std::path::Path,
) -> Result<(reader_library::ImportReport, Vec<BookEntry>, HashMap<String, ProgressPreview>, ImportedPreferences), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("Could not read backup: {error}"))?;
    let report = library.import_web_backup(&bytes).map_err(|error| format!("Backup import failed: {error}"))?;
    let entries = library.books().map_err(|error| format!("Backup imported, but library refresh failed: {error}"))?;
    let previews = library.progress_previews().map_err(|error| format!("Backup imported, but progress refresh failed: {error}"))?;
    Ok((report, entries, previews, ImportedPreferences::load(library)))
}

/// Only an actively playing session restarts after a sentence selection.
fn restart_after_sentence_selection(playing: bool, paused: bool) -> bool {
    playing && !paused
}

fn start_after_timeline_seek(playing: bool, timer_expired: bool) -> bool {
    !playing && !timer_expired
}

/// Ignore a click if its rendered book or chapter has since been replaced.
fn rendered_sentence_is_current(
    current: Option<&Arc<Book>>,
    rendered: Option<&Arc<Book>>,
    chapter: usize,
    rendered_chapter: usize,
    sentence: usize,
) -> bool {
    current.zip(rendered).is_some_and(|(current, rendered)| {
        Arc::ptr_eq(current, rendered)
            && chapter == rendered_chapter
            && current.chapters.get(chapter).is_some_and(|c| sentence < c.sentences.len())
    })
}
fn rendered_chapter_is_current(current: Option<&Arc<Book>>, rendered: &Arc<Book>, index: usize) -> bool {
    current.is_some_and(|book| Arc::ptr_eq(book, rendered) && index < book.chapters.len())
}
enum ReadingBlock {
    Text {
        text: SharedString,
        formatting: format_plan::FormatPlan,
        sentences: Vec<(Range<usize>, usize)>,
        kind: Option<String>,
        level: Option<u8>,
        indent: usize,
        chapter_heading: bool,
    },
    Image {
        image: Option<Arc<Image>>,
        alt: String,
    },
}

fn sentence_block_index(blocks: &[ReadingBlock], sentence: usize) -> Option<usize> {
    let locate = |sentence| blocks.iter().position(|block| {
        matches!(block, ReadingBlock::Text { sentences, .. }
            if sentences.iter().any(|(_, id)| *id == sentence))
    });
    // A saved position at the hidden synthetic title reveals the real heading.
    locate(sentence).or_else(|| if sentence == 0 { locate(1) } else { None })
}

/// Row zero belongs to the chapter header; content rows follow it.
fn sentence_list_row(blocks: &[ReadingBlock], sentence: usize) -> Option<usize> {
    sentence_block_index(blocks, sentence).map(|index| index + 1)
}

fn narration_last(book: &Book, chapter: usize, sentence: usize) -> Option<(usize, usize)> {
    reader_epub::speech_cursor::SpeechCursor::new(book, chapter, sentence)
        .map(|item| (item.chapter, item.sentence))
        .last()
}

fn adjacent_sentence(
    book: &Book,
    chapter: usize,
    sentence: usize,
    forward: bool,
) -> Option<(usize, usize)> {
    if chapter >= book.chapters.len() {
        return None;
    }
    if forward {
        return reader_epub::speech_cursor::SpeechCursor::new(
            book,
            chapter,
            sentence.checked_add(1)?,
        )
        .next()
        .map(|item| (item.chapter, item.sentence));
    }
    for index in (0..=chapter).rev() {
        if index != chapter && !book.chapters[index].linear { continue; }
        let before = if index == chapter {
            sentence
        } else {
            usize::MAX
        };
        let previous = reader_epub::speech_cursor::SpeechCursor::new(book, index, 0)
            .take_while(|item| item.chapter == index)
            .filter(|item| item.sentence < before)
            .map(|item| (item.chapter, item.sentence))
            .last();
        if previous.is_some() {
            return previous;
        }
    }
    None
}

fn image_from_data_url(value: &str) -> Option<Arc<Image>> {
    let (header, contents) = value.split_once(',')?;
    let mime = header.strip_prefix("data:")?.strip_suffix(";base64")?;
    let format = ImageFormat::from_mime_type(mime)?;
    Some(Arc::new(Image::from_bytes(
        format,
        STANDARD.decode(contents).ok()?,
    )))
}

fn reading_blocks(chapter: &Chapter) -> Vec<ReadingBlock> {
    let duplicate_title = reader_epub::speech_cursor::first_title_is_duplicate(chapter);
    let mut images: HashMap<usize, Vec<_>> = HashMap::new();
    for image in &chapter.images {
        images
            .entry(image.sentence_index.min(chapter.sentences.len()))
            .or_default()
            .push(image);
    }
    let mut blocks = Vec::new();
    let mut text = String::new();
    let mut formats = Vec::new();
    let mut ranges = Vec::new();
    let mut kind = None;
    let mut level = None;
    let after_line = std::cell::Cell::new(false);
    let indent = std::cell::Cell::new(0);
    let continues = std::cell::Cell::new(false);
    let flush = |blocks: &mut Vec<ReadingBlock>,
                 text: &mut String,
                 formats: &mut Vec<FormatRange>,
                 ranges: &mut Vec<(Range<usize>, usize)>,
                 kind: &mut Option<String>,
                 level: &mut Option<u8>| {
        if !text.is_empty() {
            let formatting = format_plan::FormatPlan::new(
                text.len(), formats.iter().map(|f| (&f.range, f.kind.as_str())),
            );
            let line = reading_layout::is_line(text, formats, kind.as_deref());
            if (line && after_line.get()) || continues.get() {
                if let Some(ReadingBlock::Text { kind, .. }) = blocks.last_mut() { *kind = Some(reading_layout::LINE.into()); }
            }
            after_line.set(line);
            formats.clear();
            let chapter_heading = duplicate_title && blocks.is_empty()
                && kind.as_deref() == Some("heading") && *text == chapter.title;
            blocks.push(ReadingBlock::Text {
                text: std::mem::take(text).into(),
                formatting,
                sentences: std::mem::take(ranges),
                kind: kind.take(),
                level: level.take(),
                indent: indent.take(),
                chapter_heading,
            });
        }
    };
    for (index, sentence) in chapter.sentences.iter().enumerate() {
        if images.contains_key(&index)
            || sentence.is_block_start
            || (kind.is_some() && kind != sentence.block_type)
            || (!text.is_empty() && level != sentence.block_level)
        {
            flush(&mut blocks, &mut text, &mut formats, &mut ranges, &mut kind, &mut level);
        }
        if let Some(pictures) = images.remove(&index) {
            for image in pictures {
                blocks.push(ReadingBlock::Image {
                    image: image_from_data_url(&image.src),
                    alt: image.alt.clone(),
                });
            }
        }
        if duplicate_title && index == 0 { continue; }
        if text.is_empty() {
            indent.set(chapter.indent(sentence));
            continues.set(chapter.continues_lines(sentence));
            kind = sentence.block_type.clone();
            level = sentence.block_level;
        } else {
            text.push(' ');
        }
        let start = text.len();
        text.push_str(&sentence.text);
        ranges.push((start..text.len(), index));
        if sentence.is_silent() { formats.push(FormatRange { range: start..text.len(), kind: "quiet".into() }); }
        for f in &sentence.formatting {
            if f.start_index < f.end_index
                && f.end_index <= sentence.text.len()
                && sentence.text.is_char_boundary(f.start_index)
                && sentence.text.is_char_boundary(f.end_index)
            {
                formats.push(FormatRange {
                    range: start + f.start_index..start + f.end_index,
                    kind: f.kind.clone(),
                });
            }
        }
        if sentence.is_block_end {
            flush(&mut blocks, &mut text, &mut formats, &mut ranges, &mut kind, &mut level);
        }
    }
    flush(&mut blocks, &mut text, &mut formats, &mut ranges, &mut kind, &mut level);
    if let Some(pictures) = images.remove(&chapter.sentences.len()) {
        for image in pictures {
            blocks.push(ReadingBlock::Image {
                image: image_from_data_url(&image.src),
                alt: image.alt.clone(),
            });
        }
    }
    blocks
}

#[cfg(test)]
fn paragraph_highlights(
    formatting: &format_plan::FormatPlan,
    selected: Option<Range<usize>>,
    active: Option<Range<usize>>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    paragraph_highlights_for_theme(formatting, selected, active, &[], reader_theme::Theme::Dark, 1., false)
}

fn paragraph_highlights_for_theme(
    formatting: &format_plan::FormatPlan,
    selected: Option<Range<usize>>,
    active: Option<Range<usize>>,
    backgrounds: &[(Range<usize>, u32)],
    theme: reader_theme::Theme,
    active_opacity: f32,
    playback_active: bool,
) -> Vec<(Range<usize>, HighlightStyle)> {
    use format_plan::{BOLD, ITALIC, NOTE, QUIET, UNDERLINE, WordPaint};
    let mut highlights = Vec::new();
    // Keep the idle selection visible. During playback match the reader's
    // active-sentence underline, leaving the word mark as the stronger fill.
    let idle_selection = if playback_active { None } else { selected.as_ref() };
    let active_sentence = if playback_active { selected.as_ref() } else { None };
    formatting.for_each_segment(active.as_ref(), idle_selection, None, active_sentence, &[], backgrounds, |segment| {
        let mut style = HighlightStyle::default();
        if segment.formatting & BOLD != 0 { style.font_weight = Some(FontWeight::BOLD); }
        if segment.formatting & ITALIC != 0 { style.font_style = Some(FontStyle::Italic); }
        if segment.formatting & UNDERLINE != 0 {
            style.underline = Some(UnderlineStyle { thickness: px(1.), ..Default::default() });
        } else if segment.sentence_active {
            style.underline = Some(UnderlineStyle { thickness: px(2.), color: Some(rgb(theme.sentence_underline()).into()), ..Default::default() });
        }
        // Text that is shown but not read aloud, and links to notes.
        if segment.formatting & QUIET != 0 { style.color = Some(rgb(theme.palette().muted).into()); }
        if segment.formatting & NOTE != 0 { style.color = Some(rgb(theme.palette().accent).into()); }
        if let Some(color) = segment.background { style.background_color = Some(rgb(color).into()); }
        match segment.word {
            WordPaint::Active => {
                let mut color: gpui::Hsla = rgb(theme.word_background()).into();
                color.a *= active_opacity;
                style.background_color = Some(color);
                style.color = Some(rgb(theme.palette().text).into());
            },
            WordPaint::Previous => style.background_color = Some(rgb(if theme == reader_theme::Theme::Dark { 0x22152e } else { theme.search_match_background() }).into()),
            WordPaint::None => {}
        }
        highlights.push((segment.range, style));
    });
    highlights
}

#[cfg(test)]
fn paragraph_highlights_reference(
    text: &str,
    formatting: &[FormatRange],
    selected: Option<Range<usize>>,
    active: Option<Range<usize>>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut bounds = vec![0, text.len()];
    for f in formatting {
        bounds.extend([f.range.start, f.range.end]);
    }
    if let Some(range) = &selected {
        bounds.extend([range.start, range.end]);
    }
    if let Some(range) = &active {
        bounds.extend([range.start, range.end]);
    }
    bounds.sort_unstable();
    bounds.dedup();
    bounds
        .windows(2)
        .filter_map(|ends| {
            let range = ends[0]..ends[1];
            if range.is_empty() {
                return None;
            }
            let mut style = HighlightStyle::default();
            let mut styled = false;
            for f in formatting
                .iter()
                .filter(|f| f.range.start <= range.start && f.range.end >= range.end)
            {
                match f.kind.as_str() {
                    "bold" => {
                        style.font_weight = Some(FontWeight::BOLD);
                        styled = true;
                    }
                    "italic" => {
                        style.font_style = Some(FontStyle::Italic);
                        styled = true;
                    }
                    "underline" => {
                        style.underline = Some(UnderlineStyle {
                            thickness: px(1.),
                            ..Default::default()
                        });
                        styled = true;
                    }
                    _ => {}
                }
            }
            if selected
                .as_ref()
                .is_some_and(|s| s.start <= range.start && s.end >= range.end)
            {
                style.background_color = Some(rgb(0x22152e).into());
                styled = true;
            }
            if active
                .as_ref()
                .is_some_and(|s| s.start <= range.start && s.end >= range.end)
            {
                let theme = reader_theme::Theme::Dark;
                style.background_color = Some(rgb(theme.word_background()).into());
                style.color = Some(rgb(theme.palette().text).into());
                styled = true;
            }
            styled.then_some((range, style))
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SentencePositionRequest {
    chapter: usize,
    sentence: usize,
    revision: u64,
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
struct DesktopMedia {
    book: Arc<Book>,
    session: media_session::Session,
    _listener: Task<()>,
    #[cfg(target_os = "linux")]
    _service: Task<()>,
}

struct TimelineDrag {
    book: Arc<Book>,
    chapter: usize,
    target: usize,
    viewport: gpui::Size<Pixels>,
    player_height: Option<Pixels>,
}

impl TimelineDrag {
    fn belongs_to(&self, book: &Arc<Book>, chapter: usize) -> bool {
        Arc::ptr_eq(&self.book, book) && self.chapter == chapter
    }
}

struct PlaybackRecovery {
    session: Arc<AtomicBool>,
    book: Arc<Book>,
    failed: (usize, usize),
    target: Option<(usize, usize)>,
}

struct Reader {
    book: Option<Arc<Book>>,
    speech_index: Option<reader_epub::speech_cursor::SpeechIndex>,
    chapter: usize,
    sentence: usize,
    finished_at: Option<(usize, usize)>,
    status: String,
    playback_recovery: Option<PlaybackRecovery>,
    playing: bool,
    background_playback: bool,
    background_playback_path: Option<PathBuf>,
    background_playback_save: Arc<(Mutex<()>, AtomicU64)>,
    visibility_pause: Option<(Weak<audio::PlaybackState>, u64)>,
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    media: Option<DesktopMedia>,
    #[cfg(target_os = "windows")]
    media_window: Option<isize>,
    sleep_timer: sleep_timer::SleepTimer,
    chapter_sleep_target: Option<usize>,
    sleep_open: bool,
    playback_speed_open: bool,
    playback_speed_focus: FocusHandle,
    reader_options_open: bool,
    reader_options_focus: FocusHandle,
    volume_slider_focus: FocusHandle,
    settings_keyboard: panel_keyboard::PanelKeyboard,
    follow_narration: bool,
    follow_position: reading_follow::FollowPosition,
    follow_suspension: reading_follow::ManualSuspension,
    /// Start of the last spoken word in the current sentence, once known.
    follow_word: Option<((usize, usize), usize)>,
    follow_scroll: follow_scroll::FollowScroll,
    sentence_position_request: Option<SentencePositionRequest>,
    sentence_position_revision: u64,
    follow_path: Option<PathBuf>,
    follow_save: Arc<(Mutex<()>, AtomicU64)>,
    audio_state: Option<Arc<audio::PlaybackState>>,
    playback_voice_loading: Option<reader_tts::LoadStage>,
    registered_audio: Vec<((usize, usize), bool)>,
    partially_submitted_audio: Option<(usize, usize)>,
    chapter_preload: Option<Arc<audio::ChapterPreload>>,
    speech_storage: Option<((audio::VoiceChoice, u32, bool), Arc<audio::SpeechLocation>)>,
    saved_audio: Arc<BTreeMap<(usize, usize), bool>>,
    prepared_audio: Vec<((usize, usize), bool)>,
    preparation_history: preparation_history::PreparationHistory,
    played_audio: preparation_history::PlayedAudio,
    played_audio_revision: u64,
    preparing_audio: Option<(usize, usize)>,
    audio_waiting: bool,
    audio_durations: Arc<audio::AudioDurations>,
    estimated_sentence_ms: Option<u64>,
    finish_estimate: Option<(pace_estimate::FinishKey, String)>,
    chapter_clock: pace_estimate::ChapterClock,
    timeline_hover: Option<(Arc<Book>, usize, usize)>,
    timeline_drag: Option<TimelineDrag>,
    chapter_track_focus: FocusHandle,
    timeline_details_open: bool,
    timeline_details_focus: FocusHandle,
    timeline_stats_focus: FocusHandle,
    timeline_details_scroll: ScrollHandle,
    active_word: Option<(usize, Range<usize>, bool)>,
    active_until: Option<Instant>,
    playback: Arc<AtomicBool>,
    model: PathBuf,
    voice: audio::VoiceChoice,
    generation_speed: u32,
    generation_path: Option<PathBuf>,
    generation_save: Arc<(Mutex<()>, AtomicU64)>,
    playback_speed: u32,
    playback_speed_path: Option<PathBuf>,
    playback_speed_save: Arc<(Mutex<()>, AtomicU64)>,
    precise_word_timing: bool,
    timing_path: Option<PathBuf>,
    timing_save: Arc<(Mutex<()>, AtomicU64)>,
    theme: reader_theme::Theme,
    theme_path: Option<PathBuf>,
    theme_save: Arc<(Mutex<()>, AtomicU64)>,
    text_size: u32,
    reading_font: Option<&'static str>,
    interface_font: Option<&'static str>,
    text_size_path: Option<PathBuf>,
    text_size_save: Arc<(Mutex<()>, AtomicU64)>,
    voice_path: Option<PathBuf>,
    voice_save: Arc<(Mutex<()>, AtomicU64)>,
    volume: volume_settings::VolumeSettings,
    volume_path: Option<PathBuf>,
    volume_save: Arc<(Mutex<()>, AtomicU64)>,
    volume_dragging: bool,
    library: Option<Arc<Library>>,
    entries: Vec<BookEntry>,
    library_covers: HashMap<String, Arc<Image>>,
    library_scroll: ScrollHandle,
    cover_window_start: Option<usize>,
    cover_revision: Arc<AtomicU64>,
    cover_busy: Arc<AtomicBool>,
    progress_previews: HashMap<String, ProgressPreview>,
    remove_pending: Option<String>,
    removing: bool,
    importing_backup: bool,
    imported: ImportedPreferences,
    book_key: Option<String>,
    save_order: Arc<(Mutex<()>, Mutex<HashMap<String, u64>>)>,
    request_id: u64,
    blocks: Rc<Vec<ReadingBlock>>,
    list_state: ListState,
    search_input: Entity<InputState>,
    _search_subscription: Subscription,
    _shortcut_subscription: Subscription,
    search_index: Option<Arc<SearchIndex>>,
    page_indicator: page_indicator::PageIndicator,
    search_open: bool,
    search_results: Vec<reader_search::Match>,
    search_page: usize,
    search_total: usize,
    search_pending: bool,
    search_done: bool,
    search_completed_query: String,
    search_revision: u64,
    search_cancel: Arc<AtomicBool>,
    search_keyboard: panel_keyboard::PanelKeyboard,
    search_trigger_focus: FocusHandle,
    /// The note shown for a tapped marker, as an index into the book's notes.
    open_note: Option<(std::sync::Weak<Book>, usize)>,
    chapters_open: bool,
    chapter_keyboard: panel_keyboard::PanelKeyboard,
    chapters_trigger_focus: FocusHandle,
    chapter_list: ListState,
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.cancel_chapter_preload();
        self.search_cancel.store(false, Ordering::Relaxed);
        self.cover_revision.fetch_add(1, Ordering::AcqRel);
        if let Some(path) = &self.follow_path {
            let settings = follow_settings::FollowSettings { enabled: self.follow_narration, position: self.follow_position };
            if let Err(error) = follow_settings::flush_on_close(path, settings, &self.follow_save) {
                eprintln!("Could not save follow settings during close: {error}");
            }
        }
        if let Some(path) = &self.text_size_path {
            if let Err(error) = text_size_settings::flush_on_close(path, self.text_size, &self.text_size_save) {
                eprintln!("Could not save text size during close: {error}");
            }
        }
        if let Some(path) = &self.theme_path {
            if let Err(error) = theme_settings::flush_on_close(path, self.theme, &self.theme_save) {
                eprintln!("Could not save theme during close: {error}");
            }
        }
        if let Some(path) = &self.generation_path {
            if let Err(error) = generation_settings::flush_on_close(path, self.generation_speed, &self.generation_save) {
                eprintln!("Could not save generation speed during close: {error}");
            }
        }
        if let Some(path) = &self.playback_speed_path {
            if let Err(error) = playback_speed::flush_on_close(path, self.playback_speed, &self.playback_speed_save) {
                eprintln!("Could not save playback speed during close: {error}");
            }
        }
        if let Some(path) = &self.timing_path {
            if let Err(error) = timing_settings::flush_on_close(path, self.precise_word_timing, &self.timing_save) {
                eprintln!("Could not save word timing setting during close: {error}");
            }
        }
        if let Some(path) = &self.background_playback_path {
            if let Err(error) = background_playback::flush_on_close(path, self.background_playback, &self.background_playback_save) {
                eprintln!("Could not save background playback during close: {error}");
            }
        }
        if let Some(path) = &self.voice_path {
            if let Err(error) = voice_settings::flush_on_close(path, self.voice, &self.voice_save) {
                eprintln!("Could not save voice during close: {error}");
            }
        }
        if let Some(path) = &self.volume_path {
            if let Err(error) = volume_settings::flush_on_close(path, self.volume, &self.volume_save) {
                eprintln!("Could not save volume during close: {error}");
            }
        }
    }
}
impl Reader {
    fn new(model: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (reading_font, interface_font) = register_reader_fonts(cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search this book"));
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| {
            match event {
                InputEvent::Change if this.search_open => this.schedule_search(Duration::from_millis(300), 0, cx),
                InputEvent::PressEnter { shift: false, .. } if this.search_open => this.search(cx),
                _ => {}
            }
        });
        cx.observe_window_visibility(window, |reader, visibility, _, cx| {
            reader.playback_visibility_changed(visibility, cx);
        }).detach();
        cx.observe_window_activation(window, |reader, window, cx| {
            if !window.is_window_active() { reader.clear_timeline_interaction(cx); }
        }).detach();
        cx.on_focus_lost(window, |reader, window, cx| {
            if reader.reader_options_open {
                window.focus(&reader.settings_keyboard.handle("settings-close", cx), cx);
            } else if reader.search_open {
                let focus = reader.search_input.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
            } else if reader.chapters_open {
                window.focus(&reader.chapter_keyboard.handle("chapters-list", cx), cx);
            }
        }).detach();
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        cx.observe_self(Self::publish_media_state).detach();
        let shortcut_reader = cx.weak_entity();
        let shortcut_subscription = cx.intercept_keystrokes(move |event, window, app| {
            let handled = shortcut_reader.update(app, |reader, cx| {
                let modifiers = event.keystroke.modifiers;
                let modified = modifiers.control || modifiers.alt || modifiers.platform || modifiers.function;
                if event.keystroke.key == "escape" {
                    if modified { return false; }
                    if reader.timeline_drag.is_some() {
                        reader.clear_timeline_interaction(cx);
                        return true;
                    }
                    if reader.remove_pending.take().is_some() { cx.notify(); return true; }
                    if reader.search_open { reader.close_search(window, cx); return true; }
                    if reader.chapters_open { reader.toggle_chapters(window, cx); return true; }
                    if reader.shown_note().is_some() { reader.open_note = None; cx.notify(); return true; }
                    if reader.playback_speed_open {
                        reader.playback_speed_open = false;
                        window.focus(&reader.playback_speed_focus, cx);
                        cx.notify();
                        return true;
                    }
                    if reader.reader_options_open {
                        reader.toggle_reader_options(window, cx);
                        return true;
                    }
                    if reader.timeline_details_open && chapter_details_replace_prose(window.viewport_size()) {
                        reader.toggle_timeline_details(window, cx);
                        return true;
                    }
                    return false;
                }
                let active = reader.book.is_some() && !reader.search_open && !reader.chapters_open
                    && !reader.playback_speed_open && !reader.sleep_open && !reader.reader_options_open;
                let control_focused = window.focused(cx).is_some();
                if !modified && event.keystroke.key == "tab"
                    && ((active && !control_focused) || reader.reader_options_open || reader.search_open || reader.chapters_open)
                {
                    // Open panels own keyboard navigation even as their controls change.
                    if modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                    return window.focused(cx).is_some();
                }
                use keyboard_shortcuts::{resolve, Shortcut};
                match resolve(&event.keystroke.key, modifiers.shift, modified, active, control_focused) {
                    Some(Shortcut::TogglePlayback) => reader.play(cx),
                    Some(Shortcut::SkipBack) => reader.skip_approximately_fifteen_seconds(false, cx),
                    Some(Shortcut::SkipForward) => reader.skip_approximately_fifteen_seconds(true, cx),
                    Some(Shortcut::PreviousSentence) => reader.select_adjacent_sentence(false, cx),
                    Some(Shortcut::NextSentence) => reader.select_adjacent_sentence(true, cx),
                    Some(Shortcut::Slower) => if let Some(speed) = keyboard_shortcuts::step_speed(reader.playback_speed, false) { reader.set_playback_speed(speed, cx); },
                    Some(Shortcut::Faster) => if let Some(speed) = keyboard_shortcuts::step_speed(reader.playback_speed, true) { reader.set_playback_speed(speed, cx); },
                    Some(Shortcut::ToggleMute) => reader.set_volume(reader.volume.mute_target(), cx),
                    Some(Shortcut::CycleTheme) => reader.cycle_theme(cx),
                    _ => return false,
                }
                true
            }).unwrap_or(false);
            if handled { app.stop_propagation(); }
        });
        let library = data_dir()
            .and_then(|path| Library::open(path).ok())
            .map(Arc::new);
        if let Some(startup_library) = library.clone() {
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move {
                    startup_library.books().map(|entries| {
                        (entries, startup_library.progress_previews().unwrap_or_default(),
                            ImportedPreferences::load(&startup_library))
                    })
                }).await;
                let _ = this.update(cx, |this, cx| {
                    if !library_refresh_is_current(this.request_id, 0, this.book.is_some()) { return; }
                    match result {
                        Ok((entries, previews, preferences)) => {
                            this.entries = entries;
                            this.progress_previews = previews;
                            this.imported = preferences;
                            this.refresh_library_covers(cx);
                        }
                        Err(error) => this.status = format!("Could not load library: {error}"),
                    }
                    cx.notify();
                });
            }).detach();
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let keep = this.update(cx, |this, cx| {
                    if this.book.is_none() && !this.entries.is_empty() {
                        let start = this.current_cover_window();
                        if this.cover_window_start != Some(start) { this.refresh_library_covers(cx); }
                    }
                }).is_ok();
                if !keep { break; }
            }
        }).detach();
        let initial_voice = std::env::var("NARRATOR_TTS_VOICE");
        let voice_path = data_dir().map(|path| path.join("desktop-voice.json"));
        let saved_voice = voice_path.as_deref().and_then(voice_settings::load);
        let choice = voice_settings::initial(initial_voice.as_deref().ok(), saved_voice, || audio::provisioned_voice(&model));
        let status = if choice.is_err() {
            "Invalid NARRATOR_TTS_VOICE; using Phonon. Choose a voice below."
        } else if library.is_some() {
            "Open an EPUB or drop it in the library."
        } else {
            "Local library unavailable; reading progress will not be saved."
        };
        let generation_path = data_dir().map(|path| path.join("desktop-generation-speed.json"));
        let generation_speed = generation_path.as_deref().map(generation_settings::load).unwrap_or(generation_speed::DEFAULT);
        let playback_speed_path = data_dir().map(|path| path.join("desktop-playback-speed.json"));
        let playback_speed = playback_speed_path.as_deref().map(playback_speed::load).unwrap_or(playback_speed::DEFAULT);
        let timing_path = data_dir().map(|path| path.join("desktop-word-timing.json"));
        let precise_word_timing = timing_path.as_deref().map(timing_settings::load).unwrap_or(true);
        let background_playback_path = data_dir().map(|path| path.join("desktop-background-playback.json"));
        let background_playback = background_playback_path.as_deref().is_some_and(background_playback::load);
        let volume_path = data_dir().map(|path| path.join("desktop-volume.json"));
        let volume = volume_path.as_deref().map(volume_settings::load).unwrap_or_default();
        let theme_path = data_dir().map(|path| path.join("desktop-theme.json"));
        let theme = theme_path.as_deref().map(theme_settings::load).unwrap_or(reader_theme::Theme::Dark);
        let text_size_path = data_dir().map(|path| path.join("desktop-text-size.json"));
        let text_size = text_size_path.as_deref().map(text_size_settings::load).unwrap_or(text_size_settings::DEFAULT);
        let follow_path = data_dir().map(|path| path.join("desktop-follow.json"));
        let follow = follow_path.as_deref().map(follow_settings::load).unwrap_or_default();
        let list_state = ListState::new(0, ListAlignment::Top, px(500.));
        let scroll_reader = cx.weak_entity();
        list_state.set_scroll_handler(move |_, _, app| {
            let _ = scroll_reader.update(app, |reader, cx| {
                let cancelled = reader.sentence_position_request.take().is_some();
                let narrating = reader.playing && reader.audio_state.as_ref()
                    .is_some_and(|state| !state.paused.load(Ordering::Acquire));
                if narrating && reader.follow_narration {
                    reader.follow_suspension.suspend(true);
                    cx.notify();
                } else if cancelled {
                    cx.notify();
                }
            });
        });
        Self {
            book: None,
            speech_index: None,
            chapter: 0,
            sentence: 0,
            finished_at: None,
            status: status.into(),
            playback_recovery: None,
            playing: false,
            background_playback,
            background_playback_path,
            background_playback_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            visibility_pause: None,
            #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
            media: None,
            #[cfg(target_os = "windows")]
            media_window: media_session::window_id(window),
            sleep_timer: sleep_timer::SleepTimer::default(),
            chapter_sleep_target: None,
            sleep_open: false,
            playback_speed_open: false,
            playback_speed_focus: cx.focus_handle(),
            reader_options_open: false,
            reader_options_focus: cx.focus_handle(),
            volume_slider_focus: cx.focus_handle(),
            settings_keyboard: panel_keyboard::PanelKeyboard::default(),
            follow_narration: follow.enabled,
            follow_position: follow.position,
            follow_suspension: reading_follow::ManualSuspension::default(),
            follow_word: None,
            follow_scroll: Default::default(),
            sentence_position_request: None,
            sentence_position_revision: 0,
            follow_path,
            follow_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            audio_state: None,
            playback_voice_loading: None,
            registered_audio: Vec::new(),
            partially_submitted_audio: None,
            chapter_preload: None,
            speech_storage: None,
            saved_audio: Arc::default(),
            prepared_audio: Vec::new(),
            preparation_history: preparation_history::PreparationHistory::default(),
            played_audio: preparation_history::PlayedAudio::default(),
            played_audio_revision: 0,
            preparing_audio: None,
            audio_waiting: false,
            audio_durations: Arc::default(),
            estimated_sentence_ms: None,
            finish_estimate: None,
            chapter_clock: pace_estimate::ChapterClock::default(),
            timeline_hover: None,
            timeline_drag: None,
            chapter_track_focus: cx.focus_handle(),
            timeline_details_open: false,
            timeline_details_focus: cx.focus_handle(),
            timeline_stats_focus: cx.focus_handle(),
            timeline_details_scroll: ScrollHandle::new(),
            active_word: None,
            active_until: None,
            playback: Arc::new(AtomicBool::new(false)),
            model,
            voice: choice.unwrap_or_default(),
            generation_speed, generation_path,
            generation_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            playback_speed, playback_speed_path,
            playback_speed_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            precise_word_timing, timing_path,
            timing_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            theme,
            theme_path,
            theme_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            text_size,
            reading_font,
            interface_font,
            text_size_path,
            text_size_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            voice_path,
            voice_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            volume,
            volume_path,
            volume_save: Arc::new((Mutex::new(()), AtomicU64::new(0))),
            volume_dragging: false,
            library,
            entries: Vec::new(),
            library_covers: HashMap::new(),
            library_scroll: ScrollHandle::new(),
            cover_window_start: None,
            cover_revision: Arc::new(AtomicU64::new(0)),
            cover_busy: Arc::new(AtomicBool::new(false)),
            progress_previews: HashMap::new(),
            remove_pending: None,
            removing: false,
            importing_backup: false,
            imported: ImportedPreferences::default(),
            book_key: None,
            save_order: Arc::new((Mutex::new(()), Mutex::new(HashMap::new()))),
            request_id: 0,
            blocks: Rc::new(Vec::new()),
            list_state,
            search_input: input,
            _search_subscription: subscription,
            _shortcut_subscription: shortcut_subscription,
            search_index: None,
            page_indicator: Default::default(),
            search_open: false,
            search_results: Vec::new(),
            search_page: 0,
            search_total: 0,
            search_pending: false,
            search_done: false,
            search_completed_query: String::new(),
            search_revision: 0,
            search_cancel: Arc::new(AtomicBool::new(false)),
            search_keyboard: panel_keyboard::PanelKeyboard::default(),
            search_trigger_focus: cx.focus_handle(),
            open_note: None,
            chapters_open: false,
            chapter_keyboard: panel_keyboard::PanelKeyboard::default(),
            chapters_trigger_focus: cx.focus_handle(),
            chapter_list: ListState::new(0, ListAlignment::Top, px(300.)),
        }
    }

    fn rebuild_blocks(&mut self) {
        self.timeline_hover = None;
        self.timeline_drag = None;
        self.blocks = Rc::new(
            self.book
                .as_ref()
                .and_then(|b| b.chapters.get(self.chapter))
                .map(reading_blocks)
                .unwrap_or_default(),
        );
        let footer = self.book.as_ref().is_some_and(|book| book.chapters.get(self.chapter).is_some());
        // A chapter header and footer surround the content in the list; the
        // underlying sentence-to-block mapping remains in content coordinates.
        self.list_state.reset(self.blocks.len() + 2 * usize::from(footer));
        if let Some(row) = sentence_list_row(&self.blocks, self.sentence) {
            self.list_state.scroll_to(ListOffset { item_ix: if self.sentence == 0 { 0 } else { row }, offset_in_item:px(0.) });
        }
    }

    fn reveal_sentence(&self) {
        if let Some(row) = sentence_list_row(&self.blocks, self.sentence) {
            self.list_state.scroll_to_reveal_item(row);
        }
    }

    /// Lay out an offscreen sentence. One already on screen stays put, so
    /// that following can glide to it.
    fn bring_sentence_near(&self) {
        let Some(row) = sentence_list_row(&self.blocks, self.sentence) else { return; };
        let viewport = self.list_state.viewport_bounds();
        if !self.list_state.bounds_for_item(row).is_some_and(|bounds|
            bounds.bottom() > viewport.top() && bounds.top() < viewport.bottom()) {
            self.list_state.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
        }
    }

    fn reveal_selected_sentence(&mut self) {
        if sentence_list_row(&self.blocks, self.sentence).is_none() { return; }
        self.bring_sentence_near();
        self.request_sentence_position();
    }

    fn index_book(&mut self, cx: &mut Context<Self>) {
        self.cancel_search();
        self.chapters_open = false;
        self.estimated_sentence_ms = None;
        self.chapter_clock = pace_estimate::ChapterClock::default();
        self.search_index = None;
        self.page_indicator = Default::default();
        let Some(book) = self.book.clone() else {
            self.speech_index = None;
            return;
        };
        self.speech_index = Some(reader_epub::speech_cursor::SpeechIndex::with_text_sizes(&book));
        let source = book.clone();
        cx.spawn(async move |this, cx| {
            let index = cx
                .background_executor()
                .spawn(async move { Arc::new(SearchIndex::new(&book)) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this
                    .book
                    .as_ref()
                    .is_some_and(|book| Arc::ptr_eq(book, &source))
                {
                    this.search_index = Some(index);
                    if this.search_open { this.schedule_search(Duration::ZERO, 0, cx); }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        self.schedule_search(Duration::ZERO, 0, cx);
    }
    fn change_search_page(&mut self, page: usize, cx: &mut Context<Self>) {
        if !self.search_open || !self.search_done || self.search_pending
            || self.search_input.read(cx).value().trim() != self.search_completed_query
            || page.saturating_mul(8) >= self.search_total { return; }
        self.schedule_search(Duration::ZERO, page, cx);
    }
    fn cancel_search(&mut self) {
        self.search_revision = self.search_revision.wrapping_add(1);
        self.search_cancel.store(false, Ordering::Relaxed);
        self.search_pending = false;
        self.search_done = false;
        self.search_results.clear();
        self.search_total = 0;
        self.search_page = 0;
        self.search_completed_query.clear();
    }
    fn schedule_search(&mut self, delay: Duration, page: usize, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().trim().to_owned();
        let known_total = (self.search_done && self.search_completed_query == query).then_some(self.search_total);
        self.cancel_search();
        let revision = self.search_revision;
        let cancel = Arc::new(AtomicBool::new(true));
        self.search_cancel = cancel.clone();
        self.search_page = page;
        self.search_total = known_total.unwrap_or(0);
        self.search_keyboard.scroll.set_offset(point(px(0.), px(0.)));
        self.search_pending = reader_search::is_searchable(&query);
        cx.notify();
        if !self.search_pending { return; }
        let Some(index) = self.search_index.clone() else {
            return;
        };
        let source = self.book.clone();
        let observed = query.clone();
        cx.spawn(async move |this, cx| {
            if !delay.is_zero() { cx.background_executor().timer(delay).await; }
            if !cancel.load(Ordering::Relaxed) { return; }
            let matches = cx
                .background_executor()
                .spawn(async move {
                    let start = page.saturating_mul(8);
                    if let Some(total) = known_total {
                        index.search_page_cancellable(&query, start, 8, || cancel.load(Ordering::Relaxed))
                            .map(|matches| (matches, total))
                    } else {
                        index.search_page_with_total_cancellable(&query, start, 8, || cancel.load(Ordering::Relaxed))
                    }
                })
                .await;
            let Some((matches, total)) = matches else { return; };
            let _ = this.update(cx, |this, cx| {
                if this.search_open && this.search_revision == revision && this
                    .book
                    .as_ref()
                    .zip(source.as_ref())
                    .is_some_and(|(a, b)| Arc::ptr_eq(a, b))
                    && this.search_input.read(cx).value().trim() == observed
                {
                    this.search_results = matches;
                    this.search_total = total;
                    this.search_done = true;
                    this.search_pending = false;
                    this.search_completed_query = observed;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = false;
        self.cancel_search();
        self.search_keyboard.reset();
        self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.search_trigger_focus, cx);
        cx.notify();
    }
    fn clear_search_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search_open { return; }
        self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.search(cx);
        let focus = self.search_input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }
    fn scroll_search(&mut self, forward: bool, cx: &mut Context<Self>) {
        if !self.search_open || !self.search_done || self.search_results.is_empty() { return; }
        let scroll = &self.search_keyboard.scroll;
        let current = scroll.offset();
        let maximum = scroll.max_offset().y.max(px(0.));
        let step = (scroll.bounds().size.height * 0.8).max(px(44.));
        let next = (current.y + if forward { -step } else { step }).clamp(-maximum, px(0.));
        if next != current.y { scroll.set_offset(point(current.x, next)); cx.notify(); }
    }
    fn open_result(&mut self, result: reader_search::Match, rendered: &Arc<Book>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search_open || !self.search_done || self.search_pending || !self.search_results.contains(&result)
            || self.search_input.read(cx).value().trim() != self.search_completed_query
            || !self.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, rendered))
            || !rendered.chapters.get(result.chapter_index).and_then(|chapter| chapter.sentences.get(result.sentence_index))
                .is_some_and(|sentence| sentence.id == result.sentence_id) { return; }
        let timer_expired = self.select_sentence(result.chapter_index, result.sentence_index, true, cx);
        if start_after_timeline_seek(self.playing, timer_expired) { self.play(cx); }
        self.close_search(window, cx);
    }

    fn progress_snapshot(&self) -> Option<(String, Progress)> {
        let id = self.book_key.as_ref()?;
        let chapter = self.book.as_ref()?.chapters.get(self.chapter)?;
        let sentence_text = match chapter.sentences.get(self.sentence) {
            Some(sentence) => sentence.text.clone(),
            None if chapter.sentences.is_empty() && self.sentence == 0 => String::new(),
            None => return None,
        };
        let sentence_finished = self.finished_at == Some((self.chapter, self.sentence));
        let completed_chapter_ms = reading_progress::chapter_complete(
            chapter.sentences.len(), self.sentence, sentence_finished)
            .then(|| self.chapter_clock.at_ms(self.chapter, self.sentence + 1)).flatten();
        let progress = Progress { sentence_finished, completed_chapter_ms,
            chapter_id: chapter.id.clone(),
            sentence_index: self.sentence,
            sentence_text,
            updated_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        };
        Some((id.clone(), progress))
    }

    fn persist_progress(&self, cx: &mut Context<Self>) {
        let (Some(library), Some((id, progress))) = (&self.library, self.progress_snapshot()) else {
            return;
        };
        let library = library.clone();
        let Some(book) = self.book.clone() else { return; };
        let chapter = self.chapter;
        let order = self.save_order.clone();
        let version = {
            let Ok(mut revisions) = order.1.lock() else {
                return;
            };
            let revision = revisions.entry(id.clone()).or_default();
            *revision = revision.wrapping_add(1);
            *revision
        };
        cx.spawn(async move |this, cx| {
            let work_order = order.clone();
            let work_id = id.clone();
            let saved = cx.background_executor().spawn(async move {
                let Ok(_guard) = work_order.0.lock() else { return false };
                let current = work_order.1.lock().ok().and_then(|r| r.get(&work_id).copied());
                if current != Some(version) { return false; }
                let preview = ProgressPreview::for_position(&book, chapter, &progress);
                library.set_progress_with_preview(&work_id, progress, preview).is_ok()
            }).await;
            if saved {
                let _ = this.update(cx, |this, cx| {
                    if this.book.is_none() && !this.removing
                        && order.1.lock().ok().and_then(|revisions| revisions.get(&id).copied()) == Some(version) {
                        this.refresh_library(None, cx);
                    }
                });
            }
        }).detach();
    }

    /// Keep existing rows available while reading refreshed metadata off the
    /// UI thread. A later open or library request invalidates this result.
    fn current_cover_window(&self) -> usize {
        let has_recent = library_recent::most_recent(&self.entries, |entry| entry.progress.as_ref().map(|progress| progress.updated_at_ms)).is_some();
        let headers = 2 + usize::from(has_recent) + usize::from(self.imported.appearance.is_some()) + usize::from(self.imported.follow.is_some()) + usize::from(self.imported.voice.is_some())
            + usize::from(self.imported.playback.is_some());
        library_cover_window::start(self.library_scroll.top_item(), headers, self.entries.len())
    }
    fn refresh_library_covers(&mut self, cx: &mut Context<Self>) {
        let Some(library) = self.library.clone() else { return; };
        let start = self.current_cover_window();
        self.cover_window_start = Some(start);
        let mut entries = self.entries.clone();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.progress.as_ref().map_or(entry.added_at_ms, |progress| progress.updated_at_ms)));
        let recent = library_recent::most_recent(&entries, |entry| entry.progress.as_ref().map(|progress| progress.updated_at_ms)).cloned();
        let backfill = recent.as_ref().filter(|entry| entry.progress.as_ref().is_some_and(|progress|
            self.progress_previews.get(&entry.id).is_none_or(|preview| !preview.matches(progress)))).cloned();
        let revision = self.cover_revision.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        let generation = self.cover_revision.clone();
        let gate = self.cover_busy.clone();
        cx.spawn(async move |this, cx| {
            // A superseded decode may be non-interruptible. Wait without
            // blocking an executor thread, and do not start another decode
            // until that work has released the shared permit.
            let permit = loop {
                if generation.load(Ordering::Acquire) != revision { return; }
                if let Some(permit) = cover_gate::Permit::try_acquire(gate.clone()) { break permit; }
                cx.background_executor().timer(Duration::from_millis(50)).await;
            };
            let read_generation = generation.clone();
            let covers = cx.background_executor().spawn(async move {
                let _permit = permit;
                let preview = backfill.and_then(|entry| {
                    library.backfill_preview_bounded_and_cancel(&entry, 8 * 1024 * 1024, 16 * 1024 * 1024,
                        &|| read_generation.load(Ordering::Acquire) != revision).ok().flatten().map(|preview| (entry.id, preview))
                });
                let mut result = Vec::new();
                let mut bytes_used = 0usize;
                let window = entries.into_iter().skip(start).take(library_cover_window::WINDOW);
                for entry in recent.into_iter().chain(window) {
                    if read_generation.load(Ordering::Acquire) != revision { break; }
                    if result.iter().any(|(id, _)| id == &entry.id) { continue; }
                    if let Some(bytes) = library_cover::load(&library, &entry) {
                        if bytes_used.saturating_add(bytes.len()) > 8 * 1024 * 1024 { break; }
                        bytes_used += bytes.len();
                        result.push((entry.id, Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes))));
                    }
                }
                (result, preview)
            }).await;
            let _ = this.update(cx, |this, cx| {
                if generation.load(Ordering::Acquire) != revision || this.book.is_some() { return; }
                let (covers, preview) = covers;
                this.library_covers = covers.into_iter().collect();
                if let Some((id, preview)) = preview.filter(|(id, preview)| this.entries.iter().any(|entry|
                    entry.id == *id && entry.progress.as_ref().is_some_and(|progress| preview.matches(progress)))) {
                    this.progress_previews.insert(id, preview);
                }
                cx.notify();
            });
        }).detach();
    }

    fn refresh_library(&mut self, pending: Option<(String, Progress)>, cx: &mut Context<Self>) {
        let Some(library) = self.library.clone() else { return };
        let request_id = self.request_id;
        let pending_revision = pending.as_ref().and_then(|(id, _)| {
            self.save_order.1.lock().ok().and_then(|revisions| revisions.get(id).copied())
        });
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move {
                library.books().map(|entries| (entries, library.progress_previews().unwrap_or_default()))
            }).await;
            let _ = this.update(cx, |this, cx| {
                if !library_refresh_is_current(this.request_id, request_id, this.book.is_some()) { return; }
                match result {
                    Ok((mut entries, previews)) => {
                        let pending = pending.filter(|(id, _)| this.save_order.1.lock().ok()
                            .is_some_and(|revisions| progress_revision_is_current(&revisions, id, pending_revision)));
                        overlay_pending_progress(&mut entries, pending);
                        this.entries = entries;
                        this.progress_previews = previews;
                        this.refresh_library_covers(cx);
                    }
                    Err(error) => this.status = format!("Could not refresh library: {error}"),
                }
                cx.notify();
            });
        }).detach();
    }

    fn remove_book(&mut self, id: String, cx: &mut Context<Self>) {
        if self.removing || self.importing_backup || self.book.is_some() || self.remove_pending.as_deref() != Some(id.as_str()) { return; }
        let Some(library) = self.library.clone() else { return; };
        // Invalidate older refreshes and pending progress writes before the
        // background removal; serialize with writes already in flight.
        self.request_id = self.request_id.wrapping_add(1);
        let request_id = self.request_id;
        let order = self.save_order.clone();
        if let Ok(mut revisions) = order.1.lock() {
            let revision = revisions.entry(id.clone()).or_default();
            *revision = revision.wrapping_add(1);
        } else {
            self.status = "Could not remove book: progress lock unavailable.".into();
            cx.notify();
            return;
        }
        self.remove_pending = None;
        self.removing = true;
        self.status = "Removing book…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (result, entries) = cx.background_executor().spawn(async move {
                let result = match order.0.lock() {
                    Ok(_guard) => library.remove(&id),
                    Err(_) => Err("progress lock unavailable".into()),
                };
                let entries = library.books();
                if result.is_ok() || entries.as_ref().is_ok_and(|books| books.iter().all(|book| book.id != id)) {
                    if let Some(directory) = data_dir() {
                        audio::remove_saved_speech(&directory, &id);
                    }
                }
                (result, entries)
            }).await;
            let _ = this.update(cx, |this, cx| {
                this.removing = false;
                if this.request_id != request_id || this.book.is_some() { return; }
                if let Ok(entries) = entries { this.entries = entries; this.refresh_library_covers(cx); }
                else if let Err(error) = entries { this.status = format!("Could not refresh library: {error}"); cx.notify(); return; }
                this.status = match result {
                    Ok(()) => "Book removed from library.".into(),
                    Err(error) => format!("Could not completely remove book: {error}"),
                };
                cx.notify();
            });
        }).detach();
    }

    fn load_saved(&mut self, entry: BookEntry, cx: &mut Context<Self>) {
        self.load_saved_with_intent(entry, false, cx);
    }
    fn load_saved_with_intent(&mut self, entry: BookEntry, autoplay: bool, cx: &mut Context<Self>) {
        if self.removing || self.importing_backup { return; }
        self.sleep_timer.cancel();
        self.chapter_sleep_target = None;
        self.remove_pending = None;
        let Some(library) = self.library.clone() else {
            return;
        };
        self.cover_revision.fetch_add(1, Ordering::AcqRel);
        self.library_covers.clear();
        self.request_id = self.request_id.wrapping_add(1);
        let request_id = self.request_id;
        self.playback.store(false, Ordering::Release);
        self.cancel_chapter_preload();
        self.playback = Arc::new(AtomicBool::new(false));
        self.playing = false;
        self.audio_state = None;
        self.active_word = None;
        self.preparation_history = preparation_history::PreparationHistory::default();
        self.status = "Opening book…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let bytes = library.read_book(&entry.id)?;
                    let book: Book = match entry.format {
                        BookFormat::Epub => reader_epub::parse_epub(&bytes)?,
                        BookFormat::ParsedJson => {
                            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?
                        }
                    };
                    if book.chapters.is_empty() {
                        return Err("Book has no readable chapters".to_string());
                    }
                    Ok((entry, book))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.request_id != request_id {
                    return;
                }
                match result {
                    Ok((entry, book)) => {
                        let ch = entry
                            .progress
                            .as_ref()
                            .and_then(|p| book.chapters.iter().position(|c| c.id == p.chapter_id))
                            .unwrap_or_else(|| book.first_linear_chapter());
                        let sentence = entry
                            .progress
                            .as_ref()
                            .map(|p| reader_library::resolve_sentence_progress(&book.chapters[ch], p))
                            .unwrap_or(0);
                        s.finished_at = entry.progress.as_ref().filter(|progress| progress.finished_at(&book.chapters[ch], sentence))
                            .map(|_| (ch, sentence));
                        let completion_ms = entry.progress.as_ref().and_then(|progress|
                            progress.chapter_completion_ms(&book.chapters[ch], sentence));
                        s.book_key = Some(entry.id);
                        s.chapter = ch;
                        s.sentence = sentence;
                        s.playback_recovery = None;
                        s.reset_played_audio();
                        s.reset_audio_durations();
                        s.book = Some(Arc::new(book));
                        s.timeline_details_open = false;
                        s.reader_options_open = false;
                        s.sleep_open = false;
                        s.playback_speed_open = false;
                        s.sentence_position_request = None;
                        s.rebuild_blocks();
                        if sentence != 0 { s.request_sentence_position(); }
                        s.index_book(cx);
                        s.chapter_clock.restore_completion(ch, sentence + 1, completion_ms);
                        s.status.clear();
                        s.persist_progress(cx);
                        if autoplay { s.play(cx); } else { s.prepare_chapter(cx); }
                    }
                    Err(error) => s.status = format!("Could not open book: {error}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn import_backup(&mut self, cx: &mut Context<Self>) {
        if self.importing_backup || self.removing || self.book.is_some() { return; }
        let Some(library) = self.library.clone() else {
            self.status = "Local library unavailable; cannot import a backup.".into(); cx.notify(); return;
        };
        self.remove_pending = None;
        self.request_id = self.request_id.wrapping_add(1);
        let request_id = self.request_id;
        self.importing_backup = true;
        self.status = "Choose a web library backup…".into();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true, directories: false, multiple: false,
            prompt: Some("Choose a Narrator web library backup".into()),
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let selected = match prompt.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let Some(path) = selected else {
                let _ = this.update(cx, |this, cx| {
                    if this.request_id == request_id {
                        this.importing_backup = false;
                        this.status = "Import cancelled.".into();
                        this.refresh_library(None, cx);
                        cx.notify();
                    }
                });
                return;
            };
            let result = cx.background_executor().spawn(async move { import_backup_file(&library, &path) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.request_id != request_id { return; }
                this.importing_backup = false;
                match result {
                    Ok((report, entries, previews, preferences)) => {
                        this.entries = entries;
                        this.progress_previews = previews;
                        let has_settings = preferences.appearance.is_some() || preferences.follow.is_some()
                            || preferences.voice.is_some() || preferences.playback.is_some();
                        this.imported = preferences;
                        this.refresh_library_covers(cx);
                        this.status = format!("Imported {} books; {} already in library.{}", report.added, report.already_present,
                            if has_settings { " Imported settings are available to apply." } else { "" });
                    }
                    Err(error) => this.status = error,
                }
                cx.notify();
            });
        }).detach();
    }

    fn open(&mut self, dropped_path: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.removing || self.importing_backup { return; }
        self.update_sleep_timer(false, cx);
        self.remove_pending = None;
        let pending = self.progress_snapshot();
        self.persist_progress(cx);
        let pending_revision = pending.as_ref().and_then(|(id, _)| {
            self.save_order.1.lock().ok().and_then(|revisions| revisions.get(id).copied())
        });
        self.request_id = self.request_id.wrapping_add(1);
        let request_id = self.request_id;
        self.playback.store(false, Ordering::Release);
        self.cancel_chapter_preload();
        self.playback = Arc::new(AtomicBool::new(false));
        self.playing = false;
        self.audio_state = None;
        self.active_word = None;
        self.preparation_history = preparation_history::PreparationHistory::default();
        let prompt = dropped_path.is_none().then(|| cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open an EPUB".into()),
        }));
        self.status = if prompt.is_some() { "Choose an EPUB…" } else { "Opening EPUB…" }.into();
        cx.notify();
        let library = self.library.clone();
        cx.spawn(async move |this, cx| {
            let selected = match prompt {
                Some(prompt) => match prompt.await {
                    Ok(Ok(Some(paths))) => paths.into_iter().next(),
                    _ => None,
                },
                None => dropped_path,
            };
            let Some(path) = selected else {
                let _ = this.update(cx, |s, cx| {
                    if s.request_id != request_id {
                        return;
                    }
                    s.status = "Open cancelled.".into();
                    if s.book.is_none() && s.entries.is_empty() { s.refresh_library(None, cx); }
                    s.prepare_chapter(cx);
                    cx.notify();
                });
                return;
            };
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                    let (book, entry) = if let Some(library) = &library {
                        let (entry, book) = library.import_with_book(
                            &bytes,
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_millis() as u64,
                        )?;
                        (book, Some(entry))
                    } else {
                        (reader_epub::parse_epub(&bytes)?, None)
                    };
                    let entries = library
                        .as_ref()
                        .and_then(|library| library.books().ok())
                        .unwrap_or_default();
                    Ok::<_, String>((book, entry, entries))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.request_id != request_id {
                    return;
                }
                match loaded {
                    Ok((book, mut entry, mut entries)) if !book.chapters.is_empty() => {
                        s.sleep_timer.cancel();
                        s.chapter_sleep_target = None;
                        // A more recent selection while the picker or parser was
                        // open must supersede this earlier snapshot.
                        let pending = pending.filter(|(id, _)| s.save_order.1.lock().ok()
                            .is_some_and(|revisions| progress_revision_is_current(&revisions, id, pending_revision)));
                        if let Some(entry) = entry.as_mut() {
                            overlay_pending_progress(std::slice::from_mut(entry), pending.clone());
                        }
                        overlay_pending_progress(&mut entries, pending);
                        s.status = format!("{} chapters", book.chapters.len());
                        let ch = entry
                            .as_ref()
                            .and_then(|entry| entry.progress.as_ref())
                            .and_then(|p| book.chapters.iter().position(|c| c.id == p.chapter_id))
                            .unwrap_or_else(|| book.first_linear_chapter());
                        let sentence = entry
                            .as_ref()
                            .and_then(|entry| entry.progress.as_ref())
                            .map(|p| reader_library::resolve_sentence_progress(&book.chapters[ch], p))
                            .unwrap_or(0);
                        s.finished_at = entry.as_ref().and_then(|entry| entry.progress.as_ref())
                            .filter(|progress| progress.finished_at(&book.chapters[ch], sentence)).map(|_| (ch, sentence));
                        let completion_ms = entry.as_ref().and_then(|entry| entry.progress.as_ref())
                            .and_then(|progress| progress.chapter_completion_ms(&book.chapters[ch], sentence));
                        s.book_key = entry.map(|entry| entry.id);
                        s.entries = entries;
                        s.playback_recovery = None;
                        s.reset_played_audio();
                        s.reset_audio_durations();
                        s.book = Some(Arc::new(book));
                        s.timeline_details_open = false;
                        s.reader_options_open = false;
                        s.sleep_open = false;
                        s.playback_speed_open = false;
                        s.chapter = ch;
                        s.sentence = sentence;
                        s.sentence_position_request = None;
                        s.rebuild_blocks();
                        if sentence != 0 { s.request_sentence_position(); }
                        s.index_book(cx);
                        s.chapter_clock.restore_completion(ch, sentence + 1, completion_ms);
                        s.persist_progress(cx);
                        s.prepare_chapter(cx);
                    }
                    Ok(_) => {
                        s.status = "This EPUB contains no readable chapters.".into();
                        if s.book.is_none() && s.entries.is_empty() { s.refresh_library(None, cx); }
                    },
                    Err(error) => {
                        s.status = format!("Could not open EPUB: {error}");
                        if s.book.is_none() && s.entries.is_empty() { s.refresh_library(None, cx); }
                    },
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn return_to_library(&mut self, cx: &mut Context<Self>) {
        if self.importing_backup || self.removing { return; }
        self.sleep_timer.cancel();
        self.chapter_sleep_target = None;
        self.sleep_open = false;
        self.playback_speed_open = false;
        self.reader_options_open = false;
        let pending = self.progress_snapshot();
        self.persist_progress(cx);
        self.request_id = self.request_id.wrapping_add(1);
        self.playback.store(false, Ordering::Release);
        self.cancel_chapter_preload();
        self.playback = Arc::new(AtomicBool::new(false));
        self.playing = false;
        self.audio_state = None;
        self.active_word = None;
        self.preparation_history = preparation_history::PreparationHistory::default();
        self.playback_recovery = None;
        self.reset_played_audio();
        self.reset_audio_durations();
        self.book = None;
        self.sentence_position_request = None;
        self.speech_index = None;
        self.book_key = None;
        self.search_index = None;
        self.page_indicator = Default::default();
        self.cancel_search();
        self.search_open = false;
        self.chapters_open = false;
        self.rebuild_blocks();
        overlay_pending_progress(&mut self.entries, pending.clone());
        self.status = "Your library".into();
        self.refresh_library(pending, cx);
        cx.notify();
    }
    fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search_open { self.close_search(window, cx); }
        else if self.book.is_some() {
            self.timeline_drag = None;
            self.timeline_hover = None;
            self.chapters_open = false;
            self.reader_options_open = false;
            self.sleep_open = false;
            self.playback_speed_open = false;
            self.search_open = true;
            self.search_keyboard.reset();
            self.clear_search_query(window, cx);
            cx.notify();
        }
    }
    fn change_chapter(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else {
            return;
        };
        let next = self
            .chapter
            .saturating_add_signed(delta)
            .min(book.chapters.len().saturating_sub(1));
        if next == self.chapter { return; }
        let at_boundary = if delta < 0 { next == 0 } else { next + 1 == book.chapters.len() };
        let chapter = &book.chapters[next];
        let hidden = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
        let has_track = chapter.sentences.len() > hidden;
        let book = book.clone();
        self.select_chapter(&book, next, cx);
        if at_boundary {
            // The activated navigation button has just left the tab order.
            if has_track { window.focus(&self.chapter_track_focus, cx); }
            else { window.blur(cx); }
        }
    }
    fn select_chapter(&mut self, rendered: &Arc<Book>, index: usize, cx: &mut Context<Self>) {
        if !rendered_chapter_is_current(self.book.as_ref(), rendered, index) { return; }
        self.sentence_position_request = None;
        self.playback_recovery = None;
        let timer_expired = self.acknowledge_chapter_sleep(cx) || self.update_sleep_timer(false, cx);
        self.playback.store(false, Ordering::Release);
        if self.chapter != index { self.reset_played_audio(); } else { self.remember_played_audio(); }
        self.playback = Arc::new(AtomicBool::new(false));
        self.chapter = index;
        if self.chapter_sleep_target.is_some() { self.chapter_sleep_target = Some(index); }
        self.sentence = 0;
        self.finished_at = None;
        self.playing = false;
        self.audio_state = None;
        self.active_word = None;
        self.preparation_history = preparation_history::PreparationHistory::default();
        self.chapter_clock = pace_estimate::ChapterClock::default();
        self.registered_audio.clear();
        self.partially_submitted_audio = None;
        self.prepared_audio.clear();
        self.preparing_audio = None;
        self.chapters_open = false;
        self.rebuild_blocks();
        self.persist_progress(cx);
        self.status = if timer_expired { "Sleep timer finished. Playback paused." }
            else { "Chapter selected. Press Play to begin." }.into();
        self.prepare_chapter(cx);
        cx.notify();
    }
    fn toggle_chapters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chapters_open {
            self.chapters_open = false;
            self.chapter_keyboard.reset();
            window.focus(&self.chapters_trigger_focus, cx);
            cx.notify();
            return;
        }
        if self.book.as_ref().is_none_or(|book| book.chapters.is_empty()) { return; }
        self.timeline_drag = None;
        self.timeline_hover = None;
        if self.search_open { self.close_search(window, cx); }
        self.reader_options_open = false;
        self.sleep_open = false;
        self.playback_speed_open = false;
        self.reset_chapter_list();
        self.chapter_keyboard.reset();
        self.chapters_open = true;
        window.focus(&self.chapter_keyboard.handle("chapters-list", cx), cx);
        cx.notify();
    }
    fn reset_chapter_list(&mut self) {
        let total = self.book.as_ref().map_or(0, |book| book.chapters.len());
        self.chapter_list.reset(total);
        self.chapter_list.scroll_to(ListOffset {
            item_ix: self.chapter.min(total.saturating_sub(1)),
            offset_in_item: px(0.),
        });
    }
    fn select_chapter_from_list(&mut self, book: &Arc<Book>, index: usize, in_settings: bool,
        window: &mut Window, cx: &mut Context<Self>) {
        let open = if in_settings { self.reader_options_open } else { self.chapters_open };
        if !open || !rendered_chapter_is_current(self.book.as_ref(), book, index) { return; }
        if in_settings { self.toggle_reader_options(window, cx); }
        else { self.toggle_chapters(window, cx); }
        self.select_chapter(book, index, cx);
    }
    fn scroll_chapters(&mut self, forward: bool, cx: &mut Context<Self>) {
        if !(self.chapters_open || self.reader_options_open) || self.book.is_none() { return; }
        let height = self.chapter_list.viewport_bounds().size.height;
        if height <= px(0.) { return; }
        let distance = (height * 0.8).max(px(44.));
        self.chapter_list.scroll_by(if forward { distance } else { -distance });
        cx.notify();
    }

    fn select_adjacent_sentence(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let Some((chapter, sentence)) = adjacent_reading_sentence(book, self.chapter, self.sentence, forward) else {
            self.status = if forward {
                "Already at the last sentence."
            } else {
                "Already at the first sentence."
            }
            .into();
            cx.notify();
            return;
        };
        let chapter_changed = chapter != self.chapter;
        let was_completed = self.finished_at == Some((self.chapter, self.sentence));
        self.select_sentence(chapter, sentence, true, cx);
        if (chapter_changed || was_completed) && !self.playing { self.prepare_chapter(cx); }
    }

    /// Use the same cancellation and restart rules for clicks and buttons.
    fn select_sentence(&mut self, chapter: usize, sentence: usize, reveal: bool, cx: &mut Context<Self>) -> bool {
        if !self.book.as_ref().and_then(|book| book.chapters.get(chapter))
            .is_some_and(|chapter| sentence < chapter.sentences.len()) { return false; }
        self.playback_recovery = None;
        self.timeline_drag = None;
        self.sentence_position_request = None;
        let timer_expired = self.acknowledge_chapter_sleep(cx) || self.update_sleep_timer(false, cx);
        let restart = restart_after_sentence_selection(
            self.playing,
            self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire)),
        ) && !timer_expired;
        self.playback.store(false, Ordering::Release);
        if chapter != self.chapter {
            self.reset_played_audio();
            self.cancel_chapter_preload();
        } else {
            self.remember_played_audio();
        }
        self.playback = Arc::new(AtomicBool::new(false));
        self.playing = false;
        self.audio_state = None;
        self.active_word = None;
        self.preparation_history = preparation_history::PreparationHistory::default();
        self.chapter_clock = pace_estimate::ChapterClock::default();
        let chapter_changed = self.chapter != chapter;
        self.chapter = chapter;
        if self.chapter_sleep_target.is_some() { self.chapter_sleep_target = Some(chapter); }
        self.sentence = sentence;
        self.finished_at = None;
        if chapter_changed {
            self.rebuild_blocks();
        }
        if reveal { self.reveal_selected_sentence(); }
        self.persist_progress(cx);
        if restart {
            self.play(cx);
        } else {
            self.status = if timer_expired { "Sleep timer finished. Playback paused." }
                else { "Sentence selected. Press Play to begin." }.into();
            cx.notify();
        }
        timer_expired
    }
    fn reset_played_audio(&mut self) {
        self.played_audio = preparation_history::PlayedAudio::default();
        self.played_audio_revision = self.played_audio_revision.wrapping_add(1);
    }
    fn reset_audio_durations(&mut self) {
        self.audio_durations = Arc::default();
        self.speech_storage = None;
        self.saved_audio = Arc::default();
        self.estimated_sentence_ms = None;
        self.chapter_clock = pace_estimate::ChapterClock::default();
    }

    fn cancel_chapter_preload(&mut self) {
        if let Some(preload) = self.chapter_preload.take() { preload.cancel(); }
    }
    fn speech_location(&mut self, cx: &mut Context<Self>) -> Option<Arc<audio::SpeechLocation>> {
        let book_id = self.book_key.as_ref()?;
        let speed = if self.voice.fixed_generation_speed() { 100 } else { self.generation_speed };
        let scope = (self.voice, speed, self.precise_word_timing && !self.voice.times_own_words());
        if let Some((observed, location)) = &self.speech_storage {
            if *observed == scope && &location.book_id == book_id { return Some(location.clone()); }
        }
        let location = Arc::new(audio::SpeechLocation::new(data_dir()?, book_id.clone()));
        self.saved_audio = Arc::default();
        self.speech_storage = Some((scope, location.clone()));
        let watch = location.clone();
        cx.spawn(async move |reader, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let source = watch.clone();
                let snapshot = cx.background_executor().spawn(async move { source.observed_sentences() }).await;
                let current = reader.update(cx, |reader, cx| {
                    if !reader.speech_storage.as_ref().is_some_and(|(_, open)| Arc::ptr_eq(open, &watch)) { return false; }
                    if let Some(snapshot) = snapshot.filter(|snapshot| *snapshot != reader.saved_audio) {
                        reader.saved_audio = snapshot;
                        cx.notify();
                    }
                    true
                }).unwrap_or(false);
                if !current { break; }
            }
        }).detach();
        Some(location)
    }
    fn prepare_chapter(&mut self, cx: &mut Context<Self>) {
        self.cancel_chapter_preload();
        self.preparation_history = preparation_history::PreparationHistory::default();
        let Some(book) = self.book.clone() else { return; };
        let Some(chapter) = book.chapters.get(self.chapter) else { return; };
        if reading_progress::chapter_complete(chapter.sentences.len(), self.sentence,
            self.finished_at == Some((self.chapter, self.sentence))) { return; }
        let hidden = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
        let start = self.sentence.max(hidden);
        if start >= chapter.sentences.len() { return; }
        let preload = Arc::new(audio::ChapterPreload::new(self.chapter, hidden, start, chapter.sentences.len()));
        self.launch_chapter_preparation(book, preload, cx);
    }
    fn retry_chapter_preparation(&mut self, expected: &Arc<audio::ChapterPreload>, selected: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.playing || self.search_open || self.chapters_open || self.timeline_drag.is_some()
            || self.chapter != expected.chapter || self.sentence != selected
            || !self.chapter_preload.as_ref().is_some_and(|current| Arc::ptr_eq(current, expected)) { return; }
        let Some(book) = self.book.clone() else { return; };
        let Some(chapter) = book.chapters.get(self.chapter) else { return; };
        let hidden = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
        let Some(retry) = expected.retry_from(selected.max(hidden)) else { return; };
        window.focus(&self.chapter_track_focus, cx);
        self.launch_chapter_preparation(book, Arc::new(retry), cx);
        cx.notify();
    }
    fn launch_chapter_preparation(&mut self, book: Arc<Book>, preload: Arc<audio::ChapterPreload>, cx: &mut Context<Self>) {
        self.chapter_preload = Some(preload.clone());
        let worker = preload.clone();
        let durations = self.audio_durations.clone();
        let (path, voice, generation, precise) = (self.model.clone(), self.voice, self.generation_speed, self.precise_word_timing);
        let storage = self.speech_location(cx);
        cx.background_executor().spawn(async move {
            audio::prepare_chapter(path, voice, book, worker, durations, generation, precise, storage);
        }).detach();
        cx.spawn(async move |reader, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(80)).await;
                let current = reader.update(cx, |reader, cx| {
                    let current = reader.chapter_preload.as_ref().is_some_and(|shown| Arc::ptr_eq(shown, &preload));
                    if current { cx.notify(); }
                    current
                }).unwrap_or(false);
                if !current || !preload.running.load(Ordering::Acquire) { break; }
            }
        }).detach();
    }
    fn remember_played_audio(&mut self) {
        if let Some(played) = self.audio_state.as_ref().and_then(|state| state.played_history()) {
            self.played_audio.merge_chapter(self.chapter, &played);
        }
    }
    fn seek_timeline(&mut self, book: &Arc<Book>, chapter: usize, sentence: usize, cx: &mut Context<Self>) {
        if self.search_open || self.chapters_open || self.timeline_drag.is_some() || self.chapter != chapter
            || !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book)) { return; }
        self.seek_and_play(chapter, sentence, cx);
    }

    fn seek_and_play(&mut self, chapter: usize, sentence: usize, cx: &mut Context<Self>) {
        let timer_expired = self.select_sentence(chapter, sentence, true, cx);
        if start_after_timeline_seek(self.playing, timer_expired) { self.play(cx); }
    }

    fn recover_unpronounceable(&mut self, session: &Arc<AtomicBool>, book: &Arc<Book>, target: (usize, usize), cx: &mut Context<Self>) {
        if self.playing || self.search_open || self.chapters_open || self.reader_options_open || self.sleep_open || self.playback_speed_open
            || !Arc::ptr_eq(&self.playback, session)
            || !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book))
            || !self.playback_recovery.as_ref().is_some_and(|recovery|
                Arc::ptr_eq(&recovery.session, session) && Arc::ptr_eq(&recovery.book, book) && recovery.target == Some(target)) { return; }
        self.playback_recovery = None;
        let timer_expired = self.select_sentence(target.0, target.1, true, cx);
        if !timer_expired { self.play(cx); }
    }
    fn finish_timeline_drag(&mut self, book: &Arc<Book>, chapter: usize, target: usize, window: &Window, cx: &mut Context<Self>) {
        let Some(drag) = self.timeline_drag.as_ref().filter(|drag| drag.belongs_to(book, chapter)) else { return; };
        let same_viewport = drag.viewport == window.viewport_size();
        self.timeline_drag = None;
        if same_viewport {
            self.seek_timeline(book, chapter, target, cx);
        }
        cx.notify();
    }

    fn clear_timeline_interaction(&mut self, cx: &mut Context<Self>) {
        let dragging = self.timeline_drag.take().is_some();
        let hovering = self.timeline_hover.take().is_some();
        if dragging || hovering { cx.notify(); }
    }
    fn toggle_timeline_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let viewport = window.viewport_size();
        if (viewport.width >= px(COMPACT_CHAPTER_DETAILS_WIDTH) && !short_landscape(viewport)) || self.book.is_none()
            || self.search_open || self.chapters_open || self.timeline_drag.is_some() { return; }
        self.timeline_details_open = !self.timeline_details_open;
        self.timeline_details_scroll.set_offset(point(px(0.), px(0.)));
        if chapter_details_replace_prose(viewport) {
            let destination = if self.timeline_details_open { &self.timeline_stats_focus } else { &self.timeline_details_focus };
            window.focus(destination, cx);
        }
        cx.notify();
    }
    fn scroll_timeline_details(&self, forward: bool, cx: &mut Context<Self>) {
        if !self.timeline_details_open || self.search_open || self.chapters_open { return; }
        Self::scroll_player_panel(&self.timeline_details_scroll, forward, cx);
    }
    fn scroll_player_panel(scroll: &ScrollHandle, forward: bool, cx: &mut Context<Self>) {
        let offset = scroll.offset();
        let step = scroll.bounds().size.height * 0.8;
        let max = scroll.max_offset().y.max(px(0.));
        let next = (offset.y + if forward { -step } else { step }).clamp(-max, px(0.));
        if next != offset.y {
            scroll.set_offset(point(offset.x, next));
            cx.notify();
        }
    }
    /// The sentences of a chapter that are read out, without notes and tables.
    fn spoken_span(&self, index: usize, chapter: &Chapter) -> chapter_seek::TimelineSpan {
        let hidden = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
        chapter_seek::TimelineSpan::spoken(chapter.sentences.len(), hidden,
            self.speech_index.as_ref().and_then(|speech| speech.spoken_before(index)))
    }
    fn shown_note(&self) -> Option<(Arc<Book>, usize)> {
        let (book, index) = self.open_note.as_ref()?;
        let current = self.book.as_ref().filter(|current| std::ptr::eq(Arc::as_ptr(current), book.as_ptr()))?;
        (current.navigation.notes.get(*index)?.chapter == self.chapter).then(|| (current.clone(), *index))
    }
    /// Show a marker's note without disturbing playback. Clicking it again
    /// closes the note, and a marker inside a note leads back to the text.
    fn follow_note(&mut self, book: &Arc<Book>, index: usize, cx: &mut Context<Self>) {
        let Some(note) = book.navigation.notes.get(index) else { return; };
        if note.back {
            let (chapter, sentence) = note.target;
            self.open_note = None;
            self.select_sentence(chapter, sentence, true, cx);
            return;
        }
        let shown = self.shown_note().is_some_and(|(_, shown)| shown == index);
        self.open_note = (!shown).then(|| (Arc::downgrade(book), index));
        cx.notify();
    }
    fn note_card(&self, text_size: f32, reading_font: Option<&'static str>, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let (book, index) = self.shown_note()?;
        let palette = self.theme.palette();
        let note = &book.navigation.notes[index];
        let label = book.note_label(note);
        let text = gpui::SharedString::from(book.note_text(note));
        let target = note.target;
        // Moving would take speech along with it, so offer it only at rest.
        let can_move = !self.playing;
        let button = |id: &'static str, label: &'static str| div().id(id).px_3().py_2().flex_shrink_0().cursor_pointer()
            .text_color(rgb(palette.accent)).role(gpui::Role::Button).focusable()
            .focus_visible(move |style| style.border_2().border_color(rgb(palette.accent))).aria_label(label).child(label);
        Some(div().id("note-card").w_full().max_w(px(704.)).mx_auto().max_h(px(240.)).mb_2().flex().flex_col().flex_shrink_0().occlude()
            .rounded_lg().bg(rgb(palette.sheet)).border_1().border_color(rgb(palette.border)).text_color(rgb(palette.text))
            .child(div().flex().flex_shrink_0().items_center().pl_4().pr_2().text_sm()
                .child(div().id("note-title").flex_1().min_w_0().truncate().role(gpui::Role::Heading).aria_level(2)
                    .aria_label(label.clone()).font_weight(FontWeight::SEMIBOLD).child(label))
                .when(can_move, |row| row.child(button("show-note", "Show in book").on_click(cx.listener(move |this, _, _, cx| {
                    this.open_note = None;
                    this.select_sentence(target.0, target.1, true, cx);
                }))))
                .child(button("close-note", "Close").on_click(cx.listener(|this, _, _, cx| { this.open_note = None; cx.notify(); }))))
            .child(div().id("note-text").min_h_0().px_4().pb_3().overflow_y_scroll().aria_label(text.clone())
                .when_some(reading_font, |view, font| view.font_family(font))
                .text_size(px(text_size * 0.85)).line_height(gpui::relative(1.5)).child(text)))
    }
    fn skip_approximately_fifteen_seconds(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.search_open || self.chapters_open { return; }
        let Some(book) = self.book.clone() else { return; };
        let Some(chapter) = book.chapters.get(self.chapter) else { return; };
        let span = self.spoken_span(self.chapter, chapter);
        if let Some(target) = chapter_seek::approximate_skip_in_span(self.sentence, &span, forward) {
            self.seek_timeline(&book, self.chapter, target, cx);
        }
    }
    fn set_volume(&mut self, level: u32, cx: &mut Context<Self>) {
        let before = self.volume;
        self.volume.set(level);
        if before == self.volume { return; }
        if let Some(state) = &self.audio_state { state.set_volume(self.volume.level); }
        let revision = self.volume_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.volume_path.clone() {
            let saved = self.volume;
            let order = self.volume_save.clone();
            cx.spawn(async move |this, cx| {
                // Collapse rapid slider movement before scheduling disk work.
                cx.background_executor().timer(Duration::from_millis(200)).await;
                if order.1.load(Ordering::Acquire) != revision { return; }
                let work_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = work_order.0.lock().map_err(|_| "Volume settings lock unavailable".to_string())?;
                    if work_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    volume_settings::save(&path, saved)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save volume: {error}");
                            cx.notify();
                        }
                    });
                }
            }).detach();
        }
        cx.notify();
    }
    fn acknowledge_chapter_sleep(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(chapter) = self.chapter_sleep_target else { return false; };
        let Some((frame, rate)) = self.audio_state.as_ref().and_then(|state| state.finished_chapter_boundary(chapter)) else { return false; };
        self.chapter_sleep_target = None;
        if let Some(end) = self.book.as_ref().and_then(|book| book.chapters.get(chapter))
            .map(|chapter| chapter.sentences.len()).filter(|end| *end > 0) {
            let last = end - 1;
            if let Some(prefix) = self.chapter_prefix_ms(chapter, end) {
                self.chapter_clock.observe_stream(chapter, end, prefix, (0, frame), rate, self.playback_speed);
            }
            if (self.chapter, self.sentence) != (chapter, last) {
                let chapter_changed = self.chapter != chapter;
                self.chapter = chapter;
                self.sentence = last;
                self.sentence_position_request = None;
                if chapter_changed { self.rebuild_blocks(); }
                if self.follow_narration { self.reveal_sentence(); }
            }
            self.finished_at = Some((chapter, last));
        }
        self.status = "Sleep timer finished. Playback paused.".into();
        self.persist_progress(cx);
        cx.notify();
        true
    }

    fn clear_chapter_gate(&mut self) -> Result<(), String> {
        if let Some(state) = &self.audio_state {
            if state.chapter_gate_active() { state.release_chapter_gate()?; }
        }
        self.chapter_sleep_target = None;
        Ok(())
    }

    fn sleep_timer_active(&self) -> bool {
        self.chapter_sleep_target.is_some() || self.sleep_timer.seconds().is_some()
    }

    fn set_chapter_sleep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_none() || !self.reader_options_open || !self.sleep_open || self.sleep_timer_active() { return; }
        if let Err(error) = self.clear_chapter_gate() {
            self.status = error; cx.notify(); return;
        }
        if let Some(state) = &self.audio_state {
            if let Err(error) = state.request_chapter_gate(self.chapter) {
                self.status = format!("Could not set chapter timer: {error}"); cx.notify(); return;
            }
        }
        self.sleep_timer.cancel();
        self.chapter_sleep_target = Some(self.chapter);
        self.status = "Sleep timer set for the end of this chapter.".into();
        window.focus(&self.settings_keyboard.handle("sleep-toggle", cx), cx);
        cx.notify();
    }

    fn update_sleep_timer(&mut self, running: bool, cx: &mut Context<Self>) -> bool {
        if !self.sleep_timer.observe(Instant::now(), running) { return false; }
        if let Some(state) = &self.audio_state { state.set_paused(true); }
        self.status = "Sleep timer finished. Playback paused.".into();
        self.persist_progress(cx);
        cx.notify();
        true
    }

    fn set_sleep_timer(&mut self, minutes: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_none() || !self.reader_options_open || !self.sleep_open
            || self.sleep_timer_active() != minutes.is_none() { return; }
        if let Err(error) = self.clear_chapter_gate() {
            self.status = error; cx.notify(); return;
        }
        let running = self.playing && !self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire));
        if let Some(minutes) = minutes {
            self.sleep_timer.start(Duration::from_secs(minutes * 60), Instant::now(), running);
            self.status = format!("Sleep timer set for {minutes} minutes of playback.");
        } else {
            self.sleep_timer.cancel();
            self.status = "Sleep timer off.".into();
        }
        window.focus(&self.settings_keyboard.handle("sleep-toggle", cx), cx);
        cx.notify();
    }

    fn toggle_sleep_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.reader_options_open { return; }
        self.sleep_open = !self.sleep_open;
        self.playback_speed_open = false;
        if self.sleep_open {
            let focus = if self.sleep_timer_active() {
                self.settings_keyboard.handle("sleep-off", cx)
            } else {
                self.settings_keyboard.handle(("sleep-minutes", 5_usize), cx)
            };
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn sleep_settings(&self, palette: reader_theme::Palette, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let panel = div().id("sleep-panel").py_2().flex_shrink_0().bg(rgb(palette.bar));
        let button = |key: gpui::ElementId, label: String| {
            div().id(key).min_h(px(44.)).px_3().flex().items_center().rounded_md().bg(rgb(palette.sheet))
                .cursor_pointer().role(gpui::Role::Button).aria_label(label)
        };
        if self.sleep_timer_active() {
            let countdown = self.sleep_timer.seconds().map_or_else(|| "End of chapter".into(), sleep_timer::format_seconds);
            let reader = cx.weak_entity();
            let cancel = button("sleep-off".into(), "Cancel sleep timer".into())
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                    let _ = reader.update(cx, |this, cx| this.set_sleep_timer(None, window, cx));
                })
                .on_click(cx.listener(|this, _, window, cx| this.set_sleep_timer(None, window, cx)))
                .child("Cancel");
            return panel.child(div().id("sleep-active").flex().items_center().justify_between().gap_3()
                .rounded_md().border_1().border_color(rgb(palette.accent)).px_3().py_2()
                .role(gpui::Role::Group).aria_label(format!("Sleep timer: {countdown}"))
                .child(div().flex().flex_col()
                    .child(div().text_sm().text_color(rgb(palette.muted)).child("Sleep timer"))
                    .child(div().text_lg().child(countdown)))
                .child(self.settings_keyboard.control("sleep-off", cancel, palette.text, cx)));
        }
        panel.flex().flex_wrap().items_center().gap_2()
            .children([5_u64, 10, 15, 30, 45, 60].into_iter().map(|minutes| {
                let reader = cx.weak_entity();
                let key = ("sleep-minutes", minutes as usize);
                let preset = button(key.into(), format!("Sleep after {minutes} minutes of playback"))
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                        let _ = reader.update(cx, |this, cx| this.set_sleep_timer(Some(minutes), window, cx));
                    })
                    .on_click(cx.listener(move |this, _, window, cx| this.set_sleep_timer(Some(minutes), window, cx)))
                    .child(format!("{minutes}m"));
                self.settings_keyboard.control(key, preset, palette.text, cx)
            }))
            .child(self.settings_keyboard.control("sleep-chapter", button("sleep-chapter".into(), "Sleep at the end of this chapter".into())
                .on_a11y_action(gpui::AccessibleAction::Click, {
                    let reader = cx.weak_entity();
                    move |_, window, cx| { let _ = reader.update(cx, |this, cx| this.set_chapter_sleep(window, cx)); }
                })
                .on_click(cx.listener(|this, _, window, cx| this.set_chapter_sleep(window, cx)))
                .child("Chapter"), palette.text, cx))
    }

    fn finish_estimate_key(&self) -> Option<pace_estimate::FinishKey> {
        if !self.playing || self.audio_state.as_ref()?.paused.load(Ordering::Acquire) { return None; }
        let counts = self.speech_index.as_ref()?.counts(self.chapter, self.sentence)?;
        let book = self.book.as_ref()?;
        let end = book.chapters.get(self.chapter)?.sentences.len();
        let start = end.saturating_sub(counts.chapter_total);
        let range = self.sentence.max(start)..end;
        let (_, known) = self.audio_durations.chapter_and_narration(book, self.chapter, range.clone());
        if known.has_minimum() { return None; }
        let pace = self.remaining_pace(self.chapter, range, counts.book_remaining, known, true);
        let elapsed = self.chapter_clock.elapsed_ms_at_speed(self.chapter, self.sentence, self.playback_speed);
        let remaining = known.remaining_at_elapsed_ms(counts.book_remaining, pace, self.playback_speed, elapsed)?;
        (remaining > 0).then_some((self.chapter, self.sentence, self.playback_speed, pace, remaining))
    }

    fn chapter_prefix_ms(&self, chapter: usize, sentence: usize) -> Option<u64> {
        let counts = self.speech_index.as_ref()?.counts(chapter, sentence)?;
        let book = self.book.as_ref()?;
        let end = book.chapters.get(chapter)?.sentences.len();
        let start = end.saturating_sub(counts.chapter_total);
        let range = start..sentence;
        let known = self.audio_durations.in_range(book, chapter, range.clone());
        let pace = self.remaining_pace(chapter, range, counts.chapter_before, known, false);
        known.estimated_ms(counts.chapter_before, pace, self.playback_speed)
    }

    fn remaining_pace(&self, chapter: usize, range: Range<usize>, count: usize,
        known: pace_estimate::KnownDurations, include_later: bool,
    ) -> Option<u64> {
        self.speech_index.as_ref().and_then(|index| {
            let mut bytes = index.text_bytes(chapter, range)?;
            if include_later { bytes = bytes.saturating_add(index.later_linear_text_bytes(chapter)?); }
            known.text_pace_ms(count, bytes)
        }).or(self.estimated_sentence_ms)
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        self.visibility_pause = None;
        self.acknowledge_chapter_sleep(cx);
        if self.playing {
            if let Some(state) = &self.audio_state {
                let paused = !state.paused.load(Ordering::Acquire);
                self.set_active_playback_paused(paused, cx);
            }
            return;
        }
        self.start_playback(false, cx);
    }

    fn set_active_playback_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        if self.update_sleep_timer(!paused, cx) { return; }
        let Some(state) = &self.audio_state else { return; };
        if !paused && state.chapter_gate_active() {
            match state.chapter_gate_fired() {
                Err(error) => { self.status = error; cx.notify(); return; }
                Ok(true) if !state.chapter_gate_finished() => {
                    self.status = "Playback is pausing; try again shortly.".into(); cx.notify(); return;
                }
                Ok(true) => {
                    if let Err(error) = state.release_chapter_gate() { self.status = error; cx.notify(); return; }
                    self.chapter_sleep_target = None;
                }
                Ok(false) => {}
            }
        }
        state.set_paused(paused);
        self.playback_pause_changed(paused, if paused { "Paused." } else { "Playing." }, cx);
    }

    fn playback_pause_changed(&mut self, paused: bool, status: &str, cx: &mut Context<Self>) {
        self.follow_suspension.pause_changed(paused, Instant::now());
        self.status = status.into();
        self.persist_progress(cx);
        cx.notify();
    }

    fn playback_visibility_changed(&mut self, visibility: WindowVisibility, cx: &mut Context<Self>) {
        if self.background_playback || !self.playing || !self.playback.load(Ordering::Acquire) { return; }
        let Some(state) = self.audio_state.clone() else { return; };
        if visibility.is_visible() {
            let Some((previous, revision)) = self.visibility_pause.take() else { return; };
            if previous.ptr_eq(&Arc::downgrade(&state)) && !self.acknowledge_chapter_sleep(cx)
                && state.resume_after_visibility(revision)
                && !self.update_sleep_timer(true, cx) {
                self.playback_pause_changed(false, "Playing.", cx);
            }
        } else if !state.paused.load(Ordering::Acquire) && !self.acknowledge_chapter_sleep(cx)
            && !self.update_sleep_timer(false, cx) {
            if let Some(revision) = state.pause_for_visibility() {
                self.visibility_pause = Some((Arc::downgrade(&state), revision));
                self.playback_pause_changed(true, "Paused while the window is hidden.", cx);
            }
        }
    }

    fn toggle_background_playback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_background_playback(!self.background_playback, window, cx);
    }

    fn set_background_playback(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if enabled == self.background_playback { return; }
        self.background_playback = enabled;
        self.visibility_pause = None;
        if !enabled { self.playback_visibility_changed(window.visibility(), cx); }
        if let Some(path) = self.background_playback_path.clone() {
            let order = self.background_playback_save.clone();
            let revision = order.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
            cx.spawn(async move |this, cx| {
                let worker_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = worker_order.0.lock().map_err(|_| "Background playback settings lock unavailable".to_string())?;
                    if worker_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    background_playback::save(&path, enabled)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |reader, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            reader.status = format!("Could not save background playback: {error}");
                            cx.notify();
                        }
                    });
                }
            }).detach();
        }
        cx.notify();
    }

    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    fn publish_media_state(&mut self, cx: &mut Context<Self>) {
        self.sync_media_state(false, cx);
    }

    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    fn sync_media_state(&mut self, explicit_seek: bool, cx: &mut Context<Self>) {
        use media_session::{Playback, SENTENCE_US};
        #[cfg(target_os = "windows")]
        let Some(media_window) = self.media_window else { return; };
        let Some(book) = self.book.as_ref().filter(|_| self.background_playback) else {
            self.media = None;
            return;
        };
        let Some(chapter) = book.chapters.get(self.chapter) else {
            self.media = None;
            return;
        };
        let span = self.spoken_span(self.chapter, chapter);
        let Some(display) = span.display_index(self.sentence) else {
            self.media = None;
            return;
        };
        let in_sentence = self.chapter_clock.elapsed_ms_at_speed(self.chapter, self.sentence, 100)
            .unwrap_or(0).min((SENTENCE_US / 1000 - 1) as u64) as i64 * 1000;
        let length = (span.len() as i64).saturating_mul(SENTENCE_US);
        let position = if self.finished_at == Some((self.chapter, self.sentence))
            && display + 1 == span.len() { length }
            else { (display as i64).saturating_mul(SENTENCE_US).saturating_add(in_sentence) };
        let playback = if self.playing {
            if self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire)) {
                Playback::Paused
            } else { Playback::Playing }
        } else { Playback::Stopped };
        let view = media_session::View {
            book: book.clone(), chapter: self.chapter, position_us: position, length_us: length,
            playback, speed: self.playback_speed, volume: self.volume.level,
            previous: adjacent_reading_sentence(book, self.chapter, self.sentence, false).is_some(),
            next: adjacent_reading_sentence(book, self.chapter, self.sentence, true).is_some(),
        };
        if let Some(media) = self.media.as_ref().filter(|media| Arc::ptr_eq(&media.book, book)) {
            media.session.publish(view, explicit_seek);
            return;
        }
        let book = book.clone();
        let cover = self.library.clone().zip(self.book_key.clone());
        // Drop the old session before registering controls for the new book.
        self.media = None;
        #[cfg(target_os = "linux")]
        let (session, service, commands) = media_session::Session::new(view);
        #[cfg(target_os = "linux")]
        let worker = cx.background_executor().spawn(async move {
            if let Err(error) = service.run(cover).await { eprintln!("Linux media controls unavailable: {error}"); }
        });
        #[cfg(target_os = "windows")]
        let (session, commands) = match media_session::Session::new(media_window, view, cover) {
            Ok(session) => session,
            Err(error) => {
                eprintln!("Windows media controls unavailable: {error}");
                self.media_window = None;
                return;
            }
        };
        #[cfg(target_os = "macos")]
        let Some((session, commands)) = media_session::Session::new(view, cover) else { return; };
        let listener = cx.spawn(async move |reader, cx| {
            while let Ok(mut command) = commands.recv_async().await {
                let applied = command.applied.take();
                let result = reader.update(cx, |reader, cx| {
                    if !reader.background_playback
                        || !reader.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &command.book)) {
                        return false;
                    }
                    reader.handle_media_command(command, cx);
                    if applied.is_some() { reader.publish_media_state(cx); }
                    true
                });
                if let Some(reply) = applied {
                    let _ = reply.try_send(result.as_ref().is_ok_and(|&applied| applied));
                }
                if result.is_err() { break; }
            }
        });
        self.media = Some(DesktopMedia { book, session, _listener: listener,
            #[cfg(target_os = "linux")]
            _service: worker,
        });
    }

    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    fn handle_media_command(&mut self, command: media_session::Command, cx: &mut Context<Self>) {
        use media_session::{Action, SENTENCE_US};
        match command.action {
            Action::PlayPause => self.play(cx),
            action @ (Action::Play | Action::Pause) => {
                let pause = matches!(action, Action::Pause);
                self.visibility_pause = None;
                self.acknowledge_chapter_sleep(cx);
                if self.playing {
                    if self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire) != pause) {
                        self.set_active_playback_paused(pause, cx);
                    }
                } else if !pause {
                    self.start_playback(false, cx);
                }
            }
            Action::Stop => {
                if !self.playing { return; }
                self.visibility_pause = None;
                self.acknowledge_chapter_sleep(cx);
                self.update_sleep_timer(false, cx);
                self.remember_played_audio();
                self.persist_progress(cx);
                self.playback.store(false, Ordering::Release);
                self.playback = Arc::new(AtomicBool::new(false));
                self.audio_state = None;
                self.playing = false;
                self.active_word = None;
                self.active_until = None;
                self.status = "Playback stopped.".into();
                self.prepare_chapter(cx);
                cx.notify();
            }
            Action::Adjacent(forward) => {
                let before = (self.chapter, self.sentence);
                self.select_adjacent_sentence(forward, cx);
                if before != (self.chapter, self.sentence) { self.sync_media_state(true, cx); }
            }
            action @ (Action::Seek(_) | Action::SetPosition(_, _)) => {
                let Some(chapter) = command.book.chapters.get(self.chapter) else { return; };
                let span = self.spoken_span(self.chapter, chapter);
                let Some(current) = span.display_index(self.sentence) else { return; };
                let relative = matches!(action, Action::Seek(_));
                let index = match action {
                    Action::Seek(micros) => current.saturating_add_signed(media_session::sentence_step(micros)).min(span.len() - 1),
                    Action::SetPosition(track, micros) => {
                        if track != media_session::track_id(&command.book, self.chapter) || micros < 0 { return; }
                        if micros > (span.len() as i64).saturating_mul(SENTENCE_US) { return; }
                        usize::try_from(micros / SENTENCE_US).unwrap_or(usize::MAX).min(span.len() - 1)
                    }
                    _ => unreachable!(),
                };
                if index == current { return; }
                if let Some(target) = span.source_index(index) {
                    if relative { self.seek_and_play(self.chapter, target, cx); }
                    else { self.select_sentence(self.chapter, target, true, cx); }
                    self.sync_media_state(true, cx);
                }
            }
            Action::SetRate(rate) => self.set_playback_speed(rate, cx),
            Action::SetVolume(volume) => self.set_volume(volume, cx),
        }
    }

    /// Create a new output epoch, optionally kept paused from the outset.
    fn start_playback(&mut self, start_paused: bool, cx: &mut Context<Self>) {
        let Some(book) = self.book.clone() else {
            return;
        };
        self.visibility_pause = None;
        self.playback_recovery = None;
        let selected = (self.chapter, self.sentence);
        let (start_chapter, start_sentence) = self.finished_at.filter(|position| *position == selected)
            .and_then(|(chapter, sentence)| adjacent_sentence(&book, chapter, sentence, true)).unwrap_or(selected);
        let last_sentence = narration_last(&book, start_chapter, start_sentence);
        if last_sentence.is_none() {
            self.status = "No more readable sentences in this book.".into();
            cx.notify();
            return;
        }
        if start_chapter == self.chapter {
            self.finished_at = None;
            self.chapter_clock = pace_estimate::ChapterClock::default();
        } else if self.chapter_sleep_target == Some(self.chapter) {
            self.chapter_sleep_target = None;
        }
        self.follow_suspension.clear();
        if self.follow_narration { self.bring_sentence_near(); }
        let history_revision = self.played_audio_revision;
        let active = Arc::new(AtomicBool::new(true));
        self.playback = active.clone();
        self.playing = true;
        self.update_sleep_timer(!start_paused, cx);
        self.status = if start_paused { "Paused." } else { "Loading voice…" }.into();
        cx.notify();
        let path = self.model.clone();
        let recovery_book = book.clone();
        let voice = self.voice;
        let generation_speed = self.generation_speed;
        let playback_speed = self.playback_speed;
        let precise_word_timing = self.precise_word_timing;
        if let Some(cache) = &self.chapter_preload { cache.cancel(); }
        let preload = self.chapter_preload.as_ref().filter(|cache| cache.chapter == start_chapter).cloned();
        let durations = self.audio_durations.clone();
        let shared = Arc::new(audio::PlaybackState::with_preparation(preload, durations.clone()));
        shared.set_volume(self.volume.level);
        shared.set_speed(playback_speed);
        if start_paused { shared.set_paused(true); }
        if let Some(chapter) = self.chapter_sleep_target {
            if let Err(error) = shared.request_chapter_gate(chapter) {
                self.playback.store(false, Ordering::Release);
                self.playing = false;
                self.status = format!("Could not set chapter timer: {error}");
                cx.notify();
                return;
            }
        }
        self.audio_state = Some(shared.clone());
        self.playback_voice_loading = None;
        self.registered_audio.clear();
        self.partially_submitted_audio = None;
        self.prepared_audio.clear();
        self.preparation_history = preparation_history::PreparationHistory::default();
        self.preparing_audio = None;
        self.audio_waiting = false;
        self.estimated_sentence_ms = None;
        self.finish_estimate = None;
        let watch = shared.clone();
        let watch_active = active.clone();
        cx.spawn(async move |this, cx| {
            let mut warning_status = playback_status::WarningStatus::default();
            let mut played_seen: Option<(usize, Arc<preparation_history::PlayedAudio>)> = None;
            let mut duration_revision = durations.revision();
            while watch_active.load(Ordering::Acquire) {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let (position, global_warning, segment_warning) = watch.snapshot();
                // Completed output is published before removing the prepared entry.
                // Sample in this order so a handoff cannot hide a ready sentence.
                let prepared = watch.prepared_sentences();
                let submitted = watch.output_queue_snapshot();
                let history = watch.preparation_history();
                let played = watch.played_history();
                let preparing = watch.preparing_sentence();
                let voice_loading = watch.voice_loading();
                let output_waiting = watch.output_waiting();
                let completed_boundary = (output_waiting && position.is_none())
                    .then(|| watch.last_completed_boundary()).flatten();
                let estimate = watch.estimated_sentence_ms();
                let has_position = position.is_some();
                let _ = this.update(cx, |s, cx| {
                    if !Arc::ptr_eq(&s.playback, &watch_active)
                        || !watch_active.load(Ordering::Acquire)
                    {
                        return;
                    }
                    let observed_revision = durations.revision();
                    let mut changed = observed_revision != duration_revision;
                    duration_revision = observed_revision;
                    let remaining_before = s.sleep_timer.seconds();
                    let expired = s.update_sleep_timer(!watch.paused.load(Ordering::Acquire), cx);
                    changed |= expired || remaining_before != s.sleep_timer.seconds();
                    if let Some(estimate) = estimate {
                        if s.estimated_sentence_ms != estimate { s.estimated_sentence_ms = estimate; changed = true; }
                    }
                    if let Some(submitted) = submitted {
                        if s.registered_audio != submitted.complete || s.partially_submitted_audio != submitted.partial {
                            s.registered_audio = submitted.complete;
                            s.partially_submitted_audio = submitted.partial;
                            changed = true;
                        }
                    }
                    if let Some(prepared) = prepared {
                        if s.prepared_audio != prepared { s.prepared_audio = prepared; changed = true; }
                    }
                    if let Some(history) = history {
                        if s.preparation_history != history { s.preparation_history = history; changed = true; }
                    }
                    if let Some(preparing) = preparing {
                        if s.preparing_audio != preparing {
                            s.preparing_audio = preparing;
                            changed = true;
                        }
                    }
                    if let Some(stage) = voice_loading {
                        if s.playback_voice_loading != stage {
                            s.playback_voice_loading = stage;
                            changed = true;
                        }
                    }
                    let audio_waiting = output_waiting && s.preparing_audio.is_some() && s.playback_voice_loading.is_none()
                        && !watch.paused.load(Ordering::Acquire);
                    if s.audio_waiting != audio_waiting {
                        s.audio_waiting = audio_waiting;
                        changed = true;
                    }
                    if let Some(position) = &position {
                        let old_elapsed = s.chapter_clock.elapsed_at_speed(position.chapter, position.sentence, s.playback_speed);
                        let prefix_ms = if s.chapter_clock.at(position.chapter, s.sentence).is_some() {
                            Some(0)
                        } else {
                            s.chapter_prefix_ms(position.chapter, position.sentence)
                        };
                        if let Some(prefix_ms) = prefix_ms {
                            changed |= s.chapter_clock.observe_stream(position.chapter, position.sentence, prefix_ms,
                                (position.elapsed_frames, position.stream_frame), position.sample_rate, s.playback_speed);
                        }
                        changed |= old_elapsed != s.chapter_clock.elapsed_at_speed(position.chapter, position.sentence, s.playback_speed);
                    }
                    let selected = position.as_ref().map(|position| (position.chapter, position.sentence)).or_else(|| {
                        // A drained sentence advances the chapter control during a
                        // synthesis wait. Keep word paint and chapter handoff tied
                        // to the actual output position.
                        let (completed, frame, rate) = completed_boundary?;
                        if !audio_waiting || completed != (s.chapter, s.sentence) { return None; }
                        let chapter = s.book.as_ref()?.chapters.get(completed.0)?;
                        let after = s.sentence.checked_add(1)?;
                        let next = reader_epub::speech_cursor::next_spoken_sentence_in_chapter(chapter, after);
                        if next.is_none() && (after != chapter.sentences.len() || s.finished_at == Some(completed)) {
                            return None;
                        }
                        let boundary_sentence = next.unwrap_or(after);
                        let prefix = if s.chapter_clock.at(s.chapter, s.sentence).is_some() {
                            Some(0)
                        } else {
                            s.chapter_prefix_ms(s.chapter, boundary_sentence)
                        };
                        if let Some(prefix) = prefix {
                            changed |= s.chapter_clock.observe_stream(s.chapter, boundary_sentence, prefix,
                                (0, frame), rate, s.playback_speed);
                        }
                        if next.is_none() {
                            s.finished_at = Some(completed);
                            s.persist_progress(cx);
                            changed = true;
                        }
                        next.map(|sentence| (s.chapter, sentence))
                    });
                    if let Some((chapter, sentence)) = selected.filter(|selected| *selected != (s.chapter, s.sentence)) {
                        let chapter_changed = s.chapter != chapter;
                        s.chapter = chapter;
                        s.sentence = sentence;
                        s.sentence_position_request = None;
                        if chapter_changed { s.played_audio = preparation_history::PlayedAudio::default(); }
                        if s.follow_narration {
                            s.follow_suspension.refresh(Instant::now());
                            s.follow_suspension.advance();
                        }
                        if chapter_changed { s.rebuild_blocks(); }
                        s.persist_progress(cx);
                        changed = true;
                    }
                    if let Some(position) = position {
                        let active_word = position.word.map(|word| (position.sentence, word, position.word_asr_aligned));
                        if s.active_word != active_word {
                            s.active_until = if active_word.is_some() && !cx.reduce_motion() {
                                Instant::now().checked_add(highlight_motion::DURATION)
                            } else { None };
                            s.active_word = active_word;
                            changed = true;
                        }
                        if s.status == "Loading voice…"
                            && !watch.paused.load(Ordering::Acquire)
                        {
                            s.status = "Playing.".into();
                            changed = true;
                        }
                    } else {
                        if s.active_word.take().is_some() {
                            s.active_until = None;
                            changed = true;
                        }
                    }
                    if let Some(played) = played {
                        if !played_seen.as_ref().is_some_and(|(chapter, seen)| *chapter == s.chapter && Arc::ptr_eq(seen, &played)) {
                            changed |= s.played_audio.merge_chapter(s.chapter, &played);
                            played_seen = Some((s.chapter, played));
                        }
                    }
                    changed |= s.acknowledge_chapter_sleep(cx);
                    if let Some(deadline) = s.active_until {
                        if cx.reduce_motion() || s.active_word.is_none() || Instant::now() >= deadline {
                            s.active_until = None;
                        }
                        // Request the final opaque frame as well as intermediate frames.
                        changed = true;
                    }
                    if let Some(status) = warning_status.update(
                        &s.status, global_warning.as_deref(), segment_warning.as_deref(),
                        watch.paused.load(Ordering::Acquire), u64::from(has_position), has_position,
                    ) {
                        s.status = status;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        let finish_active = active.clone();
        cx.spawn(async move |this, cx| {
            let mut last: Option<(pace_estimate::FinishKey, Instant)> = None;
            while finish_active.load(Ordering::Acquire) {
                let request = this.update(cx, |reader, cx| {
                    if !Arc::ptr_eq(&reader.playback, &finish_active) { return None; }
                    let key = reader.finish_estimate_key();
                    if key.is_none() && reader.finish_estimate.take().is_some() { cx.notify(); }
                    Some(key)
                }).ok().flatten();
                let Some(key) = request else { break; };
                if key.is_none() { last = None; }
                if let Some(key) = key.filter(|key| !last.as_ref().is_some_and(|(previous, at)|
                    pace_estimate::compatible_finish_keys(*previous, *key) && at.elapsed() < Duration::from_secs(5))) {
                    let text = cx.background_executor().spawn(async move { estimated_finish_time(key.4) }).await;
                    last = Some((key, Instant::now()));
                    let _ = this.update(cx, |reader, cx| {
                        if !finish_active.load(Ordering::Acquire) || !Arc::ptr_eq(&reader.playback, &finish_active)
                            || !reader.finish_estimate_key().is_some_and(|current| pace_estimate::compatible_finish_keys(current, key)) { return; }
                        reader.finish_estimate = text.map(|text| (key, text));
                        cx.notify();
                    });
                }
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
        }).detach();
        let token = active.clone();
        let final_clock = shared.clone();
        let storage = self.speech_location(cx);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    audio::stream_audio_with_timing(path, voice, book, start_chapter, start_sentence, token, shared, generation_speed, precise_word_timing, playback_speed, storage)
                })
                .await;
            let observed = if result.is_err() { final_clock.last_presented_sentence() } else { None };
            let drained = if result.is_ok() { final_clock.drained_position() } else { None };
            let failed_sentence = if matches!(&result, Err(error) if error == "no pronounceable text") {
                final_clock.unpronounceable_sentence()
            } else { None };
            let drained_failed_sentence = if failed_sentence.is_some() {
                final_clock.drained_unpronounceable_sentence()
            } else { None };
            let final_history = final_clock.preparation_history();
            let final_played = final_clock.played_history();
            active.store(false, Ordering::Release);
            let _ = this.update(cx, |s, cx| {
                if Arc::ptr_eq(&s.playback, &active) {
                    s.playback_recovery = failed_sentence.map(|(chapter, sentence)| PlaybackRecovery {
                        session: active.clone(),
                        book: recovery_book.clone(),
                        failed: (chapter, sentence),
                        target: adjacent_sentence(&recovery_book, chapter, sentence, true),
                    });
                    if let Some(history) = final_history { s.preparation_history = history; }
                    s.update_sleep_timer(false, cx);
                    // A successful drain reaches the last sentence. An error
                    // may arrive between UI polls, so save only the latest
                    // sentence supported by the sampled presentation clock.
                    if let Some((chapter, last)) = if result.is_ok() { last_sentence } else { drained_failed_sentence.or(observed) } {
                        if let Some((frame, rate)) = drained {
                            let end = last + 1;
                            let prefix_ms = s.chapter_prefix_ms(chapter, end);
                            if let Some(prefix_ms) = prefix_ms {
                                s.chapter_clock.observe_stream(chapter, end, prefix_ms, (0, frame), rate, s.playback_speed);
                            }
                        }
                        if s.chapter != chapter || s.sentence != last {
                            s.sentence_position_request = None;
                        }
                        if s.chapter != chapter {
                            s.chapter = chapter;
                            s.played_audio = preparation_history::PlayedAudio::default();
                            s.rebuild_blocks();
                        }
                        s.sentence = last;
                    }
                    if let Some(played) = final_played {
                        s.played_audio.merge_chapter(s.chapter, &played);
                    }
                    s.finished_at = if result.is_ok() { last_sentence }
                        else { s.finished_at.filter(|position| *position == (s.chapter, s.sentence)) };
                    s.playing = false;
                    s.audio_state = None;
                    s.visibility_pause = None;
                    s.active_word = None;
                    s.persist_progress(cx);
                    s.status = match result {
                        Ok(()) => "Playback finished.".into(),
                        Err(e) if e == "no pronounceable text" => "A sentence could not be spoken.".into(),
                        Err(e) => format!("Playback failed: {e}"),
                    };
                    cx.notify();
                } else if s.played_audio_revision == history_revision
                    && s.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &recovery_book))
                    && final_played.is_some_and(|played| s.played_audio.merge_chapter(s.chapter, &played)) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn request_sentence_position(&mut self) {
        self.sentence_position_revision = self.sentence_position_revision.wrapping_add(1);
        self.sentence_position_request = Some(SentencePositionRequest {
            chapter: self.chapter,
            sentence: self.sentence,
            revision: self.sentence_position_revision,
        });
    }

    /// The spoken word's start in the current sentence. A gap between words
    /// keeps the last one.
    fn follow_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let following = self.playing && self.follow_narration && !self.follow_suspension.is_active()
            && self.sentence_position_request.is_none();
        let row = sentence_list_row(&self.blocks, self.sentence);
        match self.follow_scroll.frame(&self.list_state, following, row, !cx.reduce_motion(), window.scale_factor()) {
            follow_scroll::Frame::Draw => cx.notify(),
            follow_scroll::Frame::Wait => cx.on_next_frame(window, |this, window, cx| this.follow_frame(window, cx)),
            follow_scroll::Frame::Rest => {}
        }
    }

    fn follow_word_start(&mut self) -> Option<usize> {
        let place = (self.chapter, self.sentence);
        if let Some((_, word, _)) = self.active_word.as_ref().filter(|(sentence, ..)| *sentence == self.sentence) {
            self.follow_word = Some((place, word.start));
        }
        self.follow_word.filter(|(at, _)| *at == place).map(|(_, start)| start)
    }

    fn set_follow(&mut self, settings: follow_settings::FollowSettings, cx: &mut Context<Self>) {
        if self.follow_narration == settings.enabled && self.follow_position == settings.position { return; }
        self.follow_narration = settings.enabled;
        self.follow_position = settings.position;
        self.follow_suspension.clear();
        if settings.enabled && self.playing { self.bring_sentence_near(); }
        let revision = self.follow_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.follow_path.clone() {
            let order = self.follow_save.clone();
            cx.spawn(async move |this, cx| {
                let work_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = work_order.0.lock().map_err(|_| "Follow settings lock unavailable".to_string())?;
                    if work_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    follow_settings::save(&path, settings)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision { this.status = format!("Could not save follow settings: {error}"); cx.notify(); }
                    });
                }
            }).detach();
        }
        cx.notify();
    }

    fn toggle_follow(&mut self, cx: &mut Context<Self>) {
        self.set_follow(follow_settings::FollowSettings {
            enabled: !self.follow_narration,
            position: self.follow_position,
        }, cx);
    }

    fn choose_follow_position(&mut self, position: reading_follow::FollowPosition, cx: &mut Context<Self>) {
        if self.reader_options_open && self.follow_narration {
            self.set_follow(follow_settings::FollowSettings { enabled: true, position }, cx);
        }
    }

    fn resume_follow(&mut self, cx: &mut Context<Self>) {
        if !self.playing || !self.follow_narration || !self.follow_suspension.is_active() {
            return;
        }
        self.follow_suspension.clear();
        self.bring_sentence_near();
        cx.notify();
    }

    fn adjust_text_size(&mut self, increase: bool, cx: &mut Context<Self>) {
        let next = text_size_settings::step(self.text_size, increase);
        self.set_text_size(next, cx);
    }

    fn set_text_size(&mut self, next: u32, cx: &mut Context<Self>) {
        if !(14..=30).contains(&next) { return; }
        if next == self.text_size { return; }
        self.text_size = next;
        self.list_state.remeasure();
        let revision = self.text_size_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.text_size_path.clone() {
            let order = self.text_size_save.clone();
            cx.spawn(async move |this, cx| {
                let work_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = work_order.0.lock().map_err(|_| "Text size settings lock unavailable".to_string())?;
                    if work_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    text_size_settings::save(&path, next)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save text size: {error}"); cx.notify();
                        }
                    });
                }
            }).detach();
        }
        cx.notify();
    }

    fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        self.set_theme(self.theme.next(), cx);
    }

    fn set_theme(&mut self, next: reader_theme::Theme, cx: &mut Context<Self>) {
        if self.theme == next { return; }
        self.theme = next;
        let revision = self.theme_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.theme_path.clone() {
            let saved = self.theme;
            let order = self.theme_save.clone();
            cx.spawn(async move |this, cx| {
                let work_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = work_order.0.lock().map_err(|_| "Theme settings lock unavailable".to_string())?;
                    if work_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    theme_settings::save(&path, saved)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save theme: {error}"); cx.notify();
                        }
                    });
                }
            }).detach();
        }
        cx.notify();
    }

    fn apply_imported_appearance(&mut self, cx: &mut Context<Self>) {
        let Some(appearance) = self.imported.appearance else { return; };
        if let Some(theme) = appearance.theme { self.set_theme(reader_theme::Theme::from_name(theme.name()), cx); }
        if let Some(size) = appearance.text_size { self.set_text_size(size, cx); }
        self.status = "Imported appearance applied.".into();
        cx.notify();
    }

    fn apply_imported_follow(&mut self, cx: &mut Context<Self>) {
        let Some(follow) = self.imported.follow else { return; };
        let position = match follow.position {
            Some(reader_library::web_appearance::WebScrollPosition::Top) => reading_follow::FollowPosition::Top,
            Some(reader_library::web_appearance::WebScrollPosition::Center) => reading_follow::FollowPosition::Center,
            None => self.follow_position,
        };
        self.set_follow(follow_settings::FollowSettings { enabled: follow.enabled.unwrap_or(self.follow_narration), position }, cx);
        self.status = "Imported auto-scroll settings applied.".into();
        cx.notify();
    }

    fn toggle_precise_word_timing(&mut self, cx: &mut Context<Self>) {
        self.set_precise_word_timing(!self.precise_word_timing, cx);
    }

    fn set_precise_word_timing(&mut self, next: bool, cx: &mut Context<Self>) {
        if next == self.precise_word_timing { return; }
        self.precise_word_timing = next;
        self.cancel_chapter_preload();
        let revision = self.timing_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.timing_path.clone() {
            let order = self.timing_save.clone();
            cx.spawn(async move |this, cx| {
                let worker_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = worker_order.0.lock().map_err(|_| "Timing settings lock unavailable".to_string())?;
                    if worker_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    timing_settings::save(&path, next)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save word timing setting: {error}"); cx.notify();
                        }
                    });
                }
            }).detach();
        }
        self.status = if self.playing { "Word timing setting applies to the next playback session." } else { "Word timing setting updated." }.into();
        if !self.playing { self.prepare_chapter(cx); }
        cx.notify();
    }

    fn choose_playback_speed(&mut self, next: u32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.playback_speed_open { return; }
        self.playback_speed_open = false;
        self.set_playback_speed(next, cx);
        window.focus(&self.playback_speed_focus, cx);
        cx.notify();
    }

    fn toggle_reader_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_none() { return; }
        self.clear_timeline_interaction(cx);
        self.reader_options_open = !self.reader_options_open;
        if self.reader_options_open {
            if self.search_open { self.close_search(window, cx); }
            self.chapters_open = false;
            self.reset_chapter_list();
        }
        self.sleep_open = false;
        self.playback_speed_open = false;
        self.settings_keyboard.reset();
        if self.reader_options_open {
            window.focus(&self.settings_keyboard.handle("settings-close", cx), cx);
        } else {
            window.focus(&self.reader_options_focus, cx);
        }
        cx.notify();
    }

    fn toggle_playback_speed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_none() { return; }
        self.clear_timeline_interaction(cx);
        self.playback_speed_open = !self.playback_speed_open;
        self.sleep_open = false;
        self.reader_options_open = false;
        window.focus(&self.playback_speed_focus, cx);
        cx.notify();
    }

    fn set_playback_speed(&mut self, next: u32, cx: &mut Context<Self>) {
        if !playback_speed::valid(next) || self.playback_speed == next { return; }
        self.acknowledge_chapter_sleep(cx);
        self.playback_speed = next;
        let revision = self.playback_speed_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.playback_speed_path.clone() {
            let order = self.playback_speed_save.clone();
            cx.spawn(async move |this, cx| {
                let worker_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = worker_order.0.lock().map_err(|_| "Playback speed settings lock unavailable".to_string())?;
                    if worker_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    playback_speed::save(&path, next)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save playback speed: {error}"); cx.notify();
                        }
                    });
                }
            }).detach();
        }
        if let Some(state) = &self.audio_state { state.set_speed(next); }
        self.finish_estimate = None;
        cx.notify();
    }

    fn choose_generation_speed(&mut self, next: u32, cx: &mut Context<Self>) {
        if self.reader_options_open && self.book.is_some() && !self.search_open && !self.chapters_open
            && !self.voice.fixed_generation_speed() {
            self.set_generation_speed(next, cx);
        }
    }

    fn set_generation_speed(&mut self, next: u32, cx: &mut Context<Self>) {
        if !generation_speed::valid(next) || next == self.generation_speed { return; }
        let affects_audio = !self.voice.fixed_generation_speed();
        if affects_audio {
            self.acknowledge_chapter_sleep(cx);
            self.cancel_chapter_preload();
            self.reset_played_audio();
            self.reset_audio_durations();
        }
        self.generation_speed = next;
        let revision = self.generation_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.generation_path.clone() {
            let order = self.generation_save.clone();
            cx.spawn(async move |this, cx| {
                let worker_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = worker_order.0.lock().map_err(|_| "Generation settings lock unavailable".to_string())?;
                    if worker_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    generation_settings::save(&path, next)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save generation speed: {error}"); cx.notify();
                        }
                    });
                }
            }).detach();
        }
        if !affects_audio {
            cx.notify();
        } else if self.playing {
            let paused = self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire))
                || self.update_sleep_timer(false, cx);
            self.playback.store(false, Ordering::Release);
            self.playback = Arc::new(AtomicBool::new(false));
            self.playing = false;
            self.audio_state = None;
            self.active_word = None;
            self.start_playback(paused, cx);
        } else { self.prepare_chapter(cx); cx.notify(); }
    }

    fn apply_imported_playback(
        &mut self,
        imported: WebPlayback,
        setting: ImportedPlaybackSetting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.book.is_some() || self.importing_backup || self.removing || self.imported.playback != Some(imported) {
            return;
        }
        match setting {
            ImportedPlaybackSetting::Volume(value) => self.set_volume(value, cx),
            ImportedPlaybackSetting::Speed(value) => self.set_playback_speed(value, cx),
            ImportedPlaybackSetting::Background(value) => self.set_background_playback(value, window, cx),
            ImportedPlaybackSetting::Generation(value) => self.set_generation_speed(value, cx),
            ImportedPlaybackSetting::WordTiming(value) => self.set_precise_word_timing(value, cx),
        }
        self.status = format!("Applied imported {}.", setting.label()).into();
        cx.notify();
    }

    fn choose_voice(&mut self, voice: audio::VoiceChoice, cx: &mut Context<Self>) {
        if self.reader_options_open && self.book.is_some() && !self.search_open && !self.chapters_open {
            self.set_voice(voice, cx);
        }
    }

    fn set_voice(&mut self, voice: audio::VoiceChoice, cx: &mut Context<Self>) {
        if self.voice == voice { return; }
        self.acknowledge_chapter_sleep(cx);
        // Cancel by identity as well as liveness: an old worker can finish
        // after this click while non-preemptible inference is still running.
        let was_playing = self.playing;
        let was_paused = self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire))
            || self.update_sleep_timer(false, cx);
        self.persist_progress(cx);
        self.playback.store(false, Ordering::Release);
        self.playback = Arc::new(AtomicBool::new(false));
        self.playing = false;
        self.audio_state = None;
        self.active_word = None;
        self.voice = voice;
        self.cancel_chapter_preload();
        self.reset_played_audio();
        self.reset_audio_durations();
        let revision = self.voice_save.1.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        if let Some(path) = self.voice_path.clone() {
            let saved = self.voice;
            let order = self.voice_save.clone();
            cx.spawn(async move |this, cx| {
                let work_order = order.clone();
                let result = cx.background_executor().spawn(async move {
                    let _guard = work_order.0.lock().map_err(|_| "Voice settings lock unavailable".to_string())?;
                    if work_order.1.load(Ordering::Acquire) != revision { return Ok(()); }
                    voice_settings::save(&path, saved)
                }).await;
                if let Err(error) = result {
                    let _ = this.update(cx, |this, cx| {
                        if order.1.load(Ordering::Acquire) == revision {
                            this.status = format!("Could not save voice: {error}");
                            cx.notify();
                        }
                    });
                }
            }).detach();
        }
        if was_playing {
            self.start_playback(was_paused, cx);
        } else {
            self.status = match self.voice.speaker_label() {
                Some(speaker) => format!("{} – {speaker} selected. Press Play to start.", self.voice.name()),
                None => format!("{} selected. Press Play to start.", self.voice.name()),
            };
            self.prepare_chapter(cx);
            cx.notify();
        }
    }
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let follow_word = self.follow_word_start();
        let viewport = window.viewport_size();
        if self.timeline_drag.as_ref().is_some_and(|drag| drag.viewport != viewport) {
            self.timeline_drag = None;
            self.timeline_hover = None;
        }
        let width = f32::from(viewport.width);
        let short_landscape = self.book.is_some() && short_landscape(viewport);
        let details_in_reading_pane = chapter_details_replace_prose(viewport) && !self.search_open && !self.chapters_open;
        let compact_timeline = short_landscape || width < COMPACT_CHAPTER_DETAILS_WIDTH;
        let wide_reading_layout = width > 900. && !short_landscape;
        let reading_page = self.search_index.as_ref()
            .and_then(|index| index.reading_page_for(self.chapter, self.sentence));
        let columns = if width >= 1024. { 5 } else if width >= 768. { 4 } else if width >= 640. { 3 } else { 2 };
        // Keep card widths below the wrap boundary after GPUI rounds layout coordinates.
        let card_width = ((width - 40. - 16. * (columns - 1) as f32) / columns as f32).floor().max(100.);
        let theme = self.theme;
        let palette = theme.palette();
        let timeline_colors = theme.timeline_colors();
        let timeline_fill_colors = theme.timeline_fill_colors();
        let text_size = self.text_size as f32;
        let reading_font = self.reading_font;
        let page_indicator = self.page_indicator.element(reading_page, wide_reading_layout,
            cx.reduce_motion(), palette, reading_font);
        let interface_font = self.interface_font;
        let active_opacity = highlight_motion::opacity(self.active_until, Instant::now(), cx.reduce_motion(),
            highlight_motion::CONTRAST_FLOOR);
        let title = self
            .book
            .as_ref()
            .map(|book| book.place_name(self.chapter, self.sentence))
            .unwrap_or_else(|| "Narrator".into());
        let blocks = self.blocks.clone();
        let selected = self.sentence;
        let playback_active = self.playing;
        let playback_paused = self.audio_state.as_ref().is_some_and(|state| state.paused.load(Ordering::Acquire));
        let transport_label = match (playback_active, playback_paused) {
            (false, _) => "Play",
            (true, true) => "Resume playback",
            (true, false) => "Pause playback",
        };
        let waiting_for_audio = playback_active && !playback_paused && self.audio_waiting;
        let active_word = self.active_word.clone();
        let preload = self.chapter_preload.as_ref().filter(|preload| preload.chapter == self.chapter)
            .and_then(|preload| preload.snapshot());
        let voice_loading = if playback_active { self.playback_voice_loading }
            else { preload.as_ref().and_then(|progress| progress.voice_loading) };
        let play_loading = playback_status::transport_loading(
            playback_active, playback_paused, false, voice_loading.is_some(), &self.status);
        let cached_audio = preload.as_ref().map_or(&[][..], |progress| progress.ready.as_slice());
        let idle_preload = preload.as_ref().filter(|_| !playback_active);
        let waiting_audio = idle_preload.map_or(0..0, |progress| progress.waiting.clone());
        let idle_preparing = idle_preload.and_then(|progress| progress.preparing);
        let preparing_audio = self.preparing_audio.filter(|(chapter, _)| self.playing && *chapter == self.chapter)
            .map(|(_, sentence)| sentence).or(idle_preparing);
        let reading_chapter = self.chapter;
        let recovery = self.playback_recovery.as_ref().filter(|recovery| !self.playing
            && Arc::ptr_eq(&self.playback, &recovery.session)
            && self.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &recovery.book)));
        let failed_selection = recovery.is_some_and(|recovery| recovery.failed == (reading_chapter, selected));
        let job_audio = self.registered_audio.iter().chain(&self.prepared_audio)
            .filter(move |&&((chapter, _), _)| playback_active && chapter == reading_chapter)
            .map(|&((_, sentence), aligned)| (sentence, aligned));
        let unavailable_background = theme.unavailable_sentence_background();
        let rendered_book = self.book.clone();
        let rendered_chapter = self.chapter;
        let displayed_selected = if selected == 0 {
            rendered_book.as_ref().and_then(|book| book.chapters.get(rendered_chapter))
                .and_then(|chapter| reader_epub::speech_cursor::next_spoken_sentence_in_chapter(chapter, selected))
                .unwrap_or(selected)
        } else {
            selected
        };
        let weak_reader = cx.weak_entity();
        let follow_list = self.list_state.clone();
        let follow_suspended = self.follow_suspension.is_active();
        let follow_enabled = self.follow_narration && self.playing && !follow_suspended;
        let sentence_position_request = self.sentence_position_request.filter(|request|
            request.chapter == self.chapter && request.sentence == self.sentence);
        let follow_position = self.follow_position;
        let follow_distance = self.follow_scroll.distance();
        if self.follow_scroll.schedule(follow_enabled) {
            cx.on_next_frame(window, |this, window, cx| this.follow_frame(window, cx));
        }
        let reading =
            list(self.list_state.clone(), move |index, _, _| {
                if index == 0 {
                    let Some(book) = rendered_book.as_ref() else { return div().into_any_element(); };
                    if rendered_chapter >= book.chapters.len() { return div().into_any_element(); }
                    let title = book.place_name(rendered_chapter, 0);
                    let number = format!("Chapter {} of {}", rendered_chapter + 1, book.chapters.len());
                    return div().w_full().px_5().pt_4().pb_8().flex().flex_col().items_center().gap_2()
                        .child(div().id("reading-chapter-number").role(gpui::Role::Label).aria_label(number.clone())
                            .aria_value(number.clone()).text_xs().text_color(rgb(palette.muted)).child(number.to_uppercase()))
                        .when(!matches!(blocks.first(), Some(ReadingBlock::Text { chapter_heading: true, .. })),
                            |header| header.child(div().id("reading-chapter-heading").w_full().text_center().text_xl().font_weight(FontWeight::MEDIUM)
                                .role(gpui::Role::Heading).aria_level(2).aria_label(title.clone())
                                .when_some(reading_font, |view, font| view.font_family(font)).child(title)))
                        .into_any_element();
                }
                let index = index - 1;
                if index == blocks.len() {
                    let Some(book) = rendered_book.clone() else { return div().into_any_element(); };
                    let chapter = rendered_chapter;
                    let title = book.chapters.get(chapter).map(|entry| entry.title.trim())
                        .filter(|title| !title.is_empty()).map(str::to_owned)
                        .unwrap_or_else(|| format!("Chapter {}", chapter + 1));
                    let end = format!("End of {title}");
                    let footer = div().w_full().border_t_1().border_color(rgb(palette.border))
                        .pt_6().pb_8().flex().flex_col().items_center().gap_4()
                        .text_center().text_sm().text_color(rgb(palette.muted))
                        .child(div().id("reading-end-label").role(gpui::Role::Label).aria_label(end.clone())
                            .aria_value(end.clone()).child(end));
                    let end_of_chapter = div().w_full().px_5().pt_12();
                    if chapter + 1 >= book.chapters.len() {
                        let finished = "You’ve reached the end of the book";
                        return end_of_chapter.child(footer.child(div().id("reading-book-end-label").role(gpui::Role::Label)
                            .aria_label(finished).aria_value(finished).child(finished))).into_any_element();
                    }
                    let accessible_reader = weak_reader.clone();
                    let accessible_book = book.clone();
                    let click_reader = weak_reader.clone();
                    return end_of_chapter.child(footer.child(div().id("continue-next-chapter").min_h(px(44.)).px_5()
                        .flex().items_center().justify_center().rounded_md().cursor_pointer()
                        .bg(rgb(palette.button)).text_color(rgb(palette.button_text))
                        .role(gpui::Role::Button).focusable().aria_label("Continue to next chapter")
                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                            let _ = accessible_reader.update(cx, |this, cx| {
                                if this.chapter == chapter { this.select_chapter(&accessible_book, chapter + 1, cx); }
                            });
                        })
                        .on_click(move |_, _, cx| {
                            let _ = click_reader.update(cx, |this, cx| {
                                if this.chapter == chapter { this.select_chapter(&book, chapter + 1, cx); }
                            });
                        }).child("Continue to next chapter  ›"))).into_any_element();
                }
                match &blocks[index] {
                    ReadingBlock::Text {
                        text,
                        formatting,
                        sentences,
                        kind,
                        level,
                        indent,
                        chapter_heading,
                    } => {
                        let selected_range = sentences
                            .iter()
                            .find(|(_, i)| *i == displayed_selected)
                            .map(|(r, _)| r.clone());
                        let word_range = active_word.as_ref().and_then(|(i, word, _)| {
                            let sentence = sentences.iter().find(|(_, id)| id == i)?.0.clone();
                            let range = sentence.start.checked_add(word.start)?
                                ..sentence.start.checked_add(word.end)?;
                            (range.end <= sentence.end
                                && text.is_char_boundary(range.start)
                                && text.is_char_boundary(range.end))
                            .then_some(range)
                        });
                        let row_request = sentence_position_request.filter(|_| selected_range.is_some());
                        let target = selected_range.as_ref().map(|range| match follow_word.filter(|_| row_request.is_none()) {
                            Some(word) if text.is_char_boundary(range.start + word) && range.start + word < range.end => range.start + word,
                            _ => range.start,
                        });
                        let sentence_end = selected_range.as_ref().filter(|_| row_request.is_some() || follow_word.is_none())
                            .and_then(|range| text.get(range.clone())
                                .and_then(|slice| slice.char_indices().next_back().map(|(offset, _)| range.start + offset)));
                        let styled = StyledText::new(text.clone());
                        let text_layout = styled.layout().clone();
                        // Readiness belongs to the timeline; only a sentence that
                        // cannot be read aloud is marked in the text.
                        let backgrounds = sentences.iter()
                            .filter(|(_, id)| failed_selection && *id == displayed_selected)
                            .map(|(range, _)| (range.clone(), unavailable_background)).collect::<Vec<_>>();
                        let styled = styled.with_highlights(
                            paragraph_highlights_for_theme(formatting, selected_range.filter(|_| !failed_selection), word_range, &backgrounds, theme,
                                active_opacity, playback_active),
                        );
                        let notes: Vec<_> = match (&rendered_book, sentences.first(), sentences.last()) {
                            (Some(book), Some((_, first)), Some((_, last))) => {
                                let all = book.navigation.notes_in(rendered_chapter);
                                let before = book.navigation.notes.partition_point(|note| note.chapter < rendered_chapter);
                                let from = all.partition_point(|note| note.sentence < *first);
                                let to = all.partition_point(|note| note.sentence <= *last);
                                all[from..to].iter().enumerate().filter_map(|(at, note)| {
                                    let sentence = &sentences.iter().find(|(_, id)| *id == note.sentence)?.0;
                                    Some((sentence.start + note.start..sentence.start + note.end, before + from + at))
                                }).collect()
                            }
                            _ => Vec::new(),
                        };
                        let (ranges, taps): (Vec<_>, Vec<_>) = reading_layout::tap_targets(text, sentences, &notes).into_iter().unzip();
                        let reader = weak_reader.clone();
                        let click_book = rendered_book.clone();
                        let interactive = InteractiveText::new(("paragraph", index), styled)
                            .on_click(ranges, move |range_ix, _, app| {
                                if let Some(tap) = taps.get(range_ix).copied() {
                                    let _ = reader.update(app, |this, cx| {
                                        let sentence = match tap {
                                            reading_layout::Tap::Note(note) => {
                                                if let Some(book) = this.book.clone().filter(|_| this.chapter == rendered_chapter) { this.follow_note(&book, note, cx); }
                                                return;
                                            }
                                            reading_layout::Tap::Sentence(sentence) => sentence,
                                        };
                                        if rendered_sentence_is_current(
                                            this.book.as_ref(), click_book.as_ref(),
                                            this.chapter, rendered_chapter, sentence,
                                        ) && !this.book.as_ref().is_some_and(|book| book.chapters[rendered_chapter].sentences[sentence].is_silent()) {
                                            let timer_expired = this.select_sentence(rendered_chapter, sentence, false, cx);
                                            if start_after_timeline_seek(this.playing, timer_expired) { this.play(cx); }
                                        }
                                    });
                                }
                            });
                        let heading_level = (kind.as_deref() == Some("heading"))
                            .then(|| level.unwrap_or(2).clamp(1, 6));
                        let interactive = if let Some(level) = heading_level {
                            div().id(("epub-heading", index)).role(gpui::Role::Heading)
                                .aria_level(usize::from(level)).aria_label(text.clone())
                                .child(interactive).into_any_element()
                        } else {
                            interactive.into_any_element()
                        };
                        let mut row = div();
                        if kind.as_deref() == Some("blockquote") {
                            row.text_style().font_style = Some(FontStyle::Italic);
                        }
                        let row = row
                            .w_full()
                            .relative()
                            .px_5()
                            .pb_4()
                            .when_some(reading_font, |view, font| view.font_family(font))
                            .text_size(px(text_size))
                            .line_height(px(text_size * 1.9))
                            .when(kind.as_deref() == Some(reading_layout::LINE), |view| view.pb_0())
                            .when(kind.as_deref() == Some("paragraph"), |view| view.pb(px(text_size * 1.5)))
                            .when_some(heading_level, |view, level| {
                                let factor = match level {
                                    1 => 1.75, 2 => 1.5, 3 => 1.25, _ => 1.1,
                                };
                                view.text_size(px(text_size * factor))
                                    .line_height(px((text_size * factor * 1.35).max(text_size * 1.9)))
                                    .pb(px(text_size * factor * 0.75))
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(*chapter_heading, |view| view.text_center())
                            .when(kind.as_deref() == Some("blockquote"), |view| {
                                view.pl_6().text_color(rgb(palette.quote))
                            })
                            .when(kind.as_deref() == Some("list-item"), |view| view.pl_6())
                            .when(*indent != 0, |view| view.pl(px(20. + reading_layout::indent_width(*indent, text_size))))
                            .child(interactive)
                            .when(kind.as_deref() == Some("blockquote"), |view| view.child(
                                div().absolute().left(px(14.)).top_0().bottom(px(16.))
                                    .w(px(2.)).bg(rgb(palette.muted))));
                        if follow_enabled || row_request.is_some() {
                            if let Some(target) = target {
                                let weak = weak_reader.clone();
                                let book = rendered_book.clone();
                                let list = follow_list.clone();
                                let distance = follow_distance.clone();
                                let text_end = text.len();
                                return row.child(canvas(
                                    |_, _, _| (),
                                    move |bounds, (), window, app| {
                                        let Some(position) = text_layout.position_for_index(target) else { return; };
                                        let viewport = list.viewport_bounds();
                                        let offset = list.logical_scroll_top();
                                        let line_height: f32 = text_layout.line_height().into();
                                        let y: f32 = position.y.into();
                                        let sentence_height = sentence_end.and_then(|end| text_layout.position_for_index(end))
                                            .map(|end| { let end_y: f32 = end.y.into(); (end_y - y).max(0.) + line_height });
                                        let Some(request) = row_request else {
                                            let place = |at: gpui::Point<gpui::Pixels>| (f32::from(at.x), f32::from(at.y));
                                            let drift = if app.reduce_motion() { 0. } else {
                                                text_layout.position_for_index(0).zip(text_layout.position_for_index(text_end))
                                                    .map_or(0., |(first, last)| reading_follow::drift(place(position),
                                                        target as f32 / text_end.max(1) as f32, line_height,
                                                        place(first), place(last), [bounds.left().into(), bounds.top().into(),
                                                            bounds.right().into(), bounds.bottom().into()]))
                                            };
                                            distance.set(reading_follow::line_delta(y, line_height, sentence_height,
                                                viewport.top().into(), viewport.bottom().into(), follow_position)
                                                .map(|delta| (delta + drift, line_height)));
                                            return;
                                        };
                                        let height = sentence_height.unwrap_or(line_height);
                                        if !y.is_finite() || !height.is_finite() || height <= 0. || viewport.bottom() <= viewport.top() {
                                            return;
                                        }
                                        let delta = reading_follow::reveal_delta(y, height, viewport.top().into(), viewport.bottom().into());
                                        window.on_next_frame(move |_, app| {
                                            let _ = weak.update(app, |reader, cx| {
                                                let current = reader.list_state.logical_scroll_top();
                                                let same_book = reader.book.as_ref().zip(book.as_ref())
                                                    .is_some_and(|(a, b)| Arc::ptr_eq(a, b));
                                                if same_book && reader.text_size as f32 == text_size
                                                    && reader.chapter == rendered_chapter && reader.sentence == selected
                                                    && reader.sentence_position_request == Some(request)
                                                    && reader.list_state.viewport_bounds() == viewport
                                                    && current.item_ix == offset.item_ix
                                                    && current.offset_in_item == offset.offset_in_item {
                                                    reader.sentence_position_request = None;
                                                    if let Some(delta) = delta { reader.list_state.scroll_by(px(delta)); }
                                                    cx.notify();
                                                }
                                            });
                                        });
                                    },
                                ).absolute().inset_0()).into_any_element();
                            }
                        }
                        row.into_any_element()
                    }
                    ReadingBlock::Image { image, alt } => match image {
                        Some(image) => div()
                            .id(("reading-illustration", index))
                            .w_full()
                            .px_5()
                            .pb_4()
                            .when(!alt.trim().is_empty(), |frame| frame.role(gpui::Role::Image).aria_label(alt.clone()))
                            .child(
                                img(image.clone())
                                    .w_full()
                                    .h(px(320.))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .into_any_element(),
                        None => div()
                            .px_5()
                            .pb_4()
                            .text_sm()
                            .child(if alt.is_empty() {
                                "Image unavailable".to_string()
                            } else {
                                format!("Image: {alt}")
                            })
                            .into_any_element(),
                    },
                }
            })
            .size_full()
            .py_4();
        let entries = if self.book.is_none() {
            let mut entries = self.entries.clone();
            entries.sort_by_key(|entry| std::cmp::Reverse(entry.progress.as_ref().map_or(entry.added_at_ms, |progress| progress.updated_at_ms)));
            entries
        } else {
            Vec::new()
        };
        let results = self
            .search_results
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, result)| {
                let rendered = self.book.clone();
                let chapter = rendered.as_ref().and_then(|book| book.chapters.get(result.chapter_index));
                let title = rendered.as_ref().map(|book| book.place_name(result.chapter_index, result.sentence_index)).unwrap_or_default();
                let sentence = chapter.and_then(|chapter| chapter.sentences.get(result.sentence_index))
                    .map(|sentence| sentence.text.clone()).unwrap_or_default();
                let (label, matched) = search_context::excerpt(&sentence, &result.bytes, 30, 60)
                    .map(|(label, range)| (label, Some(range))).unwrap_or((sentence, None));
                let highlight = matched.map(|range| (range, HighlightStyle {
                    background_color: Some(rgb(theme.search_match_background()).into()), color: Some(rgb(palette.text).into()), ..Default::default()
                }));
                let accessible_label = format!("{title}, chapter {}, page {}. {label}", result.chapter_index + 1, result.page_number);
                let accessible_reader = cx.entity().downgrade();
                let accessible_book = rendered.clone();
                let accessible_result = result.clone();
                let revision = self.search_revision;
                let id = format!("search-result-{revision}-{i}");
                self.search_keyboard.control(("search-result-slot", i), div()
                    .id(id)
                    .cursor_pointer()
                    .min_h(px(44.)).px_2().py_1().flex().flex_col().flex_shrink_0().text_sm()
                    .line_height(px(18.))
                    .role(gpui::Role::Button).aria_label(accessible_label)
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                        if let Some(book) = &accessible_book {
                            let _ = accessible_reader.update(cx, |this, cx| {
                                if this.search_revision == revision { this.open_result(accessible_result.clone(), book, window, cx); }
                            });
                        }
                    })
                    .child(div().truncate().text_color(rgb(palette.accent)).child(format!("{title} · Chapter {}, Page {}", result.chapter_index + 1, result.page_number)))
                    .child(div().line_clamp(2).child(StyledText::new(label).with_highlights(highlight.into_iter())))
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            if this.search_revision == revision {
                                if let Some(book) = &rendered { this.open_result(result.clone(), book, window, cx); }
                            }
                        }),
                    ), palette.text, cx)
            })
            .collect::<Vec<_>>();
        let chapter_track = self.book.as_ref().and_then(|book| {
            let chapter = book.chapters.get(self.chapter)?;
            let hidden = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
            let total = chapter.sentences.len().saturating_sub(hidden);
            if total == 0 { return None; }
            let current = self.sentence.saturating_sub(hidden).min(total - 1);
            let preparing = preparing_audio.filter(|&s| s >= hidden && s - hidden < total).map(|s| s - hidden);
            // Count only sentences whose synthesis and ring writes finished.
            let ahead: Vec<_> = if self.playing { self.registered_audio.iter()
                .filter_map(|&((c, s), _)| (c == self.chapter && s >= hidden && s - hidden > current && s - hidden < total)
                    .then(|| s - hidden)).collect() } else { Vec::new() };
            let mut prepared: Vec<_> = job_audio.clone().chain(cached_audio.iter().copied())
                .filter_map(|(s, _)| (s >= hidden && s - hidden > current && s - hidden < total
                    && ahead.binary_search(&(s - hidden)).is_err()).then(|| s - hidden)).collect();
            prepared.sort_unstable(); prepared.dedup();
            let mut aligned: Vec<_> = job_audio.clone().chain(cached_audio.iter().copied())
                .filter_map(|(s, asr)| (asr && s >= hidden && s - hidden > current && s - hidden < total)
                    .then(|| s - hidden)).collect();
            aligned.sort_unstable(); aligned.dedup();
            let waiting = waiting_audio.start.saturating_sub(hidden).min(total)..waiting_audio.end.saturating_sub(hidden).min(total);
            Some((book.clone(), self.chapter, hidden, total, current, ahead, prepared, aligned, preparing, waiting))
        });
        let chapters = self.book.as_ref().filter(|book| {
            !book.chapters.is_empty() && (self.chapters_open || self.reader_options_open)
        }).map(|book| {
            let book = book.clone();
            let reader = cx.weak_entity();
            let down = reader.clone();
            let up = reader.clone();
            let current = self.chapter;
            let in_settings = self.reader_options_open;
            let height = px(book.chapters.len().min(2) as f32 * 44.)
                .min((window.viewport_size().height * 0.25 - px(40.)).max(px(44.)));
            let keyboard = if in_settings { &self.settings_keyboard } else { &self.chapter_keyboard };
            let row_keyboard = keyboard.clone();
            let scroll_rows = self.chapter_list.clone();
            let rows = list(self.chapter_list.clone(), move |index, _, cx| {
                let title = book.place_name(index, 0);
                let accessible_reader = reader.clone();
                let accessible_book = book.clone();
                let click_reader = reader.clone();
                let click_book = book.clone();
                let row = div().id(("chapter-choice", index)).w_full().min_h(px(44.)).px_3().flex().items_center().gap_3().cursor_pointer()
                    .role(gpui::Role::Button).focusable()
                    .aria_label(format!("Chapter {}: {}{}", index + 1, title, if index == current { ", current" } else { "" }))
                    .focus_visible(|style| style.border_1().border_color(rgb(palette.accent)))
                    .when(index == current, |row| row.bg(rgb(theme.search_match_background())))
                    .child(div().w(px(32.)).text_color(rgb(palette.accent)).child(format!("{}", index + 1)))
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                        let _ = accessible_reader.update(cx, |this, cx|
                            this.select_chapter_from_list(&accessible_book, index, in_settings, window, cx));
                    })
                    .on_click(move |_, window, cx| {
                        let _ = click_reader.update(cx, |this, cx|
                            this.select_chapter_from_list(&click_book, index, in_settings, window, cx));
                    });
                let focus = row_keyboard.handle(("chapter-choice", index), cx);
                row_keyboard.bind(row, focus, palette.text, Some((scroll_rows.clone(), index))).into_any_element()
            }).w_full().when(in_settings, |list| list.h(height)).when(!in_settings, |list| list.h_full());
            let panel = div().id("chapters-list")
                .when(in_settings, |panel| panel.flex_shrink_0())
                .when(!in_settings, |panel| panel.flex_1().min_h_0())
                .role(gpui::Role::ScrollView).aria_label("Chapter list").focusable()
                .focus_visible(|style| style.border_1().border_color(rgb(palette.accent)))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.modifiers.modified() { return; }
                    let forward = match event.keystroke.key.as_str() {
                        "down" | "pagedown" => true,
                        "up" | "pageup" => false,
                        _ => return,
                    };
                    this.scroll_chapters(forward, cx);
                    cx.stop_propagation();
                }))
                .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| {
                    let _ = down.update(cx, |this, cx| this.scroll_chapters(true, cx));
                })
                .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| {
                    let _ = up.update(cx, |this, cx| this.scroll_chapters(false, cx));
                })
                .child(rows);
            if in_settings {
                self.settings_keyboard.control("chapters-list", panel, palette.text, cx)
            } else { panel.track_focus(&keyboard.handle("chapters-list", cx)) }
        });
        let (header_chapters, settings_chapters) = if self.chapters_open { (chapters, None) }
            else { (None, chapters) };
        let player_width = if short_landscape { (width * 0.55).clamp(320., 400.) } else { width.min(704.) };
        let transport_width = player_width - if short_landscape { 1. } else { 0. };
        let control_width = px(if transport_width >= 372. { 48. } else { 44. });
        let inset = px(if transport_width >= 336. { 4. } else { 0. });
        let play_width = (px(transport_width) - control_width * 6. - inset * 2.).clamp(px(48.), px(72.));
        let footer_keyboard = !self.search_open && !self.chapters_open && !self.reader_options_open && !self.sleep_open;
        let transport_keyboard = footer_keyboard && !self.playback_speed_open;
        // GPUI uses the tracked handle's tab order when an element supplies one.
        let tab_focus = |handle: &FocusHandle, enabled| handle.clone().tab_index(0).tab_stop(enabled);
        let button = |id: &'static str, width: Pixels| {
            div().id(id).w(width).h(px(52.)).flex_shrink_0().flex().items_center().justify_center()
                .rounded(px(24.)).role(gpui::Role::Button)
                .focus_visible(|style| style.border_2().border_color(rgb(palette.accent)))
        };
        let chapter_button = |next: bool| {
            let enabled = if next {
                self.book.as_ref().is_some_and(|book| self.chapter + 1 < book.chapters.len())
            } else { self.chapter > 0 };
            let (id, label, icon) = if next {
                ("next", if enabled { "Next chapter" } else { "Next chapter unavailable" }, PlayerIcon::Next)
            } else {
                ("prev", if enabled { "Previous chapter" } else { "Previous chapter unavailable" }, PlayerIcon::Previous)
            };
            let step = if next { 1 } else { -1 };
            let reader = cx.weak_entity();
            button(id, control_width).aria_label(label)
                .child(player_icon(icon, if enabled { palette.text } else { palette.muted }))
                .when(enabled, |button| button.cursor_pointer().focusable()
                    .when(transport_keyboard, |button| button.tab_index(0))
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                        let _ = reader.update(cx, |this, cx| this.change_chapter(step, window, cx));
                    })
                    .on_click(cx.listener(move |this, _, window, cx| this.change_chapter(step, window, cx))))
        };
        let skip_button = |forward: bool| {
            let (id, label, text) = if forward {
                ("skip-forward-approx", "Skip forward approximately 15 seconds", "+15")
            } else {
                ("skip-back-approx", "Skip back approximately 15 seconds", "−15")
            };
            let reader = cx.weak_entity();
            button(id, control_width).cursor_pointer().focusable().aria_label(label).child(text)
                .when(transport_keyboard, |button| button.tab_index(0))
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                    let _ = reader.update(cx, |this, cx| this.skip_approximately_fifteen_seconds(forward, cx));
                })
                .on_click(cx.listener(move |this, _, _, cx| this.skip_approximately_fifteen_seconds(forward, cx)))
        };
        let sleep_active = self.sleep_timer_active();
        let speed_button = button("playback-speed", control_width).cursor_pointer()
            .track_focus(&tab_focus(&self.playback_speed_focus, footer_keyboard))
            .aria_label(format!("Playback speed {} percent. Choose speed", self.playback_speed))
            .aria_expanded(self.playback_speed_open)
            .on_a11y_action(gpui::AccessibleAction::Click, {
                let reader = cx.weak_entity();
                move |_, window, cx| { let _ = reader.update(cx, |this, cx| this.toggle_playback_speed(window, cx)); }
            })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_playback_speed(window, cx)))
            .child(format!("{}×", self.playback_speed as f32 / 100.));
        let speed_control = div().relative().flex_shrink_0().child(speed_button)
            .when(self.playback_speed_open, |control| {
                let trigger_bounds = Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
                let measured = trigger_bounds.clone();
                let choice_height = px(44.);
                let choice_width = px(76.);
                let available = (viewport.height - px(112.)).max(choice_height);
                let columns = if available < choice_height * 3. && width >= 248. { 3 }
                    else if available < choice_height * 6. && width >= 172. { 2 }
                    else { 1 };
                let panel_height = choice_height * playback_speed::PRESETS.len().div_ceil(columns) as f32;
                let choices = playback_speed::PRESETS.into_iter().rev().map(|speed| {
                    let reader = cx.weak_entity();
                    let selected = self.playback_speed == speed;
                    let label = format!("{}×", speed as f32 / 100.);
                    div().id(("playback-speed-choice", speed as usize)).w(choice_width).h(choice_height)
                        .flex_shrink_0().flex().items_center().justify_center().rounded_md()
                        .bg(rgb(if selected { palette.accent } else { palette.sheet }))
                        .text_color(rgb(if selected { palette.selected_text } else { palette.text }))
                        .cursor_pointer().role(gpui::Role::RadioButton).tab_index(0)
                        .focus_visible(|style| style.border_2().border_color(rgb(palette.text)))
                        .aria_label(format!("Playback speed: {label}"))
                        .aria_toggled(if selected { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                            let _ = reader.update(cx, |this, cx| this.choose_playback_speed(speed, window, cx));
                        })
                        .on_click(cx.listener(move |this, _, window, cx| this.choose_playback_speed(speed, window, cx)))
                        .child(label)
                });
                let panel = div().id("playback-speed-panel").w(choice_width * columns as f32)
                    .h(panel_height.min(available)).rounded_md().bg(rgb(palette.sheet)).shadow_md().occlude()
                    .role(gpui::Role::RadioGroup).aria_label("Choose playback speed")
                    .aria_description("Changes playback speed while preserving pitch.")
                    .when(panel_height > available, |panel| panel.overflow_y_scroll())
                    .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        if !this.playback_speed_open || trigger_bounds.get().is_some_and(|bounds| bounds.contains(&event.position)) {
                            return;
                        }
                        this.playback_speed_open = false;
                        cx.notify();
                    }))
                    .child(div().flex().flex_wrap().children(choices));
                control
                    .child(canvas(move |bounds, _, _| measured.set(Some(bounds)), |_, _, _, _| {}).absolute().inset_0())
                    .child(div().absolute().top_0().left_0().child(gpui::deferred(
                        gpui::anchored()
                            .anchor(if short_landscape { gpui::Anchor::BottomRight } else { gpui::Anchor::BottomLeft })
                            .offset(point(px(if short_landscape { -8. } else { 0. }), px(-4.)))
                            .snap_to_window_with_margin(px(8.)).child(panel))))
            });
        let transport = div().id("playback-controls").w_full().px(inset).flex().flex_wrap()
            .items_center().justify_between().role(gpui::Role::Group).aria_label("Playback controls")
            .child(speed_control)
            .child(chapter_button(false))
            .child(skip_button(false))
            .child(button("play", play_width).cursor_pointer().focusable().bg(rgb(palette.button))
                .when(transport_keyboard, |button| button.tab_index(0))
                .aria_label(transport_label)
                .when(play_loading, |button| button.aria_description(voice_loading.map_or("Loading voice…", |stage| stage.label)))
                .when(waiting_for_audio, |button| button.aria_description(playback_status::WAITING_FOR_AUDIO))
                .on_a11y_action(gpui::AccessibleAction::Click, {
                    let reader = cx.weak_entity();
                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.play(cx)); }
                })
                .on_click(cx.listener(|this, _, _, cx| this.play(cx)))
                .child(if play_loading && !cx.reduce_motion() {
                    let color = palette.button_text;
                    div().with_animation("transport-loading",
                        gpui::Animation::new(Duration::from_secs(1)).repeat_synced().with_max_fps(15.),
                        move |element, progress| element.child(player_loading_icon(color, progress))).into_any_element()
                } else if play_loading {
                    player_loading_icon(palette.button_text, 0.).into_any_element()
                } else {
                    player_icon(if playback_active && !playback_paused { PlayerIcon::Pause } else { PlayerIcon::Play },
                        palette.button_text).into_any_element()
                }))
            .child(skip_button(true))
            .child(chapter_button(true))
            .child(button("reader-options", control_width).relative().cursor_pointer()
                .track_focus(&tab_focus(&self.reader_options_focus, transport_keyboard))
                .aria_label(if sleep_active { "Settings. Sleep timer active" } else { "Settings" })
                .aria_expanded(self.reader_options_open)
                .on_a11y_action(gpui::AccessibleAction::Click, {
                    let reader = cx.weak_entity();
                    move |_, window, cx| { let _ = reader.update(cx, |this, cx| this.toggle_reader_options(window, cx)); }
                })
                .on_click(cx.listener(|this, _, window, cx| this.toggle_reader_options(window, cx)))
                .child(player_icon(PlayerIcon::Settings, palette.text))
                .when(sleep_active, |button| button.child(div().absolute().top(px(8.)).right(px(8.))
                    .size(px(6.)).rounded_full().bg(rgb(palette.accent)))));
        let open_epub = || {
            let reader = cx.weak_entity();
            div().id("open").px_3().py_2().rounded_md().bg(rgb(palette.sheet)).cursor_pointer()
                .flex_shrink_0().role(gpui::Role::Button).focusable().aria_label("Open EPUB")
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                    let _ = reader.update(cx, |this, cx| this.open(None, cx));
                })
                .on_click(cx.listener(|this, _, _, cx| this.open(None, cx)))
                .child("Open EPUB")
        };
        let theme_button = || {
            let reader = cx.weak_entity();
            div().id("cycle-theme").px_2().py_2().cursor_pointer().flex_shrink_0()
                .role(gpui::Role::Button).focusable().aria_label(format!("Theme: {}. Change theme", theme.label()))
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                    let _ = reader.update(cx, |this, cx| this.cycle_theme(cx));
                })
                .on_click(cx.listener(|this, _, _, cx| this.cycle_theme(cx)))
                .child(format!("{} ◐", theme.label()))
        };
        let text_size_button = |increase: bool| {
            let (id, label, text) = if increase {
                ("increase-text-size", "Increase reading text size", "A+")
            } else { ("decrease-text-size", "Decrease reading text size", "A−") };
            let reader = cx.weak_entity();
            div().id(id).px_2().py_2().cursor_pointer().role(gpui::Role::Button).focusable().aria_label(label)
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                    let _ = reader.update(cx, |this, cx| this.adjust_text_size(increase, cx));
                })
                .on_click(cx.listener(move |this, _, _, cx| this.adjust_text_size(increase, cx)))
                .child(text)
        };
        let reader_status = self.status.as_str();
        let status_replaced = (waiting_for_audio && matches!(reader_status, "Playing." | "Loading voice…"))
            || (voice_loading.is_some() && reader_status == "Loading voice…")
            || (details_in_reading_pane && self.timeline_details_open && matches!(reader_status, "Playing." | "Paused."));
        let render_body = |reading_details: Option<AnyElement>, reading_preview: Option<AnyElement>, cx: &Context<Self>| div().flex().flex_col().size_full()
            .when(short_landscape, |body| body.w(px(width - player_width)).flex_shrink_0())
            .child(div().bg(rgb(palette.bar)).px_4().py_2().min_h(px(56.)).flex().items_center().gap_2()
                .when(self.book.is_none(), |bar| bar.child(open_epub()).child(div().flex_1().child(title.clone()))
                    .child(theme_button()))
                .when(self.book.is_some(), |bar| {
                    let library = cx.weak_entity();
                    let chapters = cx.weak_entity();
                    let search = cx.weak_entity();
                    let header_keyboard = !self.reader_options_open && !self.search_open && !self.chapters_open;
                    let header_action = |id: &'static str| {
                        div().id(id).size(px(48.)).flex().items_center().justify_center().flex_shrink_0()
                            .rounded_md().cursor_pointer().role(gpui::Role::Button).focusable()
                            .focus_visible(|style| style.border_2().border_color(rgb(palette.accent)))
                    };
                    bar.bg(rgb(palette.background)).border_b_1().border_color(rgb(palette.border)).py(px(6.))
                        .child(header_action("library").aria_label("Library")
                            .when(header_keyboard, |button| button.tab_index(0))
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = library.update(cx, |this, cx| this.return_to_library(cx));
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.return_to_library(cx)))
                            .child(reader_header_icon(ReaderHeaderIcon::Back, palette.text)))
                        .child(div().id("toggle-chapters").h(px(48.)).flex_1().min_w_0().px_2().flex()
                            .justify_center().items_center().gap_2().cursor_pointer().rounded_md()
                            .role(gpui::Role::Button).focusable()
                            .track_focus(&tab_focus(&self.chapters_trigger_focus, header_keyboard || self.chapters_open))
                            .focus_visible(|style| style.border_2().border_color(rgb(palette.accent)))
                            .aria_label(if self.chapters_open { "Close chapters" } else { "Chapters" })
                            .aria_description(title.clone()).aria_expanded(self.chapters_open)
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = chapters.update(cx, |this, cx| this.toggle_chapters(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.toggle_chapters(window, cx)))
                            .child(div().min_w_0().truncate().text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM).child(title.clone()))
                            .child(div().flex_shrink_0()
                                .child(player_icon(PlayerIcon::Details { expanded: self.chapters_open }, palette.muted))))
                        .child(header_action("toggle-search")
                            .track_focus(&tab_focus(&self.search_trigger_focus, header_keyboard))
                            .aria_label(if self.search_open { "Hide search panel" } else { "Search" })
                            .aria_expanded(self.search_open)
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = search.update(cx, |this, cx| this.toggle_search(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.toggle_search(window, cx)))
                            .child(reader_header_icon(if self.search_open { ReaderHeaderIcon::Close } else { ReaderHeaderIcon::Search }, palette.text)))
                }))
            .when(self.search_open, |root| {
                let query = self.search_input.read(cx).value();
                let has_query = !query.is_empty();
                let count = if self.search_pending {
                    Some("Searching…".to_owned())
                } else if self.search_done && self.search_total == 0 {
                    Some("No matches found".to_owned())
                } else if self.search_done {
                    let first = self.search_page * 8 + 1;
                    let last = first + self.search_results.len() - 1;
                    Some(format!("{first}–{last} of {} matches", self.search_total))
                } else if !query.trim().is_empty() {
                    Some("Type at least two characters".to_owned())
                } else {
                    None
                };
                let search_button = |id: &'static str| div().id(id).min_h(px(30.)).px_2()
                    .flex_shrink_0().flex().items_center().rounded_md().bg(rgb(palette.sheet))
                    .role(gpui::Role::Button).text_sm();
                let search_control = |id: &'static str, control| self.search_keyboard.control(id, control, palette.text, cx);
                let pager = |forward: bool| {
                    let (id, label, text, target) = if forward {
                        ("search-next-page", "Next search results", "Next",
                            self.search_page.checked_add(1).filter(|page| page.saturating_mul(8) < self.search_total))
                    } else {
                        ("search-previous-page", "Previous search results", "Previous", self.search_page.checked_sub(1))
                    };
                    let target = target.filter(|_| self.search_done && !self.search_pending);
                    let action = if target.is_some() { label.to_owned() } else { format!("{label} unavailable") };
                    let reader = cx.weak_entity();
                    self.search_keyboard.bind(search_button(id).aria_label(action)
                        .text_color(rgb(if target.is_some() { palette.text } else { palette.muted }))
                        .when_some(target, |button, page| button.cursor_pointer()
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = reader.update(cx, |this, cx| this.change_search_page(page, cx));
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.change_search_page(page, cx))))
                        .child(text), self.search_keyboard.handle(id, cx).tab_stop(target.is_some()), palette.text, None)
                };
                let clear = cx.weak_entity();
                let close = cx.weak_entity();
                let down = cx.weak_entity();
                let up = cx.weak_entity();
                root.child(div().id("search-panel").flex_1().min_h_0().px_3().py(px(6.)).flex().flex_col().gap_1()
                    .child(div().flex().flex_shrink_0().items_center().gap_2()
                        .child(div().id("search-field").flex_1().min_w_0().h(px(36.)).px_2()
                            .flex().items_center().rounded_md().bg(rgb(palette.sheet))
                            .role(gpui::Role::Group).aria_label("Search in book")
                            .child(Input::new(&self.search_input)))
                        .when(has_query, |row| row.child(search_control("search-clear", search_button("search-clear")
                            .aria_label("Clear search").cursor_pointer()
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = clear.update(cx, |this, cx| this.clear_search_query(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.clear_search_query(window, cx)))
                            .child("Clear"))))
                        .child(search_control("search-close", search_button("search-close")
                            .aria_label("Close search").cursor_pointer()
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = close.update(cx, |this, cx| this.close_search(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx)))
                            .child("Close"))))
                    .when_some(count, |panel, count| panel.child(div().flex().flex_shrink_0().items_center().gap_2()
                        .child(div().id("search-count").flex_1().min_w_0().truncate().text_sm()
                            .role(gpui::Role::Status).aria_label(count.clone()).child(count))
                        .when(self.search_total > 8, |row| row.child(pager(false)).child(pager(true)))))
                    .child(div().id("search-result-list").flex_1().min_h_0().overflow_y_scroll()
                        .track_scroll(&self.search_keyboard.scroll)
                        .role(gpui::Role::ScrollView).aria_label("Search results")
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                            if event.keystroke.modifiers.modified() { return; }
                            let forward = match event.keystroke.key.as_str() {
                                "pagedown" => true,
                                "pageup" => false,
                                _ => return,
                            };
                            this.scroll_search(forward, cx);
                            cx.stop_propagation();
                        }))
                        .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| {
                            let _ = down.update(cx, |this, cx| this.scroll_search(true, cx));
                        })
                        .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| {
                            let _ = up.update(cx, |this, cx| this.scroll_search(false, cx));
                        })
                        .children(results)))
            })
            .when_some(header_chapters, |root, chapters| {
                root.child(div().id("chapters-panel").flex_1().min_h_0().px_3().py_2().bg(rgb(palette.bar)).flex().flex_col()
                    .child(div().pb_2().text_color(rgb(palette.accent)).child("Chapters"))
                    .child(chapters))
            })
            .when(!self.search_open && !self.chapters_open, |root| root.child(
                div()
                    .id("reader-scroll")
                    .flex_1().relative()
                    .when(self.book.is_some() && reading_details.is_none(), |view| view.flex().justify_center()
                        .child(div().size_full().max_w(px(704.)).child(reading))
                        .when_some(page_indicator, |view, marker| view.child(marker)))
                    .when_some(reading_details, |view, details| view.min_h_0().flex().flex_col().child(details))
                    .children(reading_preview)
                    .when(self.book.is_none(), |view| {
                        let down = cx.weak_entity();
                        let up = cx.weak_entity();
                        view.overflow_y_scroll().track_scroll(&self.library_scroll)
                            .role(gpui::Role::ScrollView).aria_label("Library books and backup settings").focusable()
                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| {
                                let _ = down.update(cx, |this, cx| Self::scroll_player_panel(&this.library_scroll, true, cx));
                            })
                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| {
                                let _ = up.update(cx, |this, cx| Self::scroll_player_panel(&this.library_scroll, false, cx));
                            })
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                if event.keystroke.modifiers.modified() { return; }
                                let forward = match event.keystroke.key.as_str() {
                                    "pagedown" => true,
                                    "pageup" => false,
                                    _ => return,
                                };
                                Self::scroll_player_panel(&this.library_scroll, forward, cx);
                                cx.stop_propagation();
                            }))
                            .flex().flex_wrap().content_start().gap_4().px_5()
                            .when(!self.removing && !self.importing_backup, |view| view
                                .drag_over(move |style, _: &gpui::ExternalPaths, _, _| style.bg(rgb(palette.sheet)))
                                .on_drop(cx.listener(|this, files: &gpui::ExternalPaths, _, cx| {
                                    if let Some(first) = files.paths().first() {
                                        this.open(Some(first.clone()), cx);
                                    }
                                })))
                            .when_some(library_recent::most_recent(&self.entries, |entry| entry.progress.as_ref().map(|progress| progress.updated_at_ms)).cloned(), |view, entry| {
                                let preview = entry.progress.as_ref().and_then(|progress| self.progress_previews.get(&entry.id).filter(|preview| preview.matches(progress))).cloned();
                                let cover = self.library_covers.get(&entry.id).cloned();
                                let resume_entry = entry.clone();
                                let open_entry = entry.clone();
                                let resume_reader = cx.weak_entity();
                                let open_reader = cx.weak_entity();
                                let resume_label = format!("Resume {} with audio", entry.title);
                                let open_label = format!("Open {} at saved position", entry.title);
                                let last_read = entry.progress.as_ref().map(|progress| {
                                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis().min(u64::MAX as u128) as u64;
                                    library_recent::relative_time(now, progress.updated_at_ms)
                                });
                                view.child(div().id("continue-reading").w_full().mt_4().p_4().rounded_md().bg(rgb(palette.sheet)).flex().gap_4()
                                    .child(div().w(px(80.)).h(px(112.)).flex_shrink_0().rounded_md().overflow_hidden().bg(rgb(palette.bar))
                                        .when_some(cover.clone(), |card, image| card.child(img(image).w_full().h_full().object_fit(gpui::ObjectFit::Cover)))
                                        .when(cover.is_none(), |card| card.flex().items_center().justify_center().text_color(rgb(palette.muted)).child("N")))
                                    .child(div().flex_1().min_w_0().flex().flex_col().gap_1()
                                        .child(div().text_sm().text_color(rgb(palette.muted)).child("CONTINUE READING"))
                                        .child(div().text_lg().child(entry.title.clone()))
                                        .child(div().text_sm().text_color(rgb(palette.muted)).child(entry.author.clone()))
                                        .when_some(preview, |card, preview| {
                                            let percent = preview.book_percent.map(|percent| if entry.progress.as_ref().is_some_and(|progress| !progress.sentence_finished) { percent.min(99) } else { percent.min(100) });
                                            card.child(div().text_sm().child(percent.map_or(preview.chapter_title.clone(), |percent| format!("{} · {}%", preview.chapter_title, percent))))
                                                .when_some(percent, |card, percent| card.child(div().w_full().h(px(4.)).bg(rgb(timeline_colors.pending))
                                                    .child(div().h_full().w(gpui::relative(percent as f32 / 100.)).bg(rgb(palette.accent)))))
                                        })
                                        .when_some(last_read, |card, time| card.child(div().text_sm().text_color(rgb(palette.muted)).child(format!("Last read {time}"))))
                                        .child(div().flex().flex_wrap().gap_3().pt_2()
                                            .child(div().id("continue-resume").px_3().py_2().rounded_md().bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)).cursor_pointer()
                                                .role(gpui::Role::Button).focusable().aria_label(resume_label)
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| { let _ = resume_reader.update(cx, |this, cx| this.load_saved_with_intent(resume_entry.clone(), true, cx)); })
                                                .on_click(cx.listener({ let entry = entry.clone(); move |this, _, _, cx| this.load_saved_with_intent(entry.clone(), true, cx) })).child("Resume"))
                                            .child(div().id("continue-open").px_3().py_2().cursor_pointer().text_color(rgb(palette.accent))
                                                .role(gpui::Role::Button).focusable().aria_label(open_label)
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| { let _ = open_reader.update(cx, |this, cx| this.load_saved(open_entry.clone(), cx)); })
                                                .on_click(cx.listener(move |this, _, _, cx| this.load_saved(entry.clone(), cx))).child("Open book")))))
                            })
                            .child(div().id("import-web-backup").w_full().py_3().cursor_pointer().text_color(rgb(palette.accent))
                                .role(gpui::Role::Button).focusable().aria_label("Import web library backup")
                                .on_a11y_action(gpui::AccessibleAction::Click, {
                                    let reader = cx.weak_entity();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.import_backup(cx)); }
                                })
                                .on_click(cx.listener(|this, _, _, cx| this.import_backup(cx)))
                                .child(if self.importing_backup { "Importing backup…" } else { "Import web backup" }))
                            .when_some(self.imported.appearance, |view, appearance| {
                                let mut description = Vec::new();
                                if let Some(theme) = appearance.theme { description.push(theme.name().to_string()); }
                                if let Some(size) = appearance.text_size { description.push(format!("{size}px text")); }
                                view.child(div().id("apply-imported-appearance").w_full().pb_3().cursor_pointer().text_color(rgb(palette.accent))
                                    .role(gpui::Role::Button).focusable().aria_label("Apply imported appearance settings")
                                    .on_a11y_action(gpui::AccessibleAction::Click, {
                                        let reader = cx.weak_entity();
                                        move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.apply_imported_appearance(cx)); }
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.apply_imported_appearance(cx)))
                                    .child(format!("Apply imported appearance ({})", description.join(", "))))
                            })
                            .when_some(self.imported.follow, |view, follow| {
                                let mut description = Vec::new();
                                if let Some(enabled) = follow.enabled { description.push(if enabled { "on" } else { "off" }.to_string()); }
                                if let Some(position) = follow.position { description.push(match position {
                                    reader_library::web_appearance::WebScrollPosition::Top => "top",
                                    reader_library::web_appearance::WebScrollPosition::Center => "center",
                                }.to_string()); }
                                view.child(div().id("apply-imported-follow").w_full().pb_3().cursor_pointer().text_color(rgb(palette.accent))
                                    .role(gpui::Role::Button).focusable().aria_label("Apply imported auto-scroll settings")
                                    .on_a11y_action(gpui::AccessibleAction::Click, {
                                        let reader = cx.weak_entity();
                                        move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.apply_imported_follow(cx)); }
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.apply_imported_follow(cx)))
                                    .child(format!("Apply imported auto-scroll ({})", description.join(", "))))
                            })
                            .when_some(self.imported.voice, |view, imported| {
                                let reader = cx.weak_entity();
                                view.child(div().id("apply-imported-voice").w_full().pb_3().cursor_pointer().text_color(rgb(palette.accent))
                                    .role(gpui::Role::Button).focusable().aria_label("Apply imported Sky v3 voice")
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = reader.update(cx, |this, cx| {
                                            if this.book.is_none() && this.imported.voice == Some(imported) {
                                                this.set_voice(audio::VoiceChoice::Sky, cx);
                                            }
                                        });
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.book.is_none() && this.imported.voice == Some(imported) {
                                            this.set_voice(audio::VoiceChoice::Sky, cx);
                                        }
                                    }))
                                    .child("Apply imported Sky v3 voice (model files required)"))
                            })
                            .when_some(self.imported.playback, |view, imported| {
                                use ImportedPlaybackSetting::*;
                                let options = [
                                    imported.volume.map(Volume),
                                    imported.speed.map(Speed),
                                    imported.background.map(Background),
                                    imported.generation_speed.map(Generation),
                                    imported.word_timing.map(WordTiming),
                                ];
                                view.child(div().id("imported-playback").w_full().flex().flex_col().gap_2()
                                    .role(gpui::Role::Group).aria_label("Imported playback settings")
                                    .child(div().text_sm().text_color(rgb(palette.muted)).child("Imported playback settings"))
                                    .child(div().flex().flex_wrap().gap_2().children(
                                        options.into_iter().enumerate().filter_map(|(index, setting)| {
                                            let setting = setting?;
                                            let label = format!("Apply {}", setting.label());
                                            let reader = cx.weak_entity();
                                            Some(div().id(("apply-imported-playback", index)).max_w_full().min_h(px(44.))
                                                .px_3().py_2().flex().items_center().rounded_md().bg(rgb(palette.sheet))
                                                .cursor_pointer().text_sm().text_color(rgb(palette.text))
                                                .hover(|style| style.bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)))
                                                .focus_visible(|style| style.bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)))
                                                .role(gpui::Role::Button).focusable().aria_label(label.clone())
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                                    let _ = reader.update(cx, |this, cx| {
                                                        this.apply_imported_playback(imported, setting, window, cx);
                                                    });
                                                })
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.apply_imported_playback(imported, setting, window, cx);
                                                }))
                                                .child(label))
                                        }),
                                    )))
                            })
                            .child(div().w_full().pt_4().pb_3().text_sm().text_color(rgb(palette.muted)).child("YOUR LIBRARY"))
                            .children(entries.into_iter().map(|entry| {
                                let label = format!("{} — {}", entry.title, entry.author);
                                let preview = entry.progress.as_ref().and_then(|progress|
                                    self.progress_previews.get(&entry.id).filter(|preview| preview.matches(progress))).cloned();
                                let percent = preview.as_ref().and_then(|preview| preview.book_percent).map(|percent| {
                                    if entry.progress.as_ref().is_some_and(|progress| !progress.sentence_finished) { percent.min(99) } else { percent.min(100) }
                                });
                                let progress_label = preview.as_ref().map(|preview| match percent {
                                    Some(percent) => format!("{} · {}%", preview.chapter_title, percent.min(100)),
                                    None => preview.chapter_title.clone(),
                                }).or_else(|| entry.progress.as_ref().map(|progress| format!("Saved position · sentence {}", progress.sentence_index.saturating_add(1))));
                                let id = entry.id.clone();
                                let pending = self.remove_pending.as_deref() == Some(id.as_str());
                                let open_entry = entry.clone();
                                let a11y_entry = entry.clone();
                                let open_reader = cx.weak_entity();
                                let remove_id = id.clone();
                                let confirm_id = id.clone();
                                let a11y_id = id.clone();
                                let confirm_reader = cx.weak_entity();
                                let request_reader = cx.weak_entity();
                                let cancel_reader = cx.weak_entity();
                                let title = entry.title.clone();
                                let author = entry.author.clone();
                                let cover = self.library_covers.get(&id).cloned();
                                div().id(format!("library-row-{id}")).w(px(card_width)).flex().flex_col().gap_1()
                                    .child(div().id(entry.id.clone()).w_full().cursor_pointer()
                                        .role(gpui::Role::Button).focusable()
                                        .aria_label(format!("Open {label}"))
                                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                            let _ = open_reader.update(cx, |this, cx| this.load_saved(a11y_entry.clone(), cx));
                                        })
                                        .on_click(cx.listener(move |s, _, _, cx| s.load_saved(open_entry.clone(), cx)))
                                        .child(div().relative().w_full().h(px(card_width * 1.4)).rounded_md().overflow_hidden().bg(rgb(palette.sheet))
                                            .when_some(cover.clone(), |card, image| card.child(img(image).w_full().h_full().object_fit(gpui::ObjectFit::Cover)))
                                            .when(cover.is_none(), |card| card.flex().items_center().justify_center().p_3()
                                                .child(div().text_center().text_color(rgb(palette.muted)).child(title.clone())))
                                            .when_some(percent, |card, percent| card.child(div().absolute().bottom_0().left_0().w_full().h(px(4.)).bg(rgb(timeline_colors.pending))
                                                .child(div().h_full().w(gpui::relative(percent as f32 / 100.)).bg(rgb(palette.accent))))))
                                        .child(div().pt_2().text_sm().child(title.clone()))
                                        .child(div().text_sm().text_color(rgb(palette.muted)).child(author))
                                        .when_some(progress_label, |row, progress| row.child(div().pt_1().text_sm().text_color(rgb(palette.muted)).child(progress))))
                                    .when(!pending, |row| row.child(div().id(format!("request-remove-{id}")).px_3().py_2().cursor_pointer()
                                        .role(gpui::Role::Button).focusable()
                                        .aria_label(format!("Remove {title} from library"))
                                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                            let _ = request_reader.update(cx, |this, cx| { if !this.removing && !this.importing_backup { this.remove_pending = Some(a11y_id.clone()); cx.notify(); } });
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| { if !this.removing && !this.importing_backup { this.remove_pending = Some(remove_id.clone()); cx.notify(); } }))
                                        .child("Remove")))
                                    .when(pending, |row| row.child(div().flex().flex_col().items_start().gap_2()
                                        .child(div().text_sm().child("Remove book and saved progress?"))
                                        .child(div().id(format!("confirm-remove-{id}")).px_3().py_2().cursor_pointer().bg(rgb(0x7f1d1d)).text_color(rgb(0xffffff)).rounded_md()
                                            .role(gpui::Role::Button).focusable().aria_label("Confirm removal")
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = confirm_reader.update(cx, |this, cx| this.remove_book(confirm_id.clone(), cx));
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| this.remove_book(id.clone(), cx))).child("Remove"))
                                        .child(div().id("cancel-remove").px_3().py_2().cursor_pointer()
                                            .role(gpui::Role::Button).focusable().aria_label("Cancel removal")
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = cancel_reader.update(cx, |this, cx| { this.remove_pending = None; cx.notify(); });
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| { this.remove_pending = None; cx.notify(); })).child("Cancel"))))
                            }))
                    }),
            ))
            .when(!self.search_open && !self.chapters_open && !reader_status.is_empty() && !status_replaced, |root| root.child(
                div()
                    .id("reader-status")
                    .px_5()
                    .py_3()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .role(gpui::Role::Status)
                    .aria_label(self.status.clone())
                    .child(self.status.clone())
                    .when_some(recovery.and_then(|recovery| recovery.target.map(|target|
                        (recovery.session.clone(), recovery.book.clone(), target))), |status, (session, book, target)| {
                        let reader = cx.weak_entity();
                        let accessible_session = session.clone();
                        let accessible_book = book.clone();
                        status.child(div().id("skip-unpronounceable").mt_2().px_3().py_2().rounded_md()
                            .bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)).cursor_pointer()
                            .role(gpui::Role::Button).focusable().aria_label("Skip sentence and continue")
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = reader.update(cx, |this, cx| this.recover_unpronounceable(&accessible_session, &accessible_book, target, cx));
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.recover_unpronounceable(&session, &book, target, cx)))
                            .child("Skip sentence and continue"))
                    }),
            ));


        let pinned_player_height = self.timeline_drag.as_ref().filter(|drag| {
            drag.viewport == viewport && self.book.as_ref().is_some_and(|book| drag.belongs_to(book, self.chapter))
        }).and_then(|drag| drag.player_height);
        let pin_player = pinned_player_height.is_some();
        let player_height = Rc::new(std::cell::Cell::new(None::<Pixels>));
        let measured_player_height = player_height.clone();
        let mut reading_details = None;
        let mut reading_preview = None;
        let mut chapter_activity = None;
        let player = div().id("reader-player").relative().w_full().max_w(px(704.)).flex().flex_col()
            .when(short_landscape, |player| player.flex_1().min_h_0())
            .when_some(pinned_player_height, |player, height| player.h(height))
            .when(chapter_track.is_some(), |player| player.child(canvas(
                move |bounds, _, _| measured_player_height.set(Some(bounds.size.height)),
                |_, _, _, _| {},
            ).absolute().inset_0()))
            .when(self.reader_options_open, |player| {
                let down = cx.weak_entity();
                let up = cx.weak_entity();
                let settings_control = |id: &'static str, control| {
                    self.settings_keyboard.control(id, control, palette.text, cx)
                };
                let radio = |id: (&'static str, usize), label: String, selected: bool| {
                    let fill = if selected { palette.accent } else { palette.sheet };
                    self.settings_keyboard.control(id, div().id(id).min_w(px(44.)).min_h(px(44.))
                        .px_3().flex().items_center().justify_center().rounded_md().cursor_pointer()
                        .bg(rgb(fill)).border_1().border_color(rgb(fill))
                        .text_color(rgb(if selected { palette.selected_text } else { palette.text }))
                        .role(gpui::Role::RadioButton).aria_label(label)
                        .aria_toggled(if selected { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False }),
                        palette.text, cx)
                };
                let close_reader = cx.weak_entity();
                let close = settings_control("settings-close", div().id("settings-close")
                    .self_start().min_h(px(44.)).px_3().mb_2().flex().items_center().rounded_md()
                    .bg(rgb(palette.sheet)).cursor_pointer().role(gpui::Role::Button).aria_label("Close settings")
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                        let _ = close_reader.update(cx, |this, cx| {
                            if this.reader_options_open { this.toggle_reader_options(window, cx); }
                        });
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.reader_options_open { this.toggle_reader_options(window, cx); }
                    }))
                    .child("Close"));
                player.child(div().id("reader-options-panel").relative().flex().flex_col().max_h(window.viewport_size().height * 0.25)
                    .overflow_y_scroll().track_scroll(&self.settings_keyboard.scroll).px_5().py_2()
                    .role(gpui::Role::ScrollView).aria_label("Reader settings").focusable()
                    .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| {
                        let _ = down.update(cx, |this, cx| Self::scroll_player_panel(&this.settings_keyboard.scroll, true, cx));
                    })
                    .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| {
                        let _ = up.update(cx, |this, cx| Self::scroll_player_panel(&this.settings_keyboard.scroll, false, cx));
                    })
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.modifiers.modified() { return; }
                        let forward = match event.keystroke.key.as_str() {
                            "pagedown" => true,
                            "pageup" => false,
                            _ => return,
                        };
                        Self::scroll_player_panel(&this.settings_keyboard.scroll, forward, cx);
                        cx.stop_propagation();
                    }))
                    .child(close)
                    .child(div().id("voice-options").mb_2().w_full().flex().flex_col().flex_shrink_0().gap_2().text_sm()
                        .role(gpui::Role::RadioGroup).aria_label("Voice")
                        .child(div().text_color(rgb(palette.muted)).child("Voice"))
                        .child(div().flex().flex_wrap().gap_2().children(audio::VoiceChoice::ALL.into_iter().enumerate().map(|(index, voice)| {
                            let reader = cx.weak_entity();
                            let name = voice.name();
                            radio(("voice-choice", index), format!("Voice: {name}"), self.voice.same_model(voice))
                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| if !this.voice.same_model(voice) { this.choose_voice(voice, cx) });
                                })
                                .on_click(cx.listener(move |this, _, _, cx| if !this.voice.same_model(voice) { this.choose_voice(voice, cx) }))
                                .child(name)
                        }))))
                    .when(!self.voice.speakers().is_empty(), |panel| panel
                        .child(div().id("speaker-options").mb_2().w_full().flex().flex_col().flex_shrink_0().gap_2().text_sm()
                            .role(gpui::Role::RadioGroup).aria_label("Speaker")
                            .child(div().text_color(rgb(palette.muted)).child("Speaker"))
                            .child(div().flex().flex_wrap().gap_2().children(self.voice.speakers().into_iter().enumerate().map(|(index, voice)| {
                                let reader = cx.weak_entity();
                                let label = voice.speaker_label().unwrap_or_default();
                                radio(("speaker-choice", index), format!("Speaker: {label}"), self.voice == voice)
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = reader.update(cx, |this, cx| this.choose_voice(voice, cx));
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| this.choose_voice(voice, cx)))
                                    .child(label)
                            })))))
                    .child(div().flex().flex_wrap().flex_shrink_0().items_center().gap_1().w_full()
                    .child(settings_control("open", open_epub()))
                    .child(settings_control("cycle-theme", theme_button()))
                    .child(div().flex().items_center()
                        .child(settings_control("decrease-text-size", text_size_button(false)))
                        .child(div().text_sm().child(self.text_size.to_string()))
                        .child(settings_control("increase-text-size", text_size_button(true))))
                    .child(
                        settings_control("previous-sentence", div()
                            .id("previous-sentence")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .px_2().py_2()
                            .role(gpui::Role::Button).focusable().aria_label("Previous sentence")
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.weak_entity();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.select_adjacent_sentence(false, cx)); }
                            })
                            .on_click(
                                cx.listener(|s, _, _, cx| s.select_adjacent_sentence(false, cx)),
                            )
                            .child("‹ Sentence")),
                    )
                    .child(
                        settings_control("next-sentence", div()
                            .id("next-sentence")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .px_2().py_2()
                            .role(gpui::Role::Button).focusable().aria_label("Next sentence")
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.weak_entity();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.select_adjacent_sentence(true, cx)); }
                            })
                            .on_click(
                                cx.listener(|s, _, _, cx| s.select_adjacent_sentence(true, cx)),
                            )
                            .child("Sentence ›")),
                    )
                    .when(!self.voice.times_own_words(), |bar| {
                        let reader = cx.weak_entity();
                        bar.child(settings_control("precise-word-timing", div().id("precise-word-timing").px_2().py_2().cursor_pointer()
                            .role(gpui::Role::Switch).focusable().aria_label("Precise word timing; applies to next playback session")
                            .aria_toggled(if self.precise_word_timing { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = reader.update(cx, |this, cx| this.toggle_precise_word_timing(cx));
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_precise_word_timing(cx)))
                            .child(if self.precise_word_timing { "Word timing: on" } else { "Word timing: off" })))
                    })
                    .child({
                        let bounds = Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
                        let measured = bounds.clone();
                        let move_bounds = bounds.clone();
                        let increase = cx.entity().downgrade();
                        let decrease = cx.entity().downgrade();
                        let set = cx.entity().downgrade();
                        let mute = cx.entity().downgrade();
                        let level = self.volume.level;
                        div().flex().items_center().gap_2()
                            .child(settings_control("volume-mute", div().id("volume-mute").px_2().py_2().cursor_pointer()
                                .role(gpui::Role::Button).focusable()
                                .aria_label(if level == 0 { "Unmute" } else { "Mute" })
                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                    let _ = mute.update(cx, |this, cx| {
                                        this.set_volume(this.volume.mute_target(), cx);
                                    });
                                })
                                .child(if level == 0 { "Unmute" } else { "Mute" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_volume(this.volume.mute_target(), cx);
                                }))))
                            .child(self.settings_keyboard.bind(div().id("volume-slider").relative().w(px(48.)).h(px(36.)).rounded_sm().cursor_pointer()
                                .role(gpui::Role::Slider)
                                .aria_label("App volume")
                                .aria_orientation(gpui::Orientation::Horizontal)
                                .aria_min_numeric_value(0.).aria_max_numeric_value(100.)
                                .aria_numeric_value(level as f64).aria_numeric_value_step(5.)
                                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                    let modifiers = event.keystroke.modifiers;
                                    if !this.reader_options_open || this.volume_dragging || modifiers.modified() || modifiers.shift { return; }
                                    if let Some(target) = reader_audio::volume_slider::keyboard_target(&event.keystroke.key, this.volume.level) {
                                        this.set_volume(target, cx);
                                        cx.stop_propagation();
                                    }
                                }))
                                .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _, cx| {
                                    let _ = increase.update(cx, |this, cx| this.set_volume(this.volume.level.saturating_add(5), cx));
                                })
                                .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _, cx| {
                                    let _ = decrease.update(cx, |this, cx| this.set_volume(this.volume.level.saturating_sub(5), cx));
                                })
                                .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                                    let Some(gpui::accesskit::ActionData::NumericValue(value)) = data else { return; };
                                    if !value.is_finite() { return; }
                                    let _ = set.update(cx, |this, cx| this.set_volume(value.round().clamp(0., 100.) as u32, cx));
                                })
                                .child(canvas(move |bounds, _, _| measured.set(Some(bounds)), move |bounds, _, window, _| {
                                    let track = Bounds::new(point(bounds.origin.x, bounds.origin.y + px(15.)), size(bounds.size.width, px(6.)));
                                    window.paint_quad(fill(track, rgb(timeline_colors.pending)));
                                    window.paint_quad(fill(Bounds::new(track.origin, size(track.size.width * (level as f32 / 100.), track.size.height)), rgb(palette.accent)));
                                }).absolute().inset_0())
                                .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    let Some(bounds) = bounds.get() else { return; };
                                    if bounds.size.width <= px(0.) { return; }
                                    window.focus(&this.volume_slider_focus, cx);
                                    this.volume_dragging = true;
                                    let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                                    this.set_volume((fraction.clamp(0., 1.) * 100.).round() as u32, cx);
                                }))
                                .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                                    if !this.volume_dragging || !event.dragging() { return; }
                                    let Some(bounds) = move_bounds.get() else { return; };
                                    if bounds.size.width <= px(0.) { return; }
                                    let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                                    this.set_volume((fraction.clamp(0., 1.) * 100.).round() as u32, cx);
                                }))
                                .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.volume_dragging = false))
                                .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| this.volume_dragging = false)),
                                tab_focus(&self.volume_slider_focus, true), palette.text, None))
                            .child(format!("{level}%"))
                    })
                    .child({
                        let reader = cx.weak_entity();
                        settings_control("background-playback", div().id("background-playback").px_2().py_2().cursor_pointer()
                            .role(gpui::Role::Switch).focusable().aria_label("Continue in background")
                            .aria_toggled(if self.background_playback { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = reader.update(cx, |this, cx| this.toggle_background_playback(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.toggle_background_playback(window, cx)))
                            .child(if self.background_playback { "Background playback: on" } else { "Background playback: off" }))
                    })
                    .child({
                        let reader = cx.weak_entity();
                        let label = if self.chapter_sleep_target.is_some() { "Sleep: chapter".to_owned() }
                            else { self.sleep_timer.seconds().map_or("Sleep timer".to_owned(), |seconds|
                                format!("Sleep {}", sleep_timer::format_seconds(seconds))) };
                        settings_control("sleep-toggle", div().id("sleep-toggle").px_2().py_2().cursor_pointer()
                            .role(gpui::Role::Button).focusable().aria_label(label.clone())
                            .aria_expanded(self.sleep_open)
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = reader.update(cx, |this, cx| this.toggle_sleep_settings(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.toggle_sleep_settings(window, cx)))
                            .child(label))
                    })
                    )
                    .when(self.sleep_open, |panel| panel.child(self.sleep_settings(palette, cx)))
                    .child({
                        let reader = cx.weak_entity();
                        div().id("auto-scroll-settings").mt_2().flex().flex_col().flex_shrink_0().gap_2().text_sm()
                            .child(div().text_color(rgb(palette.muted)).child("Auto-scroll"))
                            .child(settings_control("follow-narration", div().id("follow-narration").min_h(px(44.)).px_3().rounded_md()
                                .flex().items_center().justify_between().gap_2().cursor_pointer()
                                .bg(rgb(palette.sheet)).text_color(rgb(palette.text))
                                .border_1().border_color(rgb(palette.sheet))
                                .focus_visible(|style| style.border_color(rgb(palette.text)))
                                .role(gpui::Role::Switch).focusable().aria_label("Follow current sentence")
                                .aria_toggled(if self.follow_narration { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| this.toggle_follow(cx));
                                })
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_follow(cx)))
                                .child("Follow current sentence")
                                .child(div().text_color(rgb(if self.follow_narration { palette.accent } else { palette.muted }))
                                .child(if self.follow_narration { "On" } else { "Off" }))))
                            .when(self.follow_narration, |group| {
                                use reading_follow::FollowPosition::{Center, Top};
                                group.child(div().id("follow-position-choices").flex().flex_wrap().gap_2()
                                    .role(gpui::Role::RadioGroup).aria_label("Auto-scroll position")
                                    .children([Top, Center].into_iter().enumerate().map(|(index, position)| {
                                        let reader = cx.weak_entity();
                                        let label = position.label();
                                        radio(("follow-position", index), label.into(), self.follow_position == position)
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| this.choose_follow_position(position, cx));
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| this.choose_follow_position(position, cx)))
                                            .child(label)
                                    })))
                            })
                    })
                    .when(!self.voice.fixed_generation_speed(), |panel| {
                        panel.child(div().id("generation-speed").mt_2().w_full().flex().flex_col().flex_shrink_0().gap_2().text_sm()
                            .role(gpui::Role::RadioGroup).aria_label("TTS speed")
                            .child(div().text_color(rgb(palette.muted)).child("TTS speed"))
                            .child(div().flex().flex_wrap().gap_2().children(generation_speed::PRESETS.into_iter().map(|speed| {
                                let label = format!("{}×", f64::from(speed) / 100.);
                                let reader = cx.weak_entity();
                                radio(("generation-speed-choice", speed as usize), format!("Speech generation speed: {label}"), self.generation_speed == speed)
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = reader.update(cx, |this, cx| this.choose_generation_speed(speed, cx));
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| this.choose_generation_speed(speed, cx)))
                                    .child(label)
                            }))))
                    })
                    .when_some(settings_chapters, |panel, chapters| {
                        panel.child(div().id("settings-chapters").mt_3().flex().flex_col().flex_shrink_0()
                            .child(div().pb_2().text_sm().text_color(rgb(palette.muted)).child("Chapters"))
                            .child(chapters))
                    }))
            })
            .when_some(chapter_track, |root, (book, chapter, hidden, total, current, ahead, prepared, aligned, preparing, waiting)| {
                let finished = self.finished_at == Some((chapter, current + hidden)) && current + 1 == total;
                let pending_preload = preload.as_ref().filter(|_| !finished);
                let capacity_paused = !self.playing && pending_preload.is_some_and(|progress| progress.capacity_paused);
                let waiting_label = if capacity_paused { "not prepared" } else { "waiting" };
                let combined_history = preload.as_ref().map(|preload| {
                    let mut history = preload.history.clone();
                    history.merge_chapter(chapter, &self.preparation_history);
                    history
                });
                let history = combined_history.as_ref().unwrap_or(&self.preparation_history);
                let (generated_total, aligned_total) = history.counts(chapter, hidden, hidden + total);
                let generated = history.generated_ranges(chapter, hidden..hidden + total);
                let unavailable: Vec<_> = pending_preload.into_iter().flat_map(|progress| &progress.unavailable)
                    .filter(|&&sentence| (hidden..hidden + total).contains(&sentence))
                    .map(|&sentence| sentence - hidden).collect();
                let oversized: Vec<_> = pending_preload.into_iter().flat_map(|progress| &progress.oversized)
                    .filter(|&&sentence| (hidden..hidden + total).contains(&sentence))
                    .map(|&sentence| sentence - hidden).collect();
                let failure_count = unavailable.len();
                let partial = self.partially_submitted_audio.filter(|&(source_chapter, sentence)|
                    playback_active && source_chapter == chapter && (current + hidden + 1..hidden + total).contains(&sentence))
                    .map(|(_, sentence)| sentence - hidden);
                let saved_records = self.saved_audio.range((chapter, hidden)..(chapter, hidden + total));
                let saved_positions = saved_records.clone().map(|(&(_, sentence), _)| sentence);
                let saved: Vec<_> = saved_positions.clone().filter_map(|source| {
                    let index = source - hidden;
                    (cached_audio.binary_search_by_key(&source, |&(sentence, _)| sentence).is_err()
                        && ahead.binary_search(&index).is_err() && prepared.binary_search(&index).is_err()
                        && partial != Some(index)).then_some(index)
                }).collect();
                let saved_count = saved.len();
                let waiting_count = if finished { 0 } else {
                    let earlier = idle_preload.map_or(0..0, |progress| progress.earlier_waiting.clone());
                    let saved_waiting = saved.iter().filter(|&&index| waiting.contains(&index) || earlier.contains(&(index + hidden))).count();
                    (waiting.len() + earlier.len()).saturating_sub(saved_waiting)
                };
                let passed = current + usize::from(finished);
                let current_failed = failed_selection && !finished;
                let timeline::ChapterTrack { runs, current_audio } = timeline::chapter_track(
                    total, passed, &ahead, &prepared, &aligned, preparing, partial, waiting,
                    &generated, &unavailable, &oversized, &saved, current_failed);
                let oversized_label = (!self.playing && !oversized.is_empty())
                    .then(|| format!("{} too large to cache", oversized.len()));
                let earlier_tail: usize = runs.iter().filter(|run| run.state == timeline::State::PreparedEarlier)
                    .map(|run| run.end - run.start).sum();
                let before_playhead = hidden..hidden + passed;
                // The normal track still paints this prefix as Passed.
                // Include earlier preparation outside the working cache.
                let earlier_prefix = idle_preload.filter(|_| !finished).map_or(0, |progress| {
                    let (generated, _) = progress.history.counts(chapter, before_playhead.start, before_playhead.end);
                    let retained = cached_audio.iter().filter(|(sentence, _)| before_playhead.contains(sentence)).count();
                    generated.saturating_sub(retained + saved.partition_point(|&index| index < passed))
                });
                let prepared_earlier = earlier_prefix + earlier_tail;
                let visible_tail = passed + hidden..hidden + total;
                let ready_from_here = cached_audio.iter().filter(|(sentence, _)| visible_tail.contains(sentence)).count();
                // The prepared set excludes sentences already fully queued.
                let ready_ahead = ahead.len() + prepared.len();
                let queued_label = format!("{} fully queued", ahead.len());
                let live_queue_label = playback_active.then(|| {
                    let mut label = format!("{queued_label} · {ready_ahead} ready ahead");
                    if saved_count > 0 { label.push_str(&format!(" · {saved_count} saved")); }
                    if partial.is_some() { label.push_str(" · 1 sent ahead"); }
                    let saved_ahead = &saved[saved.partition_point(|&index| index <= current)..];
                    let waiting = timeline::preparation_backlog(current + 1..total, &ahead, &prepared, saved_ahead, partial, preparing);
                    if waiting > 0 { label.push_str(&format!(" · {waiting} to prepare")); }
                    label
                });
                let chapter_count = book.chapters.len();
                let bounds = Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
                let measured = bounds.clone();
                let hover_bounds = bounds.clone();
                let down_bounds = bounds.clone();
                let up_bounds = bounds.clone();
                let outside_bounds = bounds.clone();
                let hover_book = book.clone();
                let exit_book = book.clone();
                let down_book = book.clone();
                let up_book = book.clone();
                let outside_book = book.clone();
                let hold_book = book.clone();
                let hold_reader = cx.weak_entity();
                let elapsed = self.chapter_clock.elapsed_ms_at_speed(chapter, current + hidden, self.playback_speed);
                let presented_current = elapsed.is_some_and(|ms| ms > 0);
                let preview_current_audio = !finished && (!playback_active || playback_paused
                    || waiting_for_audio || play_loading || !presented_current);
                let seek_state_at = |index| {
                    use timeline::State;
                    if index == current && current_failed { return Some(State::Unpronounceable); }
                    if index == current && preview_current_audio {
                        let key = (chapter, index + hidden);
                        if playback_active {
                            if let Some(&(_, aligned)) = self.registered_audio.iter().find(|(position, _)| *position == key) {
                                return Some(if aligned { State::Aligned } else { State::Ahead });
                            }
                            if self.partially_submitted_audio == Some(key) { return Some(State::PartlySent); }
                            if let Some(&(_, aligned)) = self.prepared_audio.iter().find(|(position, _)| *position == key) {
                                return Some(if aligned { State::PreparedAligned } else { State::Prepared });
                            }
                        }
                        if let Ok(cached) = cached_audio.binary_search_by_key(&key.1, |&(sentence, _)| sentence) {
                            return Some(if cached_audio[cached].1 { State::PreparedAligned } else { State::Prepared });
                        }
                        return current_audio;
                    }
                    if index < passed {
                        if let Ok(cached) = cached_audio.binary_search_by_key(&(index + hidden), |&(sentence, _)| sentence) {
                            return Some(if cached_audio[cached].1 { State::PreparedAligned } else { State::Prepared });
                        }
                        if saved.binary_search(&index).is_ok() { return Some(State::Saved); }
                    }
                    timeline::state_at(&runs, index)
                };
                let preview = self.timeline_hover.as_ref().filter(|(shown, c, index)|
                    Arc::ptr_eq(shown, &book) && *c == chapter && *index < total)
                    .and_then(|(_, _, index)| {
                        let state = if *index < passed {
                            timeline::state_at(&runs, *index)
                        } else {
                            seek_state_at(*index)
                        };
                        state.map(|state| (*index, state))
                    });
                let dragging = self.timeline_drag.as_ref().filter(|drag|
                    drag.belongs_to(&book, chapter) && drag.target < total).map(|drag| drag.target);
                let increase_reader = cx.weak_entity();
                let decrease_reader = cx.weak_entity();
                let set_reader = cx.weak_entity();
                let key_reader = cx.weak_entity();
                let increase_book = book.clone();
                let decrease_book = book.clone();
                let set_book = book.clone();
                let key_book = book.clone();
                let track_span = self.spoken_span(chapter, &book.chapters[chapter]);
                // Notes and other silent text never gain audio.
                let spoken_total = track_span.len();
                let source_before = current + hidden + usize::from(finished);
                let counts = self.speech_index.as_ref().and_then(|index| index.counts(chapter, source_before));
                let book_position = self.speech_index.as_ref().and_then(|index| index.book_position(chapter, source_before));
                let book_percent = book_position.and_then(|(before, total)| reading_progress::position_percent_tenths(before, total));
                let page = self.search_index.as_ref().and_then(|index| index.page_for(chapter, current + hidden));
                let active = (self.playing && presented_current).then_some(current + hidden);
                let ready = job_audio.chain(cached_audio.iter().copied()).map(|(sentence, _)| sentence).chain(saved_positions);
                let tts_covered = self.played_audio.tts_count(chapter, hidden..hidden + total, active, ready);
                let tts_percent = reading_progress::percent(tts_covered, spoken_total).unwrap_or(0);
                let tts_label = format!("TTS: {tts_covered}/{spoken_total} ({tts_percent}%)");
                let stt_covered = aligned_total + saved_records
                    .filter(|(position, aligned)| **aligned && !history.is_aligned(chapter, position.1))
                    .count();
                let stt_label = (stt_covered > 0).then(|| {
                    let percent = reading_progress::percent(stt_covered, spoken_total).unwrap_or(0);
                    format!("STT: {stt_covered}/{spoken_total} ({percent}%)")
                });
                let end = hidden + total;
                let remaining = source_before..end;
                let (tail, narration_tail) = self.audio_durations.chapter_and_narration(&book, chapter, remaining.clone());
                let pace_speed = self.playback_speed;
                let pace_label = (!compact_timeline || self.timeline_details_open).then(||
                    pace_estimate::sentences_per_minute_tenths(self.estimated_sentence_ms, pace_speed)).flatten()
                    .map(|tenths| format!("Estimated pace: {}.{} sentences/min", tenths / 10, tenths % 10));
                let seek_state = dragging.and_then(seek_state_at);
                let seek_time = dragging.and_then(|target| {
                    let target = hidden + target;
                    let index = self.speech_index.as_ref()?;
                    let counts = index.counts(chapter, target)?;
                    let scope = reading_progress::remaining_scope_label(
                        index.book_position(chapter, target), Some(counts.book_remaining));
                    let range = target..end;
                    let (_, known) = self.audio_durations.chapter_and_narration(&book, chapter, range.clone());
                    let pace = self.remaining_pace(chapter, range, counts.book_remaining, known, true);
                    known.remaining(counts.book_remaining, pace, pace_speed, None)
                        .map(|estimate| (scope, estimate, known.minimum_remaining(pace_speed, None)))
                });
                let chapter_minimum = tail.minimum_remaining(pace_speed, elapsed);
                let narration_minimum = narration_tail.minimum_remaining(pace_speed, elapsed);
                let chapter_pace = |count| self.remaining_pace(chapter, remaining.clone(), count, tail, false);
                let chapter_left = counts.and_then(|counts| {
                    let count = counts.chapter_total.saturating_sub(counts.chapter_before);
                    tail.remaining_at_elapsed_ms(count, chapter_pace(count), pace_speed, elapsed)
                });
                let book_left = counts.and_then(|counts| {
                    let pace = self.remaining_pace(chapter, remaining.clone(), counts.book_remaining, narration_tail, true);
                    narration_tail.remaining_at_elapsed_ms(counts.book_remaining, pace, pace_speed, elapsed)
                });
                let rough_narration = narration_minimum.is_none()
                    && counts.is_some_and(|counts| narration_tail.count < counts.book_remaining);
                let finish_text = self.finish_estimate.as_ref().filter(|(key, _)| self.finish_estimate_key()
                    .is_some_and(|current| pace_estimate::compatible_finish_keys(current, *key)))
                    .map(|(_, text)| text.clone());
                let remaining_scope = reading_progress::remaining_scope_label(book_position, counts.map(|counts| counts.book_remaining));
                let completion = reading_progress::completion_message(finished, book_left, book_position);
                let chapter_complete = finished && completion.is_none();
                let next_preparation = self.preparing_audio.filter(|&(next, _)| waiting_for_audio && chapter_complete && next > chapter)
                    .map(|(next, _)| format!("Preparing chapter {}", next + 1));
                let presented = self.chapter_clock.at_ms(chapter, source_before);
                let chapter_time = counts.and_then(|counts| {
                    let position_ms = presented.or_else(|| self.chapter_prefix_ms(chapter, source_before))?;
                    let left = counts.chapter_total.saturating_sub(counts.chapter_before);
                    let remaining_ms = tail.remaining_ms(left, chapter_pace(left), pace_speed, elapsed)?;
                    // Only unplayed audio uses the new rate. The clock has
                    // already integrated the rate of the presented audio.
                    Some(pace_estimate::chapter_clock_seconds(position_ms, remaining_ms, finished))
                });
                let chapter_time_minimum = if finished { None }
                else if let Some(presented) = presented {
                    tail.minimum_total_with_trim(presented, pace_speed, elapsed, 0)
                } else {
                    self.audio_durations.in_range(&book, chapter, hidden..end).minimum_remaining(pace_speed, None)
                };
                let chapter_total_text = |position, total| match chapter_time_minimum {
                    Some(minimum) if minimum >= position => format!("at least {}", pace_estimate::format_clock(minimum)),
                    Some(_) => "unknown".into(),
                    None => format!("~{}", pace_estimate::format_clock(total)),
                };
                let percent = reading_progress::position_percent(passed, total).unwrap_or(0);
                let passed_label = format!("Passed: {passed}/{total} ({percent}%)");
                let seek_status_label = |index, state: timeline::State| {
                    if state == timeline::State::Saved && self.saved_audio.get(&(chapter, hidden + index)) == Some(&true) {
                        "Saved audio, ASR Ready"
                    } else {
                        state.label()
                    }
                };
                let mut timeline_description = format!("Sentence {} of {}. {} percent complete. {}.", current + 1, total, percent, tts_label);
                if let Some(label) = &stt_label { timeline_description.push_str(&format!(" {label}.")); }
                if current_failed { timeline_description.push_str(&format!(" Sentence {} could not be spoken.", current + 1)); }
                if let Some(label) = &live_queue_label { timeline_description.push_str(&format!(" {label}.")); }
                else if ready_from_here > 0 { timeline_description.push_str(&format!(" {ready_from_here} ready from chapter preparation.")); }
                if !playback_active && saved_count > 0 { timeline_description.push_str(&format!(" {saved_count} saved.")); }
                if prepared_earlier > 0 { timeline_description.push_str(&format!(" {prepared_earlier} prepared earlier.")); }
                if waiting_count > 0 {
                    let label = if capacity_paused { waiting_label } else { "waiting to prepare" };
                    timeline_description.push_str(&format!(" {waiting_count} {label}."));
                }
                if capacity_paused { timeline_description.push_str(" Audio cache full."); }
                let preload_problem = pending_preload.and_then(|progress| progress.problem.as_deref()).filter(|_| !self.playing);
                let retrying = pending_preload.is_some_and(|progress| progress.retrying);
                let retry = pending_preload.filter(|progress| !self.playing && !progress.running
                    && (preload_problem.is_some() || failure_count > 0)).and(self.chapter_preload.as_ref()).cloned();
                if !self.playing && failure_count > 0 {
                    timeline_description.push_str(&format!(" {failure_count} could not prepare."));
                }
                if let Some(label) = &oversized_label { timeline_description.push_str(&format!(" {label}.")); }
                if retrying { timeline_description.push_str(" Retrying preparation."); }
                if let Some(problem) = preload_problem {
                    timeline_description.push_str(&format!(" Chapter preparation unavailable. {}.", problem.trim_end_matches('.')));
                }
                if let Some(target) = dragging {
                    timeline_description.push_str(&format!(" Seek to sentence {} of {}.", target + 1, total));
                    if let Some(state) = seek_state {
                        timeline_description.push_str(&format!(" {}.", seek_status_label(target, state)));
                    }
                    if let Some((scope, estimate, minimum)) = seek_time {
                        let time = timeline::duration_label(estimate, minimum, false);
                        timeline_description.push_str(&format!(" After seek {scope} {time}."));
                    }
                }
                if let Some(stage) = voice_loading {
                    timeline_description.push_str(&format!(" {} {} percent.", stage.label, stage.percent()));
                }
                if chapter_complete {
                    timeline_description.push_str(" Chapter complete.");
                }
                if waiting_for_audio {
                    timeline_description.push_str(" ");
                    timeline_description.push_str(playback_status::WAITING_FOR_AUDIO);
                    timeline_description.push('.');
                    if let Some(label) = &next_preparation {
                        timeline_description.push_str(&format!(" {label}."));
                    }
                }
                if let Some((position, total)) = chapter_time {
                    let total = chapter_total_text(position, total);
                    timeline_description.push_str(&format!(" Chapter time approximately {} of {}.",
                        pace_estimate::format_clock(position), total.trim_start_matches('~')));
                }
                if let Some(seconds) = chapter_left {
                    timeline_description.push_str(&format!(" Chapter left {}.", timeline::duration_label(seconds, chapter_minimum, false)));
                }
                if let Some(message) = completion {
                    timeline_description.push_str(&format!(" {message}."));
                } else if let Some(seconds) = book_left {
                    timeline_description.push_str(&format!(" {remaining_scope} {}{}.", timeline::duration_label(seconds, narration_minimum, false),
                        if rough_narration { ", rough estimate" } else { "" }));
                }
                let details_reader = cx.weak_entity();
                let details_open = self.timeline_details_open;
                let show_details_in_reading_pane = details_in_reading_pane && details_open;
                let viewport_height = window.viewport_size().height;
                let details_max_height = viewport_height * if viewport_height < px(560.) { 0.10 } else { 0.24 };
                let seek_label = dragging.map(|target| {
                    let mut label = format!("Seek to sentence {} / {}", target + 1, total);
                    if let Some(state) = seek_state { label.push_str(&format!(" · {}", seek_status_label(target, state))); }
                    if let Some((scope, estimate, minimum)) = seek_time {
                        label.push_str(&format!(" · After seek · {scope} {}", timeline::duration_label(estimate, minimum, true)));
                    }
                    label
                });
                let hover_preview = preview.filter(|_| dragging.is_none());
                let (seek_label, hover_preview) = if short_landscape || (compact_timeline && seek_label.is_some()) {
                    let card = seek_label.map(|label| (label, seek_state, gpui::Role::Status))
                        .or_else(|| hover_preview.map(|(index, state)| {
                            (format!("{} · {} / {}", seek_status_label(index, state), index + 1, total), Some(state), gpui::Role::Tooltip)
                        }));
                    let inset = px(if short_landscape { 12. } else { 20. });
                    reading_preview = card.map(|(label, state, role)| {
                        div().id("chapter-preview").absolute().bottom(px(8.)).left(inset).right(inset)
                            .px_3().py_2().flex().items_center().gap_2()
                            .rounded_md().border_1().border_color(rgb(palette.muted))
                            .bg(rgb(palette.sheet)).text_sm().text_color(rgb(palette.text))
                            .role(role).aria_label(label.clone())
                            .when_some(state, |card, state| card.child(div().size(px(8.)).flex_shrink_0()
                                .rounded_full().bg(rgb(state.color(timeline_colors)))))
                            .child(div().min_w_0().child(label)).into_any_element()
                    });
                    (None, None)
                } else {
                    (seek_label, hover_preview)
                };
                let position_label = format!("Sentence {}/{} · {}%", current + 1, total, percent);
                let mut queue_summary = live_queue_label.unwrap_or_else(|| {
                    let mut label = format!("{ready_from_here} ready");
                    if saved_count > 0 { label.push_str(&format!(" · {saved_count} saved")); }
                    if waiting_count > 0 { label.push_str(&format!(" · {waiting_count} {waiting_label}")); }
                    if capacity_paused { label.push_str(" · Audio cache full"); }
                    if prepared_earlier > 0 { label.push_str(&format!(" · {prepared_earlier} prepared earlier")); }
                    if preload_problem.is_some() { label.push_str(" · Chapter preparation unavailable"); }
                    label
                });
                if let Some(index) = preparing.filter(|index| saved.binary_search(index).is_err()) {
                    queue_summary.push_str(&format!(" · preparing {}", index + 1));
                }
                if !self.playing && failure_count > 0 { queue_summary.push_str(&format!(" · {failure_count} could not prepare")); }
                if let Some(label) = &oversized_label { queue_summary.push_str(&format!(" · {label}")); }
                if retrying && preparing.is_none() { queue_summary.push_str(" · Retrying preparation…"); }
                let stat = |id: &'static str, text: String| {
                    div().id(id).max_w_full().min_w_0().role(gpui::Role::Label)
                        .aria_label(text.clone()).aria_value(text.clone()).child(text)
                };
                let progress = div().id("chapter-progress").flex_shrink_0().px_5().py_2().text_sm()
                    .when(pin_player || short_landscape, |panel| panel.flex().flex_col().flex_1().min_h_0())
                    .when(short_landscape, |panel| panel.px_3().py_1())
                    .child(div().id("chapter-timeline").relative().w_full().h(px(36.)).cursor_pointer()
                        .flex_shrink_0()
                        .role(gpui::Role::Slider).track_focus(&tab_focus(&self.chapter_track_focus, transport_keyboard))
                        .focus_visible(|style| style.rounded_md().shadow(vec![
                            gpui::BoxShadow::new(px(0.), px(0.), rgb(palette.accent).into())
                                .spread_radius(px(2.)).inset(),
                        ]))
                        .aria_label(format!("Chapter progress. {generated_total} of {total} generated this session, {aligned_total} ASR aligned this session, {} fully queued ahead{}{}", ahead.len(),
                            preparing.map(|index| format!(". Preparing sentence {}", index + 1)).unwrap_or_default(),
                            finish_text.as_ref().map(|text| format!(". Estimated finish: ~{text}")).unwrap_or_default()))
                        .aria_description(timeline_description)
                        .aria_orientation(gpui::Orientation::Horizontal)
                        .aria_min_numeric_value(1.).aria_max_numeric_value(total as f64)
                        .aria_numeric_value((current + 1) as f64).aria_numeric_value_step(1.)
                        .on_key_down(move |event, _, cx| {
                            let modifiers = event.keystroke.modifiers;
                            if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function || modifiers.shift { return; }
                            let handled = key_reader.update(cx, |this, cx| {
                                let current = this.sentence.clamp(hidden, hidden + total - 1);
                                let Some(target) = chapter_seek::keyboard_seek_target(
                                    event.keystroke.key.as_str(), current, &track_span) else { return false; };
                                if target != current { this.seek_timeline(&key_book, chapter, target, cx); }
                                true
                            }).unwrap_or(false);
                            if handled { cx.stop_propagation(); }
                        })
                        .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _, cx| {
                            let _ = increase_reader.update(cx, |this, cx| {
                                let target = this.sentence.max(hidden).saturating_add(1).min(hidden + total - 1);
                                if target != this.sentence { this.seek_timeline(&increase_book, chapter, target, cx); }
                            });
                        })
                        .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _, cx| {
                            let _ = decrease_reader.update(cx, |this, cx| {
                                let target = this.sentence.saturating_sub(1).max(hidden);
                                if target != this.sentence { this.seek_timeline(&decrease_book, chapter, target, cx); }
                            });
                        })
                        .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                            let Some(gpui::accesskit::ActionData::NumericValue(value)) = data else { return; };
                            let Some(target) = timeline::accessible_sentence(*value, total) else { return; };
                            let _ = set_reader.update(cx, |this, cx| this.seek_timeline(&set_book, chapter, target + hidden, cx));
                        })
                        .child(canvas(move |bounds, _, _| measured.set(Some(bounds)),
                            move |bounds, _, window, _| {
                                if dragging.is_some() {
                                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                                        if phase != gpui::DispatchPhase::Capture || bounds.size.width <= px(0.) { return; }
                                        let _ = hold_reader.update(cx, |this, cx| {
                                            let Some(drag) = this.timeline_drag.as_mut().filter(|drag|
                                                drag.belongs_to(&hold_book, chapter)) else { return; };
                                            if !event.dragging() {
                                                this.timeline_drag = None;
                                                cx.notify();
                                                return;
                                            }
                                            let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                                            if let Some(target) = timeline::sentence_at(fraction, total).filter(|index| *index != drag.target) {
                                                drag.target = target;
                                                this.timeline_hover = None;
                                                cx.notify();
                                            }
                                        });
                                    });
                                }
                                for run in runs {
                                    let left = bounds.size.width * (run.start as f32 / total as f32);
                                    let right = bounds.size.width * (run.end as f32 / total as f32);
                                    let fill_color = run.state.color(timeline_fill_colors);
                                    let edge_color = run.state.color(timeline_colors);
                                    let radius = (right - left).min(px(6.));
                                    let left_radius = if run.start == 0 { radius } else { px(0.) };
                                    let right_radius = if run.end == total { radius } else { px(0.) };
                                    window.paint_quad(fill(Bounds::new(point(bounds.origin.x + left, bounds.origin.y + px(12.)),
                                        size(right - left, px(12.))), rgb(fill_color)).corner_radii(gpui::Corners {
                                            top_left: left_radius, bottom_left: left_radius,
                                            top_right: right_radius, bottom_right: right_radius,
                                        }).border_widths(gpui::Edges {
                                            top: px(0.), right: px(0.), bottom: px(2.), left: px(0.),
                                        }).border_color(rgb(edge_color)));
                                }
                                let fraction = chapter_seek::marker_fraction(current, total, finished).unwrap_or(0.);
                                let x = (bounds.size.width * fraction - px(3.5))
                                    .clamp(px(0.), (bounds.size.width - px(7.)).max(px(0.)));
                                let marker_color = if current_failed { timeline_colors.unavailable } else { timeline_colors.current };
                                for (inset, color) in [(0., palette.text), (1., palette.background), (2., marker_color)] {
                                    let inset = px(inset);
                                    let width = px(7.) - inset * 2.;
                                    window.paint_quad(fill(Bounds::new(point(bounds.origin.x + x + inset, bounds.origin.y + px(9.) + inset),
                                        size(width, px(18.) - inset * 2.)), rgb(color)).corner_radii(width / 2.));
                                }
                                if let Some(fraction) = dragging.and_then(|target| chapter_seek::marker_fraction(target, total, false)) {
                                    let width = px(13.).min(bounds.size.width);
                                    let left = (bounds.size.width * fraction - width / 2.)
                                        .clamp(px(0.), bounds.size.width - width);
                                    for (inset, color) in [(0., palette.background), (1., palette.text)] {
                                        let inset = px(inset);
                                        let border = Bounds::new(point(bounds.origin.x + left + inset, bounds.origin.y + px(10.) + inset),
                                            size((width - inset * 2.).max(px(0.)), px(16.) - inset * 2.));
                                        window.paint_quad(gpui::outline(border, rgb(color), gpui::BorderStyle::Solid));
                                    }
                                }
                            }).absolute().inset_0())
                        .when_some(hover_preview, |track, (index, state)| {
                            let fraction = gpui::relative((index as f32 + 0.5) / total as f32);
                            let label = format!("{} · {} / {}", seek_status_label(index, state), index + 1, total);
                            track.child(div().absolute().left(fraction).top(px(5.)).w(px(0.)).h(px(0.))
                                .child(gpui::anchored().anchor(gpui::Anchor::BottomCenter).snap_to_window_with_margin(px(8.))
                                    .child(div().id("chapter-hover-preview").flex().items_center().gap_2().px_2().py_1()
                                        .rounded_md().border_1().border_color(rgb(palette.muted))
                                        .bg(rgb(palette.sheet)).text_color(rgb(palette.text)).whitespace_nowrap()
                                        .role(gpui::Role::Tooltip).aria_label(label.clone())
                                        .child(div().size(px(8.)).flex_shrink_0().rounded_full().bg(rgb(state.color(timeline_colors))))
                                        .child(label))))
                        })
                        .when_some(seek_label, |track, label| track.child(
                            div().absolute().bottom(px(34.)).left_0().right_0().px_3().py_1()
                                .rounded_md().border_1().border_color(rgb(palette.muted))
                                .bg(rgb(palette.sheet)).text_color(rgb(palette.text)).flex().items_center().gap_2()
                                .when_some(seek_state, |card, state| card.child(div().size(px(8.)).flex_shrink_0()
                                    .rounded_full().bg(rgb(state.color(timeline_colors)))))
                                .child(div().min_w_0().child(label))))
                        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                            let Some(bounds) = hover_bounds.get() else { return; };
                            if this.timeline_drag.is_some() || bounds.size.width <= px(0.) || this.search_open || this.chapters_open || this.chapter != chapter
                                || this.reader_options_open || this.playback_speed_open
                                || !this.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, &hover_book)) { return; }
                            let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                            let Some(index) = timeline::sentence_at(fraction, total) else { return; };
                            if this.timeline_hover.as_ref().is_none_or(|(book, c, old)|
                                !Arc::ptr_eq(book, &hover_book) || *c != chapter || *old != index) {
                                this.timeline_hover = Some((hover_book.clone(), chapter, index));
                                cx.notify();
                            }
                        }))
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if !*hovered && this.timeline_drag.is_none()
                                && this.timeline_hover.as_ref().is_some_and(|(book, c, _)| Arc::ptr_eq(book, &exit_book) && *c == chapter) {
                                this.timeline_hover = None; cx.notify();
                            }
                        }))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let Some(bounds) = down_bounds.get() else { return; };
                            if window.viewport_size() != viewport || bounds.size.width <= px(0.)
                                || this.search_open || this.chapters_open || this.chapter != chapter
                                || !this.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, &down_book)) { return; }
                            let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                            if let Some(target) = timeline::sentence_at(fraction, total) {
                                window.focus(&this.chapter_track_focus, cx);
                                this.timeline_drag = Some(TimelineDrag { book: down_book.clone(), chapter, target,
                                    viewport, player_height: player_height.get() });
                                this.timeline_hover = None;
                                cx.notify();
                            }
                        }))
                        .on_mouse_up(MouseButton::Left, cx.listener(move |this, event: &MouseUpEvent, window, cx| {
                            if !this.timeline_drag.as_ref().is_some_and(|drag| drag.belongs_to(&up_book, chapter)) { return; }
                            let Some(bounds) = up_bounds.get() else { this.timeline_drag = None; cx.notify(); return; };
                            if bounds.size.width <= px(0.) { this.timeline_drag = None; cx.notify(); return; }
                            let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                            if let Some(target) = timeline::sentence_at(fraction, total) {
                                this.finish_timeline_drag(&up_book, chapter, target + hidden, window, cx);
                            }
                        }))
                        .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, event: &MouseUpEvent, window, cx| {
                            if !this.timeline_drag.as_ref().is_some_and(|drag| drag.belongs_to(&outside_book, chapter)) { return; }
                            let Some(bounds) = outside_bounds.get() else { this.timeline_drag = None; cx.notify(); return; };
                            if bounds.size.width <= px(0.) { this.timeline_drag = None; cx.notify(); return; }
                            let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                            if let Some(target) = timeline::sentence_at(fraction, total) {
                                this.finish_timeline_drag(&outside_book, chapter, target + hidden, window, cx);
                            }
                            this.timeline_hover = None;
                        })));
                // Leave the track and transport under the pointer while the
                // live readout wraps or sheds rows inside its available space.
                let portrait_queue = compact_timeline && !short_landscape;
                let queue = || div().id("queue-summary").role(gpui::Role::Label)
                    .aria_label(queue_summary.clone()).aria_value(queue_summary.clone())
                    .min_w_0().flex().flex_wrap().gap_x_1().text_color(rgb(palette.muted))
                    .children(queue_summary.split_inclusive(" · ").map(|metric|
                        div().max_w_full().flex_shrink_0().child(metric.trim_end().to_owned())));
                let position_row = div().flex().flex_row().flex_wrap().justify_between().gap_x_3()
                    .when_some(book_left.filter(|seconds| compact_timeline && *seconds > 0), |row, seconds|
                        row.child(format!("{remaining_scope}: {}", timeline::duration_label(seconds, narration_minimum, true))))
                    .child(position_label)
                    .when_some(completion, |row, message| row.child(stat("reading-complete", message.into())))
                    .when(!compact_timeline, |row| row.child(stat("queue-summary", queue_summary.clone())));
                let summary = if compact_timeline {
                    let details = div().id("chapter-details-toggle").flex_shrink_0().min_h(px(44.)).py_1().px_2().rounded_md()
                            .bg(rgb(palette.sheet)).cursor_pointer().role(gpui::Role::Button)
                            .track_focus(&tab_focus(&self.timeline_details_focus, transport_keyboard))
                            .focus_visible(|style| style.bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)))
                            .aria_label("Chapter details").aria_expanded(details_open)
                            .aria_description(format!("{}. {tts_label}",
                                if details_open { "Hide chapter statistics" } else { "Show chapter statistics" }))
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = details_reader.update(cx, |this, cx| this.toggle_timeline_details(window, cx));
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.toggle_timeline_details(window, cx)))
                            .flex().flex_col().items_end().justify_center()
                            .child(div().text_xs().child(format!("TTS {tts_covered}/{total}")))
                            .child(div().flex().items_center().gap_1().child("Details")
                                .child(player_icon(PlayerIcon::Details { expanded: details_open }, palette.text)));
                    let row = div().flex().flex_row().justify_between().gap_3().items_center();
                    if portrait_queue {
                        row.child(position_row.flex_1().min_w_0()).child(details)
                    } else {
                        div().flex().flex_col().child(position_row).child(row.child(queue().flex_1()).child(details))
                    }
                } else {
                    position_row
                };
                let resume_follow = (self.playing && self.follow_narration && follow_suspended
                    && !self.search_open && !self.chapters_open).then(|| {
                        let reader = cx.weak_entity();
                        div().id("resume-follow").min_h(px(44.)).px_3().rounded_md()
                            .flex().items_center().cursor_pointer().bg(rgb(palette.sheet)).text_color(rgb(palette.text))
                            .focus_visible(|style| style.bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)))
                            .role(gpui::Role::Button).focusable().aria_label("Resume follow")
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = reader.update(cx, |this, cx| this.resume_follow(cx));
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.resume_follow(cx)))
                            .child("Resume follow")
                    });
                let wait_label = match (chapter_complete, next_preparation) {
                    (true, Some(label)) => Some(format!("Chapter complete · {label}")),
                    (true, None) => Some("Chapter complete".to_owned()),
                    (false, _) if waiting_for_audio => Some(playback_status::WAITING_FOR_AUDIO.to_owned()),
                    _ => None,
                };
                let wait_notice = wait_label.map(|label|
                    div().id("playback-wait").role(gpui::Role::Status).aria_label(label.clone())
                        .text_color(rgb(palette.text)).child(label));
                let (inline_follow, inline_wait) = if short_landscape {
                    (resume_follow, wait_notice)
                } else {
                    // Keep transient rows outside the measured player so a
                    // preparation wait cannot move a held seek target.
                    if portrait_queue || resume_follow.is_some() || wait_notice.is_some() {
                        chapter_activity = Some(div().px_5().pt_2().flex_shrink_0().text_sm()
                            .when(portrait_queue, |activity| activity.child(queue()))
                            .children(wait_notice).children(resume_follow));
                    }
                    (None, None)
                };
                let readout = div().id("chapter-progress-readout").flex().flex_col()
                    .when(pin_player || short_landscape, |panel| panel.flex_1().min_h_0().overflow_y_scroll())
                    .child(summary)
                    .children(inline_follow)
                    .children(inline_wait)
                    .when_some(retry.filter(|_| !compact_timeline || details_open), |panel, preload| {
                        let accessible = preload.clone();
                        let reader = cx.weak_entity();
                        let selected = self.sentence;
                        panel.child(div().flex().flex_row().child(div().id("retry-preparation").my_1().px_2().py_1().rounded_md()
                            .bg(rgb(palette.sheet)).cursor_pointer().role(gpui::Role::Button).focusable()
                            .focus_visible(|style| style.bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)))
                            .aria_label("Retry preparation")
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                let _ = reader.update(cx, |this, cx| this.retry_chapter_preparation(&accessible, selected, window, cx));
                            })
                            .on_click(cx.listener(move |this, _, window, cx| this.retry_chapter_preparation(&preload, selected, window, cx)))
                            .child("Retry preparation")))
                    })
                    .when(!compact_timeline || details_open, |panel| {
                        let stats = div().flex().flex_row().flex_wrap().gap_x_3().gap_y_1().text_color(rgb(palette.muted))
                            .when(compact_timeline, |row| row.pt_1())
                            .child(stat("tts-stat", tts_label))
                            .when_some(stt_label, |row, label| row.child(stat("stt-stat", label)))
                            .child(stat("passed-stat", passed_label))
                            .child(stat("generated-stat", format!("Generated: {generated_total}/{total}")))
                            .when(saved_count > 0, |row| row.child(stat("saved-audio-stat", format!("Saved audio: {saved_count}/{total}"))))
                            .when(playback_active && prepared_earlier > 0, |row| {
                                row.child(stat("prepared-earlier-stat", format!("Prepared earlier: {prepared_earlier}")))
                            })
                            .child(stat("chapter-stat", format!("Chapter {} of {}", chapter + 1, chapter_count)))
                            .when_some(page, |row, (number, total)| row.child(stat("page-stat", format!("Page: {number}/{total}"))))
                            .when_some(book_percent, |row, percent| row.child(stat("book-stat", format!("Book position: {}.{}%", percent / 10, percent % 10))))
                            .when_some(chapter_time, |row, (position, total)|
                                row.child(stat("chapter-clock", format!("Chapter time: ~{} / {}",
                                    pace_estimate::format_clock(position), chapter_total_text(position, total)))))
                            .when_some(chapter_left, |row, seconds|
                                row.child(stat("chapter-left", format!("Chapter left: {}", timeline::duration_label(seconds, chapter_minimum, true)))))
                            .when_some(book_left, |row, seconds|
                                row.child(stat("book-left", format!("{remaining_scope}: {}{}", timeline::duration_label(seconds, narration_minimum, true),
                                    if rough_narration { " (rough)" } else { "" }))))
                            .when_some(pace_label, |row, label| row.child(stat("reading-pace", label)))
                            .when_some(finish_text, |row, text| {
                                row.child(stat("estimated-finish", format!("Estimated finish: ~{text}")))
                            });
                        if !compact_timeline { return panel.child(stats); }
                        let scroll_up_reader = cx.weak_entity();
                        let scroll_down_reader = cx.weak_entity();
                        let details_panel = div().id("chapter-details").overflow_y_scroll()
                            .when(short_landscape, |details| details.flex_1().min_h_0())
                            .when(show_details_in_reading_pane, |details| details.px_4().py_2().bg(rgb(palette.bar)))
                            .when(!short_landscape, |details| details.max_h(details_max_height))
                            .track_scroll(&self.timeline_details_scroll).role(gpui::Role::ScrollView)
                            .track_focus(&tab_focus(&self.timeline_stats_focus, transport_keyboard))
                            .focus_visible(|style| style.border_2().border_color(rgb(palette.accent)))
                            .aria_label("Chapter statistics")
                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| {
                                let _ = scroll_up_reader.update(cx, |this, cx| this.scroll_timeline_details(false, cx));
                            })
                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| {
                                let _ = scroll_down_reader.update(cx, |this, cx| this.scroll_timeline_details(true, cx));
                            })
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                if event.keystroke.modifiers.modified() { return; }
                                let forward = match event.keystroke.key.as_str() {
                                    "down" | "pagedown" => true,
                                    "up" | "pageup" => false,
                                    _ => return,
                                };
                                this.scroll_timeline_details(forward, cx);
                                cx.stop_propagation();
                            }))
                            .child(stats);
                        if show_details_in_reading_pane {
                            reading_details = Some(details_panel.text_sm().into_any_element());
                            panel
                        } else {
                            panel.child(details_panel)
                        }
                    });
                root.child(progress.child(readout))
            })
            .child(transport.flex_shrink_0());
        let voice_progress = voice_loading.map(|stage| {
            let percent = stage.percent();
            div().px_5().pb_2().flex().flex_wrap().items_center().justify_center().gap_2().text_sm().flex_shrink_0()
                .when(short_landscape, |row| row.px_2().gap_1())
                .text_color(rgb(palette.muted))
                .child(div().id("voice-loading").w(px(72.)).h(px(6.)).flex_shrink_0().rounded_full()
                    .bg(rgb(timeline_colors.pending)).role(gpui::Role::ProgressIndicator)
                    .aria_label("Voice loading").aria_description(stage.label)
                    .aria_min_numeric_value(0.).aria_max_numeric_value(100.).aria_numeric_value(f64::from(percent))
                    .child(div().h_full().w(gpui::relative(f32::from(percent) / 100.)).rounded_full().bg(rgb(palette.accent))))
                .child(div().min_w_0().max_w_full().text_center().child(format!("{} {percent}%", stage.label)))
        });
        let (reader_loading, footer_loading) = if short_landscape { (voice_progress, None) } else { (None, voice_progress) };
        let footer_content = if let Some(activity) = chapter_activity {
            div().w_full().max_w(px(704.)).flex().flex_col().child(activity).child(player).into_any_element()
        } else {
            player.into_any_element()
        };
        let note_card = self.note_card(text_size, reading_font, cx);
        let footer = self.book.is_some().then(|| div().flex().flex_col().w_full().flex_shrink_0()
            .when(short_landscape, |footer| footer.w(px(player_width)).h_full()
                .border_l_1().border_color(rgb(palette.border)))
            .children(note_card)
            .children(footer_loading)
            .child(div().w_full().flex().justify_center()
                .flex_shrink_0().border_t_1().border_color(rgb(palette.border))
                .when(short_landscape, |footer| footer.flex_col().flex_1().min_h_0().border_t_0())
                .bg(gpui::linear_gradient(180., gpui::linear_color_stop(rgb(palette.background), 0.),
                    gpui::linear_color_stop(rgb(palette.bar), 1.))).child(footer_content)));
        let body = render_body(reading_details, reading_preview, cx);
        div().size_full().flex().when(!short_landscape, |root| root.flex_col())
            .when_some(interface_font, |root, font| root.font_family(font))
            .bg(rgb(palette.background)).text_color(rgb(palette.text))
            .child(body.flex_1().min_h_0().children(reader_loading)).children(footer)
    }
}

fn estimated_finish_time(remaining_seconds: u64) -> Option<String> {
    use chrono::Datelike;
    let seconds = i64::try_from(remaining_seconds).ok()?;
    let now = chrono::Local::now();
    let finish = now.checked_add_signed(chrono::TimeDelta::try_seconds(seconds)?)?;
    Some(if finish.date_naive() == now.date_naive() {
        finish.format("%H:%M").to_string()
    } else {
        format!("{}-{:02}-{:02} {}", finish.year(), finish.month(), finish.day(), finish.format("%H:%M"))
    })
}

fn data_dir() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("NARRATOR_DATA_DIR") {
        return Some(path.into());
    }
    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Narrator"));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(|p| PathBuf::from(p).join("Library/Application Support/Narrator"));
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
            .map(|p| p.join("narrator"))
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg == "--smoke") {
        if args.len() != 4 {
            eprintln!("usage: narrator-desktop --smoke BOOK.epub MODEL_DIR");
            std::process::exit(2);
        }
        let outcome = std::fs::read(&args[2])
            .map_err(|e| e.to_string())
            .and_then(|bytes| reader_epub::parse_epub(&bytes))
            .and_then(|book| {
                let sentence = book
                    .chapters
                    .iter()
                    .flat_map(|ch| ch.sentences.iter())
                    .next()
                    .ok_or("no readable sentences")?
                    .text
                    .clone();
                audio_smoke::stream_audio(
                    PathBuf::from(&args[3]),
                    vec![sentence],
                    Arc::new(AtomicBool::new(true)),
                )
            });
        match outcome {
            Ok(()) => println!("EPUB import and speech output completed"),
            Err(e) => {
                eprintln!("smoke test failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let model = std::env::var_os("NARRATOR_PHONON_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../../assets/android/models/phonon-31m-en"));
    // "narrator-desktop BOOK.epub", which is also how file managers open one.
    let book = args.get(1).map(PathBuf::from);
    application().run(move |cx| {
        init(cx);
        let _ = open_window(WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let mut reader = Reader::new(model, window, cx);
                if book.is_some() { reader.open(book, cx); }
                reader
            })
        });
        cx.activate(true);
    });
}

#[cfg(test)]
mod reader_tests {
    use super::{
        adjacent_sentence, narration_last, paragraph_highlights, paragraph_highlights_reference,
        reading_blocks, format_plan, FormatRange, ReadingBlock,
    };
    use gpui_kit::{FontStyle, FontWeight};

    #[test]
    fn web_backup_file_import_preserves_progress_on_duplicate_and_rejects_invalid_data() {
        let dir = std::env::temp_dir().join(format!("narrator-desktop-backup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("backup.json");
        let mut backup: serde_json::Value = serde_json::from_slice(include_bytes!("../fixtures/web-backup.json")).unwrap();
        backup["preferences"]["epub-reader-tts"] = serde_json::json!({"state":{"currentVoice":"sky-v3"}});
        std::fs::write(&path, serde_json::to_vec(&backup).unwrap()).unwrap();
        let library = super::Library::open(dir.join("library")).unwrap();
        let (first, entries, previews, imported) = super::import_backup_file(&library, &path).unwrap();
        assert_eq!((first.added, first.already_present), (1, 0));
        assert_eq!(imported.appearance, Some(reader_library::web_appearance::WebAppearance {
            theme: Some(reader_library::web_appearance::WebTheme::Sepia), text_size: Some(26),
        }));
        assert_eq!(imported.follow, Some(reader_library::web_appearance::WebFollow { enabled: Some(true),
            position: Some(reader_library::web_appearance::WebScrollPosition::Center) }));
        assert_eq!(imported.voice, Some(reader_library::web_appearance::WebVoice::SkyV3));
        assert_eq!(imported.playback, None);
        let entry = &entries[0]; let mut progress = entry.progress.clone().unwrap();
        assert!(previews.get(&entry.id).is_some_and(|preview| preview.matches(&progress)));
        progress.updated_at_ms += 1;
        library.set_progress(&entry.id, progress.clone()).unwrap();
        backup["preferences"]["epub-reader-playback"] = serde_json::json!({"state": {
            "volume": 0.35, "audioPlaybackRate": 1.25, "allowBackgroundPlayback": true,
            "speechRate": 1.1, "enableASR": false,
        }});
        std::fs::write(&path, serde_json::to_vec(&backup).unwrap()).unwrap();
        let (duplicate, entries, _, imported) = super::import_backup_file(&library, &path).unwrap();
        assert_eq!((duplicate.added, duplicate.already_present), (0, 1));
        assert_eq!(entries[0].progress.as_ref(), Some(&progress));
        assert_eq!(imported.playback, Some(super::WebPlayback {
            volume: Some(35), speed: Some(125), background: Some(true),
            generation_speed: Some(110), word_timing: Some(false),
        }));
        assert_eq!(super::ImportedPreferences::load(&library).playback, imported.playback);
        std::fs::write(&path, b"not a backup").unwrap();
        assert!(super::import_backup_file(&library, &path).is_err());
        assert_eq!(library.books().unwrap()[0].progress.as_ref(), Some(&progress));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chapter_selection_rejects_stale_books_and_invalid_indices() {
        let book = std::sync::Arc::new(reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap());
        let other = std::sync::Arc::new(reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap());
        assert!(super::rendered_chapter_is_current(Some(&book), &book, 0));
        assert!(!super::rendered_chapter_is_current(Some(&other), &book, 0));
        assert!(!super::rendered_chapter_is_current(None, &book, 0));
        assert!(!super::rendered_chapter_is_current(Some(&book), &book, book.chapters.len()));
    }

    #[test]
    fn seeking_at_sleep_deadline_does_not_restart_playback() {
        let now = std::time::Instant::now();
        let mut timer = super::sleep_timer::SleepTimer::default();
        timer.start(std::time::Duration::from_secs(5), now, true);
        let expired = timer.observe(now + std::time::Duration::from_secs(5), false);
        assert!(expired);
        assert!(!super::start_after_timeline_seek(false, expired));
        assert!(super::start_after_timeline_seek(false, false));
        assert!(!super::start_after_timeline_seek(true, false));
    }

    #[test]
    fn refreshed_library_keeps_queued_progress_for_immediate_reopen() {
        use reader_library::{BookEntry, BookFormat, Progress};
        let entry = |id: &str| BookEntry {
            id: id.into(), title: id.into(), author: String::new(), added_at_ms: 0,
            progress: None, format: BookFormat::Epub,
        };
        let mut entries = vec![entry("one"), entry("two")];
        let progress = Progress { sentence_finished: false, completed_chapter_ms: None, chapter_id: "chapter".into(), sentence_index: 3,
            sentence_text: "New position.".into(), updated_at_ms: 1 };
        super::overlay_pending_progress(&mut entries, Some(("two".into(), progress.clone())));
        assert_eq!(entries[0].progress, None);
        assert_eq!(entries[1].progress, Some(progress));

        let mut revisions = std::collections::HashMap::from([("two".to_owned(), 7)]);
        assert!(super::progress_revision_is_current(&revisions, "two", Some(7)));
        revisions.insert("two".into(), 8);
        assert!(!super::progress_revision_is_current(&revisions, "two", Some(7)));
        assert!(!super::progress_revision_is_current(&revisions, "missing", None));
    }

    #[test]
    fn stale_library_refresh_cannot_replace_a_newer_navigation_or_open_book() {
        assert!(super::library_refresh_is_current(3, 3, false));
        assert!(!super::library_refresh_is_current(4, 3, false));
        assert!(!super::library_refresh_is_current(3, 3, true));
        // Startup read (id zero) must not replace an open or picker action.
        assert!(!super::library_refresh_is_current(1, 0, false));
    }

    #[test]
    fn sentence_clicks_preserve_playback_intent_and_reject_stale_rows() {
        use std::sync::Arc;
        let book = Arc::new(reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap());
        let other = Arc::new(reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap());
        assert!(super::rendered_sentence_is_current(Some(&book), Some(&book), 0, 0, 0));
        assert!(!super::rendered_sentence_is_current(Some(&book), Some(&other), 0, 0, 0));
        assert!(!super::rendered_sentence_is_current(Some(&book), Some(&book), 1, 0, 0));
        assert!(!super::rendered_sentence_is_current(Some(&book), Some(&book), 0, 0, usize::MAX));
        assert!(!super::rendered_sentence_is_current(None, Some(&book), 0, 0, 0));
        assert!(super::restart_after_sentence_selection(true, false));
        assert!(!super::restart_after_sentence_selection(true, true));
        assert!(!super::restart_after_sentence_selection(false, false));
        assert!(!super::restart_after_sentence_selection(false, true));
    }

    #[test]
    fn narration_locates_a_real_epub_sentence_in_its_reading_block() {
        let book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
            .unwrap();
        let chapter = &book.chapters[0];
        let blocks = reading_blocks(chapter);
        for (sentence, data) in chapter.sentences.iter().enumerate() {
            let index = super::sentence_block_index(&blocks, sentence).unwrap();
            assert_eq!(super::sentence_list_row(&blocks, sentence), Some(index + 1));
            match &blocks[index] {
                ReadingBlock::Text { text, sentences, .. } => {
                    let (range, _) = sentences.iter().find(|(_, id)| *id == sentence).unwrap();
                    assert_eq!(&text.as_ref()[range.clone()], data.text);
                }
                ReadingBlock::Image { .. } => panic!("sentence mapped to an image"),
            }
        }
        assert!(super::sentence_block_index(&blocks, chapter.sentences.len()).is_none());
        assert!(super::sentence_list_row(&blocks, chapter.sentences.len()).is_none());
    }

    #[test]
    fn narration_keeps_distinct_document_title_and_stored_indexes() {
        let book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
            .unwrap();
        let first = reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 0)
            .next()
            .unwrap();
        assert_eq!((first.chapter, first.sentence), (0, 0));
        assert_eq!(first.text, "Chapter 1.");
        assert_eq!(
            reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 1)
                .next()
                .unwrap()
                .sentence,
            1
        );
        assert_eq!(
            reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 2)
                .next()
                .unwrap()
                .sentence,
            2
        );
        assert!(narration_last(&book, 0, 0).unwrap().0 >= 1);
        assert!(narration_last(&book, book.chapters.len(), 0).is_none());
    }

    #[test]
    fn sentence_navigation_preserves_original_indexes_across_chapters() {
        let book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
            .unwrap();
        let first = reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 0)
            .next()
            .unwrap();
        assert_eq!(
            adjacent_sentence(&book, 0, 0, true),
            Some((0, 1))
        );
        assert_eq!(
            adjacent_sentence(&book, first.chapter, first.sentence, false),
            None
        );
        let last_first = reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 0)
            .take_while(|item| item.chapter == 0)
            .last()
            .unwrap();
        let first_second = reader_epub::speech_cursor::SpeechCursor::new(&book, 1, 0)
            .next()
            .unwrap();
        assert_eq!(
            adjacent_sentence(&book, last_first.chapter, last_first.sentence, true),
            Some((first_second.chapter, first_second.sentence))
        );
        assert_eq!(
            adjacent_sentence(&book, first_second.chapter, first_second.sentence, false),
            Some((last_first.chapter, last_first.sentence))
        );
        assert_eq!(
            adjacent_sentence(&book, book.chapters.len(), 0, false),
            None
        );
    }

    #[test]
    fn sentence_navigation_skips_supplementary_chapters_but_allows_direct_access() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        let copied: reader_epub::Chapter = serde_json::from_value(serde_json::to_value(&book.chapters[0]).unwrap()).unwrap();
        book.chapters.insert(1, copied);
        book.chapters[1].linear = false;
        let last = reader_epub::speech_cursor::SpeechCursor::new(&book, 0, 0).take_while(|s| s.chapter == 0).last().unwrap();
        let next = reader_epub::speech_cursor::SpeechCursor::new(&book, 2, 0).next().unwrap();
        assert_eq!(adjacent_sentence(&book, last.chapter, last.sentence, true), Some((next.chapter, next.sentence)));
        assert_eq!(adjacent_sentence(&book, next.chapter, next.sentence, false), Some((last.chapter, last.sentence)));
        let direct = reader_epub::speech_cursor::SpeechCursor::new(&book, 1, 0).next().unwrap();
        assert_eq!(direct.chapter, 1);
    }

    #[test]
    fn blocks_keep_clickable_sentences_formatting_and_images_in_order() {
        let book =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample-image.epub"))
                .unwrap();
        let chapter = &book.chapters[0];
        let blocks = reading_blocks(chapter);
        let mut seen = Vec::new();
        let mut image_count = 0;
        let mut image_positions = Vec::new();
        for block in &blocks {
            match block {
                ReadingBlock::Text {
                    text,
                    formatting,
                    sentences,
                    ..
                } => {
                    let _ = formatting;
                    for (range, index) in sentences {
                        assert_eq!(&text[range.clone()], chapter.sentences[*index].text);
                        seen.push(*index);
                    }
                }
                ReadingBlock::Image { image, .. } => {
                    assert!(image.is_some());
                    image_positions.push(seen.len());
                    image_count += 1;
                }
            }
        }
        assert_eq!(seen, (0..chapter.sentences.len()).collect::<Vec<_>>());
        assert_eq!(image_count, chapter.images.len());
        assert_eq!(
            image_positions,
            chapter
                .images
                .iter()
                .map(|image| image.sentence_index.min(chapter.sentences.len()))
                .collect::<Vec<_>>()
        );
        let formatted =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
                .unwrap();
        assert!(reading_blocks(&formatted.chapters[0]).iter().any(
            |block| matches!(block, ReadingBlock::Text { formatting, .. } if !paragraph_highlights(formatting, None, None).is_empty())
        ));
    }

    #[test]
    fn heading_levels_survive_desktop_block_planning() {
        let make = |text: &str, level: u8| reader_epub::Sentence {
            id: text.into(), chapter_id: "c".into(), text: text.into(), start_index: 0,
            end_index: text.len(), formatting: vec![], block_type: Some("heading".into()),
            block_level: Some(level), is_block_start: false, is_block_end: false, spoken: None,
        };
        let chapter = reader_epub::Chapter { id: "c".into(), href: "c.xhtml".into(),
            title: "Other".into(), content: String::new(), plain_text: String::new(), images: vec![],
            linear: true, sentences: vec![make("Major", 1), make("Minor", 3)] };
        let blocks = reading_blocks(&chapter);
        assert_eq!(blocks.len(), 2);
        assert!(matches!(&blocks[0], ReadingBlock::Text { text, level: Some(1), sentences, .. }
            if text.as_ref() == "Major" && sentences == &vec![(0..5, 0)]));
        assert!(matches!(&blocks[1], ReadingBlock::Text { text, level: Some(3), sentences, .. }
            if text.as_ref() == "Minor" && sentences == &vec![(0..5, 1)]));
    }

    #[test]
    fn duplicate_title_reveals_one_real_heading_at_both_saved_positions() {
        let book = reader_epub::parse_epub(include_bytes!(
            "../fixtures/block-hierarchy.epub"
        )).unwrap();
        let chapter = &book.chapters[0];
        assert_eq!(chapter.sentences[0].text, "Typography.");
        let blocks = reading_blocks(chapter);
        assert!(matches!(&blocks[0], ReadingBlock::Text {
            text, chapter_heading: true, sentences, ..
        } if text.as_ref() == "Typography" && sentences.as_slice() == [(0..10, 1)]));
        assert_eq!(super::sentence_list_row(&blocks, 0), Some(1));
        assert_eq!(super::sentence_list_row(&blocks, 1), Some(1));
        assert_eq!(super::sentence_list_row(&blocks, 2), Some(2));
    }

    #[test]
    fn planned_desktop_highlights_match_previous_painter() {
        let mut seed = 42u64;
        let mut next = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1); (seed >> 32) as usize };
        for _ in 0..3000 {
            let len = 1 + next() % 80;
            let mut formats = Vec::new();
            for _ in 0..next() % 40 {
                let a = next() % len; let b = a + 1 + next() % (len - a);
                formats.push(FormatRange { range: a..b, kind: ["bold", "italic", "underline", "unknown"][next() % 4].into() });
            }
            let selected = if next() % 2 == 0 { let a = next() % len; Some(a..a+1+next()%(len-a)) } else { None };
            let active = if next() % 2 == 0 { let a = next() % len; Some(a..a+1+next()%(len-a)) } else { None };
            let plan = format_plan::FormatPlan::new(len, formats.iter().map(|f| (&f.range, f.kind.as_str())));
            assert_eq!(paragraph_highlights(&plan, selected.clone(), active.clone()),
                       paragraph_highlights_reference(&"a".repeat(len), &formats, selected, active));
        }
    }

    #[test]
    fn sentence_background_preserves_formatting_and_active_word_priority() {
        let bold = 0..10;
        let plan = format_plan::FormatPlan::new(10, [(&bold, "bold")]);
        let theme = super::reader_theme::Theme::Dark;
        let mark = theme.unavailable_sentence_background();
        let highlights = super::paragraph_highlights_for_theme(
            &plan, Some(4..8), Some(5..7), &[(0..10, mark)], theme, 1., false);
        let background = |at| highlights.iter().find(|(range, _)| range.contains(&at)).unwrap().1.background_color;
        assert_eq!(background(1), Some(super::rgb(mark).into()));
        assert_eq!(background(4), Some(super::rgb(0x22152e).into()));
        assert_eq!(background(5), Some(super::rgb(theme.word_background()).into()));
        assert!(highlights.iter().all(|(_, style)| style.font_weight == Some(super::FontWeight::BOLD)));
    }

    #[test]
    fn active_word_uses_the_shared_word_mark_in_each_theme() {
        let plan = format_plan::FormatPlan::new(5, std::iter::empty::<(&std::ops::Range<usize>, &str)>());
        for theme in [super::reader_theme::Theme::Dark, super::reader_theme::Theme::Sepia, super::reader_theme::Theme::Light] {
            let word = super::paragraph_highlights_for_theme(&plan, None, Some(0..5), &[], theme, 1., false);
            assert_eq!(word[0].1.background_color, Some(super::rgb(theme.word_background()).into()));
            assert_eq!(word[0].1.color, Some(super::rgb(theme.palette().text).into()));
        }
        let fading = super::paragraph_highlights_for_theme(&plan, None, Some(0..5), &[], super::reader_theme::Theme::Dark, 0.65, false);
        assert!((fading[0].1.background_color.unwrap().a - 0.65).abs() < 0.001);
    }

    #[test]
    fn playback_sentence_uses_underline_and_preserves_authored_formatting() {
        let bold = 0..10;
        let underline = 2..4;
        let plan = format_plan::FormatPlan::new(10, [(&bold, "bold"), (&underline, "underline")]);
        let theme = super::reader_theme::Theme::Dark;
        let highlights = super::paragraph_highlights_for_theme(
            &plan, Some(0..10), Some(5..7), &[], theme, 1., true);
        let at = |index| &highlights.iter().find(|(range, _)| range.contains(&index)).unwrap().1;
        assert_eq!(at(0).background_color, None);
        assert_eq!(at(0).underline.as_ref().unwrap().thickness, super::px(2.));
        assert_eq!(at(0).underline.as_ref().unwrap().color, Some(super::rgb(theme.sentence_underline()).into()));
        assert_eq!(at(2).underline.as_ref().unwrap().thickness, super::px(1.));
        assert_eq!(at(5).background_color, Some(super::rgb(theme.word_background()).into()));
        assert_eq!(at(5).underline.as_ref().unwrap().thickness, super::px(2.));
        assert!(highlights.iter().all(|(_, style)| style.font_weight == Some(super::FontWeight::BOLD)));
    }

    #[test]
    fn overlapping_styles_and_selection_form_disjoint_utf8_ranges() {
        let ranges = vec![
            FormatRange {
                range: 0..4,
                kind: "bold".into(),
            },
            FormatRange {
                range: 2..6,
                kind: "italic".into(),
            },
        ];
        let plan = format_plan::FormatPlan::new(6, ranges.iter().map(|f| (&f.range, f.kind.as_str())));
        let output = paragraph_highlights(&plan, Some(3..5), None);
        assert!(output
            .windows(2)
            .all(|pair| pair[0].0.end <= pair[1].0.start));
        let inside = output.iter().find(|(range, _)| range == &(3..4)).unwrap();
        assert_eq!(inside.1.font_weight, Some(FontWeight::BOLD));
        assert_eq!(inside.1.font_style, Some(FontStyle::Italic));
        assert!(inside.1.background_color.is_some());
    }
}
