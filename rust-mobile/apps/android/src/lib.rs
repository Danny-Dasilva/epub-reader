//! Experimental GPUI Android reading surface. Audio integration is in progress.
#[cfg(all(feature = "experimental-sky", any(feature = "benchmark-cold-align-overlap", feature = "benchmark-lazy-align", feature = "benchmark-phonon-deferred-windowed", feature = "benchmark-phonon-pipeline")))]
compile_error!("experimental-sky cannot be combined with experimental Phonon alignment pipelines");
#[cfg(target_os = "android")]
mod audio;
#[cfg(all(target_os = "android", feature = "reader-active-sleep"))]
mod active_sleep_control;
#[cfg(all(target_os = "android", feature = "experimental-chapter-sleep-gate"))]
mod chapter_sleep_gate;
#[cfg(target_os = "android")]
mod book_memory;
#[cfg(target_os = "android")]
mod chapter_seek;
#[cfg(target_os = "android")]
mod chapter_paging;
#[cfg(all(target_os = "android", feature = "benchmark"))]
mod benchmark;
#[cfg(target_os = "android")]
mod highlight_transition;
#[cfg(target_os = "android")]
mod spoken_progress;
#[cfg(target_os = "android")]
mod sentence_offsets;
#[cfg(target_os = "android")]
mod sentence_completion;
#[cfg(all(target_os = "android", feature = "reader-adaptive-highlight-poll"))]
mod highlight_poll;
#[cfg(target_os = "android")]
mod format_plan;
#[cfg(all(target_os = "android", feature = "reader-background-images"))]
mod image_work;
#[cfg(target_os = "android")]
mod load_epoch;
#[cfg(target_os = "android")]
mod install_progress;
#[cfg(target_os = "android")]
mod library_recent;
#[cfg(target_os = "android")]
mod library_grid;
#[cfg(target_os = "android")]
mod cover_gate;
#[cfg(target_os = "android")]
mod playback_status;
#[cfg(target_os = "android")]
mod playback_command;
#[cfg(target_os = "android")]
mod pending_progress;
#[cfg(target_os = "android")]
mod poll_gate;
#[cfg(target_os = "android")]
mod position_sample;
#[cfg(target_os = "android")]
mod queue_state;
#[cfg(all(target_os = "android", feature = "experimental-sky"))]
mod sky_cache_policy;
#[cfg(all(target_os = "android", feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
mod cache_admission;
#[cfg(all(target_os = "android", feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
mod sentence_cache;
#[cfg(target_os = "android")]
mod cache_timings;
#[cfg(target_os = "android")]
mod output_ahead;
#[cfg(target_os = "android")]
mod pace_estimate;
#[cfg(target_os = "android")]
mod generation_speed;
#[cfg(target_os = "android")]
mod reading_layout;
#[cfg(target_os = "android")]
mod reading_follow;
#[cfg(target_os = "android")]
mod follow_scroll;
#[cfg(target_os = "android")]
mod app_update;
#[cfg(target_os = "android")]
mod library_backup;
#[cfg(target_os = "android")]
mod diagnostics;
#[cfg(any(target_os = "android", test))]
mod notices;
#[cfg(target_os = "android")]
mod reading_settings;
mod leokani_assets;
#[cfg(any(test, all(target_os = "android", not(feature = "benchmark"))))]
mod leokani_graph;
#[cfg(any(test, target_os = "android"))]
mod reading_position;
mod search_context;
#[cfg(target_os = "android")]
mod keyboard_shortcuts;
mod media_commands;
#[cfg(target_os = "android")]
mod reading_progress;
#[cfg(target_os = "android")]
mod page_indicator;
#[cfg(target_os = "android")]
mod reader_theme;
#[cfg(target_os = "android")]
mod player_icons;
#[cfg(target_os = "android")]
mod speed_sleep_policy;
#[cfg(target_os = "android")]
use reader_audio::volume_slider;
#[cfg(target_os = "android")]
mod volume_requests;
#[cfg(target_os = "android")]
mod sleep_display;
#[cfg(target_os = "android")]
mod sentence_navigation;
#[cfg(target_os = "android")]
mod sentence_reveal;
#[cfg(target_os = "android")]
mod timeline_sample;
#[cfg(target_os = "android")]
mod timeline_runs;
#[cfg(all(target_os = "android", feature = "reader-ime-viewport"))]
mod ime_viewport_probe;
#[cfg(target_os = "android")]
mod android {
    mod about;
    mod pictures;
    use crate::audio;
    use crate::player_icons::{player_icon, player_loading_icon, reader_header_icon, PlayerIcon, ReaderHeaderIcon};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use gpui::{
        Animation, AnimationExt, App, Application, Context, Entity, Focusable, FontStyle, FontWeight,
        HighlightStyle, Image, ImageFormat, ListAlignment, ListState, SharedString, StyledText,
        Subscription, UnderlineStyle, Window, WindowOptions, div, img, list, prelude::*, px, rgb,
    };
    use gpui_kit::component::input::{Input, InputEvent, InputState};
    use reader_epub::Book;
    use reader_library::{BookEntry, BookFormat, Library, Progress, ProgressPreview};
    use reader_search::SearchIndex;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    };
    use std::{
        collections::HashMap,
        ops::Range,
        rc::Rc,
        time::{Duration, Instant},
    };
    async fn playback_poll_wake(
        timer: impl std::future::Future,
        earlier: &async_channel::Receiver<Instant>,
    ) -> Result<Option<Instant>, async_channel::RecvError> {
        use std::{future::{Future, poll_fn}, pin::pin, task::Poll};
        let mut deadline = pin!(timer);
        let mut request = pin!(earlier.recv());
        poll_fn(|cx| {
            if let Poll::Ready(result) = request.as_mut().poll(cx) {
                Poll::Ready(result.map(Some))
            } else if deadline.as_mut().poll(cx).is_ready() {
                Poll::Ready(Ok(None))
            } else {
                Poll::Pending
            }
        }).await
    }

    fn settings_switch(checked: bool, palette: crate::reader_theme::Palette) -> impl IntoElement {
        div().w(px(44.)).h(px(24.)).flex_shrink_0().flex().items_center().px(px(2.)).rounded_full()
            .bg(rgb(if checked { palette.highlight } else { palette.border }))
            .when(checked, |switch| switch.justify_end())
            .child(div().w(px(20.)).h(px(20.)).rounded_full()
                .bg(rgb(if checked { palette.text } else { palette.muted })))
    }

    fn timeline_stat(id: &'static str, text: impl Into<gpui::SharedString>, color: u32) -> gpui::Stateful<gpui::Div> {
        let text = text.into();
        div().id(id).role(gpui::Role::Label).aria_label(text.clone()).text_color(rgb(color)).child(text)
    }

    fn timeline_preview_card(summary: String, state_color: u32, detail: Option<String>, palette: crate::reader_theme::Palette) -> gpui::Div {
        div().rounded_md().border_1().border_color(rgb(palette.muted))
            .bg(rgb(palette.sheet)).px(px(10.)).py_1().text_color(rgb(palette.text))
            .child(div().flex().items_center().gap(px(4.))
                .child(div().size(px(8.)).flex_shrink_0().rounded_full().bg(rgb(state_color)))
                .child(div().min_w_0().child(summary)))
            .when_some(detail, |card, text| card.child(div().text_color(rgb(palette.muted)).child(text)))
    }

    fn percent_progress(id: &'static str, label: &'static str, percent: u8, palette: crate::reader_theme::Palette) -> gpui::Stateful<gpui::Div> {
        div().id(id).h(px(4.)).rounded_full().bg(rgb(palette.border))
            .role(gpui::Role::ProgressIndicator).aria_label(label)
            .aria_min_numeric_value(0.).aria_max_numeric_value(100.).aria_numeric_value(f64::from(percent))
            .child(div().h_full().w(gpui::relative(f32::from(percent) / 100.))
                .rounded_full().bg(rgb(palette.accent)))
    }

    fn install_progress_bar(id: &'static str, bundled_sky: bool, percent: u8, palette: crate::reader_theme::Palette) -> impl IntoElement {
        let label = if bundled_sky { "Bundled Sky copy progress" } else { "Current download file" };
        percent_progress(id, label, percent, palette).mt_1().mb_1().w_full()
    }

    fn inline_timeline_stat(id: &'static str, label: &str, value: &str, text_color: u32, value_color: u32) -> gpui::Stateful<gpui::Div> {
        let summary = format!("{label}: {value}");
        if text_color == value_color {
            return timeline_stat(id, summary, text_color);
        }
        let value_range = summary.len() - value.len()..summary.len();
        let style = HighlightStyle { color: Some(rgb(value_color).into()), ..Default::default() };
        div().id(id).role(gpui::Role::Label).aria_label(summary.clone()).text_color(rgb(text_color))
            .child(StyledText::new(summary).with_highlights([(value_range, style)]))
    }

    /// Time and share left for a chapter or book, under a small label as on the web.
    fn progress_left(id: &'static str, label: &'static str, time: Option<&str>, percent_left: Option<u32>,
        palette: crate::reader_theme::Palette) -> gpui::Stateful<gpui::Div> {
        let time = time.filter(|time| *time != "unknown").map_or_else(|| "—".to_owned(), |time|
            time.strip_prefix("at least ").map_or_else(|| time.to_owned(), |minimum| format!("≥{minimum}")));
        let percent = percent_left.map(|percent| format!("{percent}% left"));
        div().id(id).role(gpui::Role::Label)
            .aria_label(format!("{label} left: {time}{}", percent.as_ref().map(|percent| format!(", {percent}")).unwrap_or_default()))
            .flex().items_baseline().gap(px(5.)).text_sm().line_height(gpui::rems(1.375)).whitespace_nowrap()
            .child(div().text_color(rgb(palette.muted)).child(label))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(palette.accent)).child(time))
            .when_some(percent, |row, percent| row.child(div().text_color(rgb(palette.text)).child(percent)))
    }

    fn timeline_grid_stat(id: &'static str, label: &str, value: String,
        palette: crate::reader_theme::Palette) -> gpui::AnyElement {
        div().id(id).flex_1().min_w_0().role(gpui::Role::Label).aria_label(format!("{label}: {value}"))
            .child(div().text_xs().line_height(px(16.)).text_color(rgb(palette.muted)).child(label.to_owned()))
            .child(div().line_height(px(20.)).font_weight(FontWeight::MEDIUM).text_color(rgb(palette.text)).child(value))
            .into_any_element()
    }

    fn sorted_library(entries: &[BookEntry]) -> Vec<BookEntry> {
        let mut sorted = entries.to_vec();
        sorted.sort_by_key(|entry| std::cmp::Reverse(entry.progress.as_ref()
            .map_or(entry.added_at_ms, |progress| progress.updated_at_ms)));
        sorted
    }

    fn reopen_focused_keyboard() {
        let result = gpui_mobile::android::jni::with_env(|env| {
            let activity = gpui_mobile::android::jni::activity(env)?;
            env.call_method(&activity, jni::jni_str!("gpuiReopenKeyboardIfHidden"),
                jni::jni_sig!("()V"), &[]).map_err(|error| error.to_string())?;
            Ok(())
        });
        if let Err(error) = result { log::warn!("Could not reopen keyboard: {error}"); }
    }

    fn set_timeline_input_unbuffered(active: bool) {
        let result = gpui_mobile::android::jni::with_env(|env| {
            let activity = gpui_mobile::android::jni::activity(env)?;
            env.call_method(&activity, jni::jni_str!("gpuiSetTimelineInputUnbuffered"),
                jni::jni_sig!("(Z)V"), &[jni::JValue::Bool(active)])
                .map_err(|error| error.to_string())?;
            Ok(())
        });
        if let Err(error) = result { log::warn!("Could not change chapter scrub input: {error}"); }
    }

    fn leave_reader() {
        let result = gpui_mobile::android::jni::with_env(|env| {
            let activity = gpui_mobile::android::jni::activity(env)?;
            env.call_method(&activity, jni::jni_str!("gpuiLeaveReader"),
                jni::jni_sig!("()V"), &[]).map_err(|error| error.to_string())?;
            Ok(())
        });
        if let Err(error) = result { log::warn!("Could not leave the reader: {error}"); }
    }

    /// A light tap under the finger for the main transport button.
    fn tick() {
        let _ = gpui_mobile::android::jni::with_env(|env| {
            let activity = gpui_mobile::android::jni::activity(env)?;
            env.call_method(&activity, jni::jni_str!("gpuiTick"), jni::jni_sig!("()V"), &[])
                .map_err(|error| { env.exception_clear(); error.to_string() })?;
            Ok(())
        });
    }

    /// Keep a damaged or inaccessible library intact and explain why the
    /// reader could not open instead of aborting the application at startup.
    struct LibraryStartupFailure { details: String }

    impl gpui::Render for LibraryStartupFailure {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().bg(rgb(0x161c24)).text_color(rgb(0xe7edf4))
                .px_5().pt_8().flex().flex_col().gap_4()
                .child(div().text_xl().font_weight(FontWeight::BOLD).child("Could not open your library"))
                .child("Your existing books and library index have not been overwritten.")
                .child("Check that app storage is accessible, then close and reopen Narrator. If the problem continues, keep your app data and seek help recovering the library.")
                .child(div().text_sm().text_color(rgb(0xb8c8d8)).child(self.details.clone()))
        }
    }
    #[cfg(feature = "reader-background-images")]
    use std::cell::RefCell;
    #[cfg(feature = "benchmark-leokani-primed-observe")]
    static PRIMED_OBSERVE_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    #[cfg(feature = "benchmark-highlight-observe")]
    static HIGHLIGHT_OBSERVE_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

    /// Register Literata's text cuts and keep a system serif available offline.
    fn reading_font(cx: &App) -> &'static str {
        let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Literata-Regular.ttf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Literata-Italic.ttf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Literata-Bold.ttf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Literata-BoldItalic.ttf")),
        ];
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            log::warn!("Could not register Literata: {error}");
            return "Noto Serif";
        }
        if cx.text_system().all_font_names().iter().any(|name| name == "Literata") {
            "Literata"
        } else {
            log::warn!("Registered Literata family is unavailable");
            "Noto Serif"
        }
    }

    fn interface_font(cx: &App) -> &'static str {
        let font: &'static [u8] = include_bytes!("../assets/fonts/DMSans.ttf");
        if let Err(error) = cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(font)]) {
            log::warn!("Could not register DM Sans: {error}");
            return "Roboto";
        }
        if cx.text_system().all_font_names().iter().any(|name| name == "DM Sans") {
            "DM Sans"
        } else {
            log::warn!("Registered DM Sans family is unavailable");
            "Roboto"
        }
    }

    /// Register an offline Arabic fallback. Failure preserves system fallback.
    fn arabic_reading_fallback(cx: &App) -> Option<gpui::FontFallbacks> {
        let font: &'static [u8] = include_bytes!("../assets/fonts/NotoNaskhArabic-Regular.ttf");
        if let Err(error) = cx
            .text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(font)])
        {
            log::warn!("Could not register Arabic fallback font: {error}");
            return None;
        }
        let available = cx
            .text_system()
            .all_font_names()
            .iter()
            .any(|name| name == "Noto Naskh Arabic");
        if !available {
            log::warn!("Registered Arabic font family is unavailable");
        }
        available.then(|| gpui::FontFallbacks::from_fonts(vec!["Noto Naskh Arabic".into()]))
    }

    enum ReadingBlock {
        ChapterHeader { title: Option<String> },
        Text {
            text: SharedString,
            global_start: usize,
            sentence_ranges: Vec<(Range<usize>, usize)>,
            #[cfg(feature = "reader-sentence-tap")]
            taps: Rc<Vec<(Range<usize>, crate::reading_layout::Tap)>>,
            formatting: Arc<crate::format_plan::FormatPlan>,
            kind: Option<String>,
            level: Option<u8>,
            indent: usize,
            chapter_heading: bool,
        },
        Image {
            #[cfg(not(feature = "reader-background-images"))]
            image: Option<Arc<Image>>,
            #[cfg(feature = "reader-background-images")]
            image: Rc<RefCell<PendingImage>>,
            alt: String,
        },
    }

    #[cfg(feature = "reader-background-images")]
    #[derive(Default)]
    struct PendingImage {
        image: Option<Arc<Image>>,
        pending: bool,
    }

    #[cfg(feature = "reader-background-images")]
    struct ImageJob {
        book: Arc<Book>,
        chapter: usize,
        generation: u64,
        #[cfg(feature = "benchmark")]
        benchmark_id: Option<String>,
        // (visible row, original chapter image index), without cloning data URLs.
        requests: Vec<(usize, usize)>,
    }

    fn image_from_data_url(value: &str) -> Option<Arc<Image>> {
        let (header, contents) = value.split_once(',')?;
        let mime = header.strip_prefix("data:")?.strip_suffix(";base64")?;
        let format = ImageFormat::from_mime_type(mime)?;
        let bytes = STANDARD.decode(contents).ok()?;
        Some(Arc::new(Image::from_bytes(format, bytes)))
    }

    /// Convert the pure row plan into GPUI resources without changing its
    /// original sentence offsets or image order.
    fn reading_blocks(book: &Book, chapter_index: usize) -> (Vec<ReadingBlock>, Vec<Option<usize>>, Vec<(usize, usize)>) {
        let chapter = &book.chapters[chapter_index];
        let name = book.place_name(chapter_index, 0);
        #[cfg(feature = "benchmark")]
        let preparation_start = Instant::now();
        #[cfg(all(feature = "benchmark", not(feature = "reader-background-images")))]
        let mut image_decode_ns = 0u128;
        #[cfg(all(feature = "benchmark", feature = "reader-background-images"))]
        let image_decode_ns = 0u128;
        #[cfg(feature = "benchmark")]
        let mut image_count = 0usize;
        #[cfg(feature = "benchmark")]
        let mut image_source_bytes = 0usize;
        #[cfg(feature = "reader-background-images")]
        let original_images: HashMap<_, _> = chapter.images.iter().enumerate()
            .map(|(index, image)| (image as *const _, index)).collect();
        #[allow(unused_mut)]
        let mut image_requests = Vec::new();
        let rows = crate::reading_layout::rows(chapter);
        let merge_heading = crate::reading_layout::merge_chapter_heading(chapter, &rows);
        let sentence_rows = crate::reading_layout::sentence_rows(chapter, &rows).into_iter()
            .map(|row| row.map(|index| index + 1)).collect();
        let mut tap_ranges = crate::reading_layout::sentence_ranges(chapter, &rows).into_iter();
        #[cfg(feature = "reader-sentence-tap")]
        let mut notes = book.navigation.numbered_notes_in(chapter_index).peekable();
        let mut blocks: Vec<_> = rows
            .into_iter()
            .enumerate()
            .map(|(_row_index, row)| match row {
                crate::reading_layout::Row::Text {
                    text,
                    global_start,
                    formatting,
                    kind,
                    level,
                    indent,
                } => {
                    let formatting = Arc::new(crate::format_plan::FormatPlan::new(
                        text.len(), formatting.iter().map(|f| (&f.range, f.kind.as_str())),
                    ));
                    let sentence_ranges = tap_ranges.next().unwrap_or_default();
                    #[cfg(feature = "reader-sentence-tap")]
                    let taps = {
                        let mut found = Vec::new();
                        for (range, sentence) in &sentence_ranges {
                            while let Some((index, note)) = notes.next_if(|(_, note)| note.sentence <= *sentence) {
                                if note.sentence == *sentence && note.end <= range.len() {
                                    found.push((range.start + note.start..range.start + note.end, index));
                                }
                            }
                        }
                        Rc::new(crate::reading_layout::tap_targets(&text, &sentence_ranges, &found))
                    };
                    ReadingBlock::Text {
                        text: text.into(),
                        global_start,
                        sentence_ranges,
                        #[cfg(feature = "reader-sentence-tap")]
                        taps,
                        formatting,
                        kind,
                        level,
                        indent,
                        chapter_heading: merge_heading && _row_index == 0,
                    }
                },
                crate::reading_layout::Row::Image(image) => {
                    let _ = tap_ranges.next();
                    #[cfg(not(feature = "reader-background-images"))]
                    {
                    #[cfg(feature = "benchmark")]
                    let start = Instant::now();
                    let decoded = image_from_data_url(&image.src);
                    #[cfg(feature = "benchmark")]
                    {
                        image_decode_ns += start.elapsed().as_nanos();
                        image_count += 1;
                        image_source_bytes = image_source_bytes.saturating_add(image.src.len());
                    }
                    ReadingBlock::Image { image: decoded, alt: image.alt.clone() }
                    }
                    #[cfg(feature = "reader-background-images")]
                    {
                        let index = original_images[&(image as *const _)];
                        image_requests.push((_row_index + 1, index));
                        #[cfg(feature = "benchmark")]
                        {
                            image_count += 1;
                            image_source_bytes = image_source_bytes.saturating_add(image.src.len());
                        }
                        ReadingBlock::Image {
                            image: Rc::new(RefCell::new(PendingImage { image: None, pending: true })),
                            alt: image.alt.clone(),
                        }
                    }
                },
            })
            .collect();
        blocks.insert(0, ReadingBlock::ChapterHeader {
            title: (!merge_heading && !crate::reading_layout::shows_own_name(chapter, &name)).then_some(name) });
        #[cfg(feature = "benchmark")]
        crate::benchmark::emit("chapter_prepare_complete", serde_json::json!({
            "elapsed_ns": preparation_start.elapsed().as_nanos().min(u64::MAX as u128) as u64,
            "image_decode_ns": image_decode_ns.min(u64::MAX as u128) as u64,
            "image_count": image_count,
            "image_source_bytes": image_source_bytes,
        }));
        (blocks, sentence_rows, image_requests)
    }

    fn paragraph_highlights(
        formatting: &crate::format_plan::FormatPlan,
        active: Option<Range<usize>>,
        spoken: Option<Range<usize>>,
        sentence_active: Option<Range<usize>>,
        played: &[Range<usize>],
        backgrounds: &[(Range<usize>, u32)],
        highlight_text: u32,
        spoken_color: u32,
        note_color: u32,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        use crate::format_plan::{BOLD, ITALIC, NOTE, QUIET, UNDERLINE, WordPaint};
        let mut highlights = Vec::new();
        formatting.for_each_segment(active.as_ref(), None, spoken.as_ref(), sentence_active.as_ref(), played, backgrounds, |segment| {
            let mut style = HighlightStyle::default();
            if segment.formatting & BOLD != 0 { style.font_weight = Some(FontWeight::BOLD); }
            if segment.formatting & ITALIC != 0 { style.font_style = Some(FontStyle::Italic); }
            if segment.formatting & UNDERLINE != 0 {
                style.underline = Some(UnderlineStyle { thickness: px(1.), ..Default::default() });
            }
            if segment.spoken || segment.played || segment.formatting & QUIET != 0 { style.color = Some(rgb(spoken_color).into()); }
            if segment.formatting & NOTE != 0 { style.color = Some(rgb(note_color).into()); }
            if let Some(color) = segment.background { style.background_color = Some(rgb(color).into()); }
            if segment.word == WordPaint::Active { style.color = Some(rgb(highlight_text).into()); }
            highlights.push((segment.range, style));
        });
        highlights
    }

    fn word_backgrounds(
        active: Option<Range<usize>>,
        previous: Option<Range<usize>>,
        color: u32,
        current_alpha: f32,
        previous_alpha: f32,
    ) -> impl Iterator<Item = (Range<usize>, gpui::Hsla)> {
        [(previous, previous_alpha), (active, current_alpha)].into_iter()
            .filter_map(move |(range, alpha)| {
                let mut color: gpui::Hsla = rgb(color).into();
                color.a *= alpha;
                range.map(|range| (range, color))
            })
    }

    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    struct PendingPreload {
        alive: Arc<AtomicBool>,
        book: Arc<Book>,
        chapter: usize,
        speed: u32,
        voice: audio::Voice,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SettingsSection {
        Reading,
        Playback,
        Voice,
        Book,
        /// The book's contents, opened from the chapter title and shown without the tabs.
        Contents,
        About,
        /// Licenses, opened from About.
        Notices,
    }

    impl SettingsSection {
        const ALL: [Self; 5] = [Self::Reading, Self::Playback, Self::Voice, Self::Book, Self::About];

        fn label(self) -> &'static str {
            match self {
                Self::Reading => "Reading",
                Self::Playback => "Playback",
                Self::Voice => "Voice",
                Self::Book => "Imported",
                Self::Contents => "Contents",
                Self::About | Self::Notices => "About",
            }
        }
    }

    struct TimelineDrag {
        book: Arc<Book>,
        chapter: usize,
        sentence: usize,
        viewport: gpui::Size<gpui::Pixels>,
        footer_height: Option<gpui::Pixels>,
    }

    fn reader_visible_size(viewport: gpui::Size<gpui::Pixels>) -> gpui::Size<gpui::Pixels> {
        #[cfg(feature = "reader-ime-viewport")]
        {
            let (left, right) = crate::ime_viewport_probe::sides();
            return gpui::size((viewport.width - px(left + right)).max(px(0.)),
                (viewport.height - px(crate::ime_viewport_probe::height())).max(px(0.)));
        }
        #[cfg(not(feature = "reader-ime-viewport"))]
        viewport
    }

    /// Space above the reader for the status bar and camera cutout. Tall cutouts
    /// need far more than the usual 24, which also covers older Android versions.
    fn status_bar_height() -> gpui::Pixels {
        #[cfg(feature = "reader-ime-viewport")]
        return px(crate::ime_viewport_probe::top().max(24.));
        #[cfg(not(feature = "reader-ime-viewport"))]
        px(24.)
    }

    /// Navigation buttons and camera cutouts at the sides, which the reader keeps clear.
    fn side_insets() -> (gpui::Pixels, gpui::Pixels) {
        #[cfg(feature = "reader-ime-viewport")]
        { let (left, right) = crate::ime_viewport_probe::sides(); return (px(left), px(right)); }
        #[cfg(not(feature = "reader-ime-viewport"))]
        (px(0.), px(0.))
    }

    /// Height of navigation buttons at the bottom. The thin gesture bar needs no
    /// more than the usual padding, and an open keyboard covers both.
    fn navigation_buttons_height() -> gpui::Pixels {
        #[cfg(feature = "reader-ime-viewport")]
        {
            let height = crate::ime_viewport_probe::bottom();
            if height > 32. && crate::ime_viewport_probe::height() == 0. { return px(height); }
        }
        px(0.)
    }

    enum BundledSkySetup {
        NotAttempted,
        Installing(Option<BundledSkyPlay>),
        Attempted,
    }
    struct BundledSkyPlay {
        book: std::sync::Weak<Book>,
        chapter: usize,
        sentence: usize,
        session: Arc<AtomicBool>,
        stop_generation: u64,
    }

    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum RetainedInventoryScope {
        Unknown,
        Chapter { chapter: usize, install_revision: u64 },
        Book { install_revision: u64 },
    }

    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
    impl RetainedInventoryScope {
        fn covers(self, chapter: usize) -> bool {
            match self {
                Self::Unknown => false,
                Self::Chapter { chapter: observed, .. } => observed == chapter,
                Self::Book { .. } => true,
            }
        }
        fn matches_installation(self, revision: u64) -> bool {
            match self {
                Self::Unknown => false,
                Self::Chapter { install_revision, .. } | Self::Book { install_revision } => install_revision == revision,
            }
        }
    }

    struct FinishEstimate {
        session: Arc<AtomicBool>,
        key: crate::pace_estimate::FinishKey,
        text: String,
    }

    struct PlaybackRecovery {
        session: Arc<AtomicBool>,
        book: std::sync::Weak<Book>,
        failed: (usize, usize),
        target: Option<(usize, usize)>,
        revision: u64,
    }

    #[derive(Default)]
    struct SentenceSelection {
        reveal: bool,
        play: bool,
        restart_paused: bool,
        media_restart: bool,
        retarget_chapter_sleep: bool,
    }

    enum BookSource {
        Picker,
        /// The private copy of a book another app opened with this one.
        Shared(Result<std::path::PathBuf, String>),
    }

    #[derive(Clone, Copy)]
    /// What a notice above the library is about.
    enum LibraryNotice {
        Epub,
        Backup,
        Restored,
        Open,
        Remove,
        Recovered,
    }

    /// One plain sentence for the reader. The log keeps the original.
    fn import_problem(error: &str) -> String {
        log::warn!("Library: {error}");
        match reader_library::Problem::of(error) {
            // The document picker's own messages are already plain.
            reader_library::Problem::Other if error.starts_with("Android ") || error.starts_with("The selected ") => error.chars().take(200).collect(),
            problem => problem.message().into(),
        }
    }

    const FOOTER_SPEEDS: [(u32, &str); 6] = [(200, "2×"), (150, "1.5×"),
        (125, "1.25×"), (100, "1×"), (75, "0.75×"), (50, "0.5×")];

    struct FollowLine {
        sentence: (usize, usize),
        start: usize,
        word: Option<usize>,
        /// The sentence before had word times, so this one will too.
        timed: bool,
    }
    struct Reader {
        book: Option<Arc<Book>>,
        speech_index: Option<reader_epub::speech_cursor::SpeechIndex>,
        search_input: Entity<InputState>,
        _search_subscription: Subscription,
        _settings_back_subscription: Subscription,
        search_index: Option<Arc<SearchIndex>>,
        page_indicator: crate::page_indicator::PageIndicator,
        search_open: bool,
        search_result_focus: Vec<gpui::FocusHandle>,
        search_results: Vec<reader_search::Match>,
        search_total: usize,
        search_offset: usize,
        search_completed_query: String,
        search_pending: bool,
        search_done: bool,
        search_epoch: crate::load_epoch::LoadEpoch,
        // Keep the current pager in the accessibility tree, disabled, while
        // a requested page loads; focus can then transfer to its successor.
        search_pager_pending: Option<(u64, usize, usize, usize)>,
        search_cancel: Arc<AtomicBool>,
        search_scroll: gpui::ScrollHandle,
        compact_tools_open: bool,
        settings_chapter_page: usize,
        /// Where a jump started, offered as a way back for a short while.
        jump_origin: Option<(Arc<Book>, usize, usize)>,
        jump_revision: u64,
        settings_scroll: gpui::ScrollHandle,
        settings_section: SettingsSection,
        settings_button_focus: gpui::FocusHandle,
        settings_close_focus: gpui::FocusHandle,
        settings_sleep_focus: gpui::FocusHandle,
        sleep_display_generation: u64,
        sleep_display_snapshot: Option<audio::SleepDisplaySnapshot>,
        sleep_timer_notice: Option<String>,
        timeline_details_open: bool,
        timeline_scroll: gpui::ScrollHandle,
        timeline_details_focus: gpui::FocusHandle,
        timeline_stats_focus: gpui::FocusHandle,
        notices_scroll: gpui::ScrollHandle,
        /// The note shown above the player, by its index in the book's notes.
        open_note: Option<(std::sync::Weak<Book>, usize)>,
        note_scroll: gpui::ScrollHandle,
        finish_estimate_generation: u64,
        finish_estimate: Option<FinishEstimate>,
        #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        pending_play: Option<Arc<AtomicBool>>,
        timeline_drag: Option<TimelineDrag>,
        timeline_hover: Option<(u64, usize)>,
        _timeline_window_subscription: Subscription,
        search_button_focus: gpui::FocusHandle,
        search_opened_by_keyboard: bool,
        /// Last manual scroll while nothing is playing, until the position settles.
        silent_scroll: Option<Instant>,
        transport_focus: gpui::FocusHandle,
        chapter: usize,
        chapter_control_book: Option<std::sync::Weak<Book>>,
        chapter_control_chapter: usize,
        chapter_control_revision: u64,
        chapter_timeline_revision: u64,
        presented_chapter_handoff: Option<usize>,
        status: String,
        playback_recovery: Option<PlaybackRecovery>,
        playback_recovery_revision: u64,
        progress_save_errors: HashMap<String, String>,
        sleep_warning: Option<&'static str>,
        sleep_warning_dismissed: bool,
        loading: bool,
        load_epoch: crate::load_epoch::LoadEpoch,
        library_notice: Option<(u64, LibraryNotice, String)>,
        playing: bool,
        audio_waiting: bool,
        paused: bool,
        playback_command: crate::playback_command::PlaybackCommand,
        /// Asks for a clock sample now, while a pause has slowed them down.
        playback_wake: Option<async_channel::Sender<Instant>>,
        active_job: Arc<AtomicU64>,
        precise_word_timing: bool,
        alive: Arc<AtomicBool>,
        timeline: audio::Timeline,
        playback_voice_loading: Option<reader_tts::LoadStage>,
        startup_buffer: Option<crate::playback_status::StartupBuffer>,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        preload_voice_loading: Option<reader_tts::LoadStage>,
        queue_view: crate::queue_state::QueueState,
        #[cfg(narrator_fast_cached_start)]
        retiring_preparing: Option<(usize, usize)>,
        alignment_history: crate::queue_state::AlignmentHistory,
        output_ahead: std::collections::BTreeSet<(usize, usize)>,
        output_ready: std::collections::BTreeSet<(usize, usize)>,
        played_sentences: Arc<std::collections::BTreeSet<(usize, usize)>>,
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        retained_sentences: std::collections::BTreeSet<(usize, usize)>,
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        retained_aligned: std::collections::BTreeSet<(usize, usize)>,
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        retained_untimed: std::collections::BTreeSet<(usize, usize)>,
        cached_durations: crate::pace_estimate::CachedDurations,
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        retained_inventory_scope: RetainedInventoryScope,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        chapter_preload: Option<audio::chapter_preload_worker::Handle>,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        pending_preload: Option<PendingPreload>,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        chapter_preload_error: Option<&'static str>,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        chapter_preload_status: Option<(usize, Option<usize>, usize, bool, bool, bool)>,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        chapter_preload_waiting: Vec<std::ops::Range<usize>>,
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        chapter_preload_unavailable: std::collections::BTreeSet<usize>,
        saved_sentences: std::collections::BTreeSet<(usize, usize)>,
        saved_aligned: std::collections::BTreeSet<(usize, usize)>,
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        saved_speech: Option<(std::sync::Weak<Book>, audio::SavedSpeech)>,
        estimated_sentence_ms: Option<u64>,
        chapter_clock: crate::pace_estimate::ChapterClock,
        finished_at: Option<(Arc<AtomicBool>, usize, usize)>,
        active_word: Option<Range<usize>>,
        active_timing_source: Option<crate::highlight_transition::TimingSource>,
        previous_timing_source: Option<crate::highlight_transition::TimingSource>,
        spoken_progress: crate::spoken_progress::SpokenProgress,
        previous_word: Option<Range<usize>>,
        previous_until: Option<Instant>,
        active_until: Option<Instant>,
        highlight_fade_duration: Option<Duration>,
        highlight_revision: u64,
        // Changes whenever rows are replaced, cancelling an in-flight tap.
        #[cfg(feature = "reader-sentence-tap")]
        tap_rows_revision: u64,
        highlight_motion: bool,
        reading_text_size: u32,
        system_font_scale: f32,
        reading_theme: crate::reader_theme::Theme,
        imported_appearance: Option<reader_library::web_appearance::WebAppearance>,
        imported_follow: Option<reader_library::web_appearance::WebFollow>,
        imported_playback: Option<reader_library::web_appearance::WebPlayback>,
        imported_voice: Option<reader_library::web_appearance::WebVoice>,
        imported_appearance_loaded: bool,
        voice: audio::Voice,
        generation_speed: u32,
        playback_speed: u32,
        playback_sample_speed: Arc<AtomicU32>,
        speed_changing: bool,
        speed_selector_open: bool,
        speed_scroll: gpui::ScrollHandle,
        speed_button_focus: gpui::FocusHandle,
        speed_choice_focus: [gpui::FocusHandle; FOOTER_SPEEDS.len()],
        playback_volume: u32,
        volume_requests: crate::volume_requests::VolumeRequests,
        volume_drag: Option<u32>,
        last_audible_volume: u32,
        library: Arc<Library>,
        entries: Vec<BookEntry>,
        recent_preview: Option<(String, ProgressPreview)>,
        preview_epoch: crate::load_epoch::LoadEpoch,
        card_previews: HashMap<String, ProgressPreview>,
        card_preview_epoch: crate::load_epoch::LoadEpoch,
        recent_cover: Option<(String, Arc<Image>)>,
        cover_attempt: Option<String>,
        cover_epoch: crate::load_epoch::LoadEpoch,
        cover_busy: Arc<AtomicBool>,
        library_covers: HashMap<String, Arc<Image>>,
        library_cover_epoch: crate::load_epoch::LoadEpoch,
        library_cover_ids: Vec<String>,
        library_cover_alive: Option<Arc<AtomicBool>>,
        library_list: ListState,
        library_columns: usize,
        remove_pending: Option<String>,
        removing: bool,
        book_key: Option<String>,
        sentence_index: usize,
        save_order: Arc<(Mutex<()>, Mutex<HashMap<String, u64>>)>,
        last_progress_save: Instant,
        blocks: Rc<Vec<ReadingBlock>>,
        sentence_rows: Vec<Option<usize>>,
        sentence_offsets: Vec<usize>,
        #[cfg(feature = "reader-background-images")]
        image_generation: u64,
        #[cfg(feature = "reader-background-images")]
        image_work: Arc<Mutex<crate::image_work::LatestWork<Option<ImageJob>>>>,
        list_state: ListState,
        background_playback: bool,
        media_lineage: crate::media_commands::Lineage,
        follow_enabled: bool,
        follow_reading: bool,
        follow_manual_suspension: crate::reading_follow::ManualSuspension,
        follow_position: crate::reading_follow::FollowPosition,
        follow_line: Option<FollowLine>,
        follow_scroll: crate::follow_scroll::FollowScroll,
        app_update: Option<crate::app_update::AppUpdate>,
        backing_up: bool,
        /// The result of the last backup, shown under its button.
        backup_status: Option<String>,
        open_notice: Option<usize>,
        theme_follows_system: bool,
        open_picture: Option<(Arc<Image>, gpui::SharedString)>,
        sentence_reveal: crate::sentence_reveal::SentenceReveal,
        reading_fallbacks: Option<gpui::FontFallbacks>,
        reading_font: &'static str,
        interface_font: &'static str,
        installing: bool,
        installing_bundled_sky: bool,
        bundled_sky_setup: BundledSkySetup,
        install_cancelling: bool,
        install_revision: u64,
        leokani_consent: Option<u64>,
        leokani_consent_revision: u64,
        install_status: String,
        word_timing_installed: Option<bool>,
        /// Phonon, Leokani and Sky, known once settings have opened.
        missing_downloads: [bool; 3],
        /// Chosen before its files were here; selected once they are.
        voice_after_install: Option<audio::Voice>,
        timing_installed_during: Option<Arc<AtomicBool>>,
        install_percent: Option<u8>,
        #[cfg(feature = "benchmark")]
        benchmark_rendered_sha: Option<String>,
    }
    #[cfg(feature = "reader-sentence-tap")]
    fn tappable_text(
        id: usize,
        text: StyledText,
        ranges: Rc<Vec<(Range<usize>, crate::reading_layout::Tap)>>,
        reader: gpui::WeakEntity<Reader>,
        book: Arc<Book>,
        chapter: usize,
    ) -> gpui::InteractiveText {
        let clickable = ranges.iter().map(|(range, _)| range.clone()).collect();
        gpui::InteractiveText::new(gpui::ElementId::named_usize("sentence-tap", id), text)
            .guard_reader_touch()
            .on_click(clickable, move |index, _, cx| {
                let Some((_, tap)) = ranges.get(index) else { return };
                let _ = reader.update(cx, |this, cx| {
                    if this.search_open || this.compact_tools_open || this.speed_selector_open || this.chapter != chapter || !this.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, &book)) {
                        return;
                    }
                    let sentence = match tap {
                        crate::reading_layout::Tap::Note(note) => return this.follow_note(&book, *note, cx),
                        crate::reading_layout::Tap::Sentence(sentence) => sentence,
                    };
                    // A line of an inline contents page opens its chapter.
                    if let Some(target) = book.navigation.link(chapter, *sentence) {
                        this.cancel_loading();
                        this.go_to(target, cx);
                        return;
                    }
                    // Speech would start at whatever follows the note instead.
                    if book.chapters[chapter].sentences[*sentence].is_silent() { return; }
                    this.cancel_loading();
                    // The tapped text is already visible. Revealing an oversized
                    // row can otherwise move the user's target unexpectedly.
                    this.seek_and_play(chapter, *sentence, false, cx);
                });
            })
    }
    impl Reader {
        fn set_timeline_drag(&mut self, drag: Option<TimelineDrag>) {
            let changed = self.timeline_drag.is_some() != drag.is_some();
            self.timeline_drag = drag;
            self.timeline_hover = None;
            if changed {
                // Android's frame-aligned touch delivery can extrapolate past
                // a finger. Keep it for scrolling and bypass it while seeking.
                set_timeline_input_unbuffered(self.timeline_drag.is_some());
            }
        }

        fn chapter_prefix_ms(&self, chapter: usize, sentence: usize) -> Option<u64> {
            let counts = self.speech_index.as_ref()?.counts(chapter, sentence)?;
            let start = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(self.book.as_ref()?.chapters.get(chapter)?));
            let known = self.chapter_durations(chapter, start..sentence);
            let pace = self.remaining_pace(chapter, start..sentence, counts.chapter_before, known, false);
            known.estimated_ms(counts.chapter_before, pace, self.playback_speed)
        }

        fn chapter_durations(&self, chapter: usize, sentences: Range<usize>) -> crate::pace_estimate::KnownDurations {
            let Some(index) = &self.speech_index else {
                return self.cached_durations.in_range(chapter, sentences);
            };
            let text_bytes = |chapter, sentence: usize| {
                index.text_bytes(chapter, sentence..sentence.saturating_add(1)).unwrap_or(0)
            };
            let rate = self.cached_durations.text_rate_near(chapter, sentences.start, text_bytes);
            self.cached_durations.in_range_with_text(chapter, sentences, |sentence| text_bytes(chapter, sentence))
                .with_current_text_rate(rate)
        }

        fn remaining_pace(&self, chapter: usize, range: Range<usize>, count: usize,
            known: crate::pace_estimate::KnownDurations, include_later: bool) -> Option<u64> {
            self.speech_index.as_ref().and_then(|index| {
                let mut bytes = index.text_bytes(chapter, range)?;
                if include_later { bytes = bytes.saturating_add(index.later_linear_text_bytes(chapter)?); }
                known.text_pace_ms(count, bytes)
            }).or(self.estimated_sentence_ms)
        }

        fn book_durations(&self, chapter: usize, current: crate::pace_estimate::KnownDurations)
            -> crate::pace_estimate::KnownDurations {
            let Some(book) = &self.book else { return current; };
            self.cached_durations.with_later_chapters_with_text(chapter, current, |chapter, sentence| {
                book.chapters.get(chapter).filter(|chapter| chapter.linear
                    && reader_epub::speech_cursor::is_spoken_sentence(chapter, sentence))
                    .map(|entry| entry.sentences[sentence].text.len())
            })
        }

        fn finish_estimate_key(&self) -> Option<crate::pace_estimate::FinishKey> {
            if !self.timeline_details_open || !self.playing || self.paused { return None; }
            let book = self.book.as_ref()?;
            let total = book.chapters.get(self.chapter)?.sentences.len();
            if total == 0 { return None; }
            let current = self.sentence_index.min(total - 1);
            let completed = self.finished_at.as_ref().is_some_and(|(session, chapter, sentence)|
                Arc::ptr_eq(session, &self.alive) && *chapter == self.chapter && *sentence == current);
            let speech = self.speech_index.as_ref()?.counts(self.chapter, current + usize::from(completed))?;
            let elapsed = (!completed).then(|| self.chapter_clock.elapsed_ms_at_speed(self.chapter, current, self.playback_speed)).flatten();
            let before = current + usize::from(completed);
            let start = total.saturating_sub(speech.chapter_total);
            let range = before.max(start)..total;
            let durations = self.chapter_durations(self.chapter, range.clone());
            let durations = self.book_durations(self.chapter, durations);
            if durations.has_minimum() { return None; }
            let pace = self.remaining_pace(self.chapter, range, speech.book_remaining, durations, true);
            let remaining = durations.remaining_at_elapsed_ms(speech.book_remaining, pace, self.playback_speed, elapsed)?;
            (remaining > 0).then_some((self.chapter, current, self.playback_speed, pace, remaining))
        }

        fn toggle_timeline_details(&mut self, cx: &mut Context<Self>) {
            if self.leokani_consent.is_some() { return; }
            self.timeline_details_open = !self.timeline_details_open;
            if self.timeline_details_open { self.timeline_scroll.set_offset(gpui::point(px(0.), px(0.))); }
            self.finish_estimate_generation = self.finish_estimate_generation.wrapping_add(1);
            self.finish_estimate = None;
            let generation = self.finish_estimate_generation;
            cx.notify();
            if !self.timeline_details_open { return; }
            cx.spawn(async move |this, cx| {
                let mut last: Option<(Arc<AtomicBool>, crate::pace_estimate::FinishKey, Instant)> = None;
                loop {
                    let request = this.update(cx, |this, cx| {
                        if !this.timeline_details_open || this.finish_estimate_generation != generation { return None; }
                        let key = this.finish_estimate_key();
                        if key.is_none() && this.finish_estimate.take().is_some() { cx.notify(); }
                        Some(key.map(|key| (this.alive.clone(), key)))
                    }).ok().flatten();
                    let Some(request) = request else { break; };
                    if request.is_none() { last = None; }
                    if let Some((session, key)) = request.filter(|(session, key)|
                        !last.as_ref().is_some_and(|(old_session, old_key, at)|
                            Arc::ptr_eq(old_session, session) && crate::pace_estimate::compatible_finish_keys(*old_key, *key)
                                && at.elapsed() < Duration::from_secs(5))) {
                        let text = cx.background_executor().spawn(async move {
                            crate::reading_settings::estimated_finish_time(key.4)
                        }).await;
                        last = Some((session.clone(), key, Instant::now()));
                        let _ = this.update(cx, |this, cx| {
                            if this.finish_estimate_generation != generation || !Arc::ptr_eq(&session, &this.alive)
                                || !this.finish_estimate_key().is_some_and(|current| crate::pace_estimate::compatible_finish_keys(current, key)) { return; }
                            this.finish_estimate = text.map(|text| FinishEstimate { session, key, text });
                            cx.notify();
                        });
                    }
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                }
            }).detach();
        }

        fn chapter_track(&self) -> (Vec<crate::timeline_runs::Run>, Option<crate::timeline_runs::State>) {
            let Some(total) = self.book.as_ref().and_then(|book| book.chapters.get(self.chapter))
                .map(|chapter| chapter.sentences.len()).filter(|total| *total > 0) else { return (Vec::new(), None); };
            let chapter = self.chapter;
            let hidden_title = self.book.as_ref().is_some_and(|book|
                reader_epub::speech_cursor::first_title_is_duplicate(&book.chapters[chapter]));
            let current = self.sentence_index.max(usize::from(hidden_title)).min(total - 1);
            let completed = self.finished_at.as_ref().is_some_and(|(session, c, s)|
                Arc::ptr_eq(session, &self.alive) && *c == chapter && *s == current);
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let preload_active = !self.playing && self.chapter_preload.as_ref().is_some_and(|handle| handle.running());
            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let preload_active = false;
            let empty = std::collections::BTreeSet::new();
            let empty_queue = crate::queue_state::QueueState::default();
            let (queue, ahead, fully_submitted) = if self.playing {
                (&self.queue_view, &self.output_ahead, &self.output_ready)
            } else { (&empty_queue, &empty, &empty) };
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let retained = if self.playing || preload_active { &self.retained_sentences } else { &empty };
            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let retained = &empty;
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let aligned_retained = if self.playing || preload_active { &self.retained_aligned } else { &empty };
            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let aligned_retained = &empty;
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let checking_retained = self.playing && !self.retained_inventory_scope.covers(chapter);
            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let checking_retained = false;
            let mut waiting: Vec<_> = self.queue_view.waiting.filter(|w| self.playing && !checking_retained && w.chapter == chapter)
                .map(|w| w.start..w.end).into_iter().collect();
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if preload_active { waiting.clone_from(&self.chapter_preload_waiting); }
            let preparing = self.queue_view.preparing.filter(|p| self.playing && p.key.0 == chapter).map(|p| p.key.1);
            #[cfg(narrator_fast_cached_start)]
            let preparing = preparing.or_else(|| self.retiring_preparing.filter(|(c, _)| self.playing && *c == chapter).map(|(_, s)| s));
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let preparing = preparing.or_else(|| preload_active.then(|| self.chapter_preload_status.and_then(|(_, p, _, _, _, _)| p)).flatten());
            let empty_unavailable = std::collections::BTreeSet::new();
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let unavailable = if preload_active { &self.chapter_preload_unavailable } else { &empty_unavailable };
            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let unavailable = &empty_unavailable;
            let before = current + usize::from(completed);
            let oversized = if preload_active { self.cached_durations.cache_limit_locations(chapter).collect() }
                else { std::collections::BTreeSet::new() };
            let prepared_history = if checking_retained { Vec::new() }
                else { self.alignment_history.prepared_ranges(chapter, before, total) };
            let input = crate::timeline_runs::Input {
                chapter, total, before, current, aligned_retained, retained,
                saved: if self.playing || preload_active { &self.saved_sentences } else { &empty },
                queue, ahead, fully_submitted,
                preparing, unavailable, oversized: &oversized, checking_retained, waiting: &waiting, prepared_history: &prepared_history,
            };
            let previewing_current = self.timeline_drag.as_ref().is_some_and(|drag| drag.sentence == current)
                || self.timeline_hover.is_some_and(|(_, sentence)| sentence == current);
            let audio_state = previewing_current.then(|| input.audio_state_at(current));
            (crate::timeline_runs::runs(&input), audio_state)
        }
        fn new(library: Arc<Library>, window: &mut Window, cx: &mut Context<Self>) -> Self {
            let reading_fallbacks = arabic_reading_fallback(cx);
            let reading_font = reading_font(cx);
            let interface_font = interface_font(cx);
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search in book..."));
            let subscription =
                cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
                    InputEvent::Focus => gpui_mobile::show_keyboard(),
                    InputEvent::Blur => gpui_mobile::hide_keyboard(),
                    InputEvent::Change => {
                        this.schedule_search(Duration::from_millis(300), cx);
                    }
                    InputEvent::PressEnter { shift: false, .. } => {
                        this.search(cx);
                        window.blur(cx);
                        gpui_mobile::hide_keyboard();
                    }
                    _ => cx.notify(),
                });
            // Do not make the first GPUI frame wait for library storage I/O.
            let startup_library = library.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move {
                    let entries = startup_library.books();
                    let preferences = startup_library.web_preferences().ok().flatten();
                    let appearance = preferences.as_ref().and_then(reader_library::web_appearance::from_preferences);
                    let follow = preferences.as_ref().and_then(reader_library::web_appearance::follow_from_preferences);
                    let playback = preferences.as_ref().and_then(reader_library::web_appearance::playback_from_preferences);
                    let voice = preferences.as_ref().and_then(reader_library::web_appearance::voice_from_preferences);
                    (entries, appearance, follow, playback, voice)
                }).await;
                let _ = this.update(cx, |this, cx| {
                    let (result, appearance, follow, playback, voice) = result;
                    if let Some(recovery) = this.library.recovery() {
                        log::warn!("Library index recovered: {recovery:?}");
                        this.library_notice = Some((0, LibraryNotice::Recovered, recovery.message()));
                    }
                    // An import that finished while startup was reading wins.
                    if !this.imported_appearance_loaded {
                        this.imported_appearance = appearance;
                        this.imported_follow = follow;
                        this.imported_playback = playback;
                        this.imported_voice = voice;
                    }
                    // Epoch zero belongs only to this startup request. A picker,
                    // library refresh, or book load supersedes it.
                    if !this.load_epoch.is_current(0) || this.book.is_some() {
                        cx.notify();
                        return;
                    }
                    match result {
                        Ok(entries) => {
                            this.entries = entries;
                            if this.status == "Loading library…" {
                                this.status = if this.entries.is_empty() {
                                    "Choose an EPUB to start reading."
                                } else {
                                    "Choose a book or add an EPUB."
                                }.into();
                            }
                        }
                        Err(error) => this.status = format!("Could not load library: {error}"),
                    }
                    this.refresh_recent_preview(cx);
                    cx.notify();
                });
            }).detach();
            let list_state = ListState::new(0, ListAlignment::Top, px(500.));
            let weak = cx.weak_entity();
            list_state.set_scroll_handler(move |_, _, app| {
                let _ = weak.update(app, |reader, cx| {
                    let cancelled_reveal = reader.sentence_reveal.cancel();
                    if reader.follow_reading || cancelled_reveal {
                        reader.suspend_follow_for_manual_scroll();
                        cx.notify();
                    } else if reader.follow_enabled && reader.playing {
                        reader.follow_manual_suspension.suspend(true);
                    }
                    reader.note_silent_scroll(cx);
                });
            });
            #[cfg(feature = "benchmark")]
            Self::start_benchmark_poll(cx);
            #[cfg(feature = "reader-ime-viewport")]
            Self::start_ime_viewport_updates(cx);
            Self::start_media_command_updates(cx);
            Self::start_shared_book_updates(cx);
            Self::watch_app_update(false, cx);
            let follow_enabled = crate::reading_settings::follow_reading();
            let timeline_window_subscription = cx.observe_window_activation(window, |reader, window, cx| {
                if !window.is_window_active() && (reader.timeline_drag.is_some() || reader.timeline_hover.is_some()) {
                    // A system overlay can take focus before a touch cancel
                    // arrives. A later release must never commit that seek.
                    reader.set_timeline_drag(None);
                    cx.notify();
                }
            });
            let settings_reader = cx.weak_entity();
            let settings_back_subscription = cx.intercept_keystrokes(move |event, window, app| {
                let closed = settings_reader.update(app, |reader, cx| {
                    if event.keystroke.key != "escape" {
                        use crate::keyboard_shortcuts::{resolve, step_speed, Shortcut};
                        let modifiers = event.keystroke.modifiers;
                        let active = reader.book.is_some() && !reader.search_open
                            && !reader.compact_tools_open && !reader.speed_selector_open
                            && reader.leokani_consent.is_none()
                            && !reader.loading && !reader.installing && !reader.removing;
                        let control_focused = window.focused(cx).is_some();
                        let modified = modifiers.control || modifiers.alt || modifiers.platform || modifiers.function;
                        if reader.search_open && !modified && event.keystroke.key == "tab" {
                            if modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                            if let Some(index) = reader.search_result_focus.iter().position(|focus| focus.is_focused(window)) {
                                reader.search_scroll.scroll_to_item(index);
                                cx.notify();
                            }
                            return true;
                        }
                        if reader.compact_tools_open && !modified && event.keystroke.key == "tab" {
                            if modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                            return true;
                        }
                        if reader.speed_selector_open && !modified && event.keystroke.key == "tab" {
                            reader.focus_next_speed_choice(modifiers.shift, window, cx);
                            return true;
                        }
                        if reader.timeline_details_open && !modified && !modifiers.shift
                            && reader.timeline_stats_focus.is_focused(window) {
                            let forward = match event.keystroke.key.as_str() {
                                "down" | "pagedown" => Some(true),
                                "up" | "pageup" => Some(false),
                                _ => None,
                            };
                            if let Some(forward) = forward {
                                reader.scroll_timeline_accessibly(forward, cx);
                                return true;
                            }
                        }
                        if active && !control_focused && !modified && event.keystroke.key == "tab" {
                            // Enter the same tab order as a reader with a focused control.
                            if modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                            return window.focused(cx).is_some();
                        }
                        let Some(shortcut) = resolve(&event.keystroke.key, modifiers.shift, modified, active, control_focused)
                        else { return false; };
                        match shortcut {
                            Shortcut::TogglePlayback => reader.toggle_play(cx),
                            Shortcut::SkipBack => reader.skip_approximately_fifteen_seconds(false, cx),
                            Shortcut::SkipForward => reader.skip_approximately_fifteen_seconds(true, cx),
                            Shortcut::PreviousSentence => reader.select_adjacent_sentence(false, cx),
                            Shortcut::NextSentence => reader.select_adjacent_sentence(true, cx),
                            Shortcut::Slower => if let Some(speed) = step_speed(reader.playback_speed, false) { reader.set_playback_speed(speed, cx); },
                            Shortcut::Faster => if let Some(speed) = step_speed(reader.playback_speed, true) { reader.set_playback_speed(speed, cx); },
                            Shortcut::ToggleMute => reader.toggle_mute(cx),
                            Shortcut::CycleTheme => reader.set_reading_theme(reader.reading_theme.next(), cx),
                        }
                        true
                    } else if reader.timeline_drag.is_some() && !event.keystroke.modifiers.modified() {
                        reader.set_timeline_drag(None);
                        cx.notify();
                        true
                    } else if reader.leokani_consent.is_some() {
                        reader.leokani_consent = None;
                        if reader.compact_tools_open { window.focus(&reader.settings_close_focus, cx); }
                        cx.notify();
                        true
                    } else if reader.speed_selector_open {
                        reader.speed_selector_open = false;
                        window.focus(&reader.speed_button_focus, cx);
                        cx.notify();
                        true
                    } else if reader.open_picture.take().is_some() {
                        cx.notify();
                        true
                    } else if reader.compact_tools_open && reader.settings_section == SettingsSection::Notices {
                        reader.select_settings_section(SettingsSection::About, cx);
                        true
                    } else if reader.compact_tools_open {
                        // Back also arrives as Escape. Only a keyboard user has a focused control to return to.
                        let keyboard = window.focused(cx).is_some();
                        reader.toggle_settings(cx);
                        if keyboard { window.focus(&reader.settings_button_focus, cx); }
                        true
                    } else if reader.search_open {
                        reader.close_search(window, cx);
                        if reader.search_opened_by_keyboard { window.focus(&reader.search_button_focus, cx); }
                        true
                    } else if reader.shown_note().is_some() && !event.keystroke.modifiers.modified() {
                        reader.open_note = None;
                        cx.notify();
                        true
                    } else if reader.timeline_details_open && !event.keystroke.modifiers.modified()
                        && (reader.timeline_details_focus.is_focused(window)
                            || reader.timeline_stats_focus.contains_focused(window, cx)) {
                        reader.toggle_timeline_details(cx);
                        window.focus(&reader.timeline_details_focus, cx);
                        true
                    } else if reader.remove_pending.is_some() && !reader.removing {
                        reader.remove_pending = None;
                        reader.invalidate_library_layout();
                        cx.notify();
                        true
                    } else if reader.book.is_some() && (!reader.playing || reader.paused) && !event.keystroke.modifiers.modified() {
                        reader.show_library(cx);
                        true
                    } else if !event.keystroke.modifiers.modified() {
                        // Speech keeps playing in the background.
                        leave_reader();
                        true
                    } else {
                        false
                    }
                }).unwrap_or(false);
                if closed { app.stop_propagation(); }
            });
            let playback_speed = audio::playback_speed();
            Self {
                book: None,
                speech_index: None,
                reading_fallbacks,
                reading_font,
                interface_font,
                search_input: input,
                _search_subscription: subscription,
                _settings_back_subscription: settings_back_subscription,
                search_index: None,
                page_indicator: Default::default(),
                search_open: false,
                search_result_focus: Vec::new(),
                settings_scroll: gpui::ScrollHandle::new(),
                settings_section: SettingsSection::Reading,
                settings_button_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                settings_close_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                settings_sleep_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                search_results: Vec::new(),
                search_total: 0,
                search_offset: 0,
                search_completed_query: String::new(),
                search_pending: false,
                search_done: false,
                search_epoch: crate::load_epoch::LoadEpoch::default(),
                search_pager_pending: None,
                search_cancel: Arc::new(AtomicBool::new(false)),
                search_scroll: gpui::ScrollHandle::new(),
                compact_tools_open: false,
                settings_chapter_page: 0,
                jump_origin: None,
                jump_revision: 0,
                sleep_display_generation: 0,
                sleep_display_snapshot: None,
                sleep_timer_notice: None,
                timeline_details_open: false,
                timeline_scroll: gpui::ScrollHandle::new(),
                timeline_details_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                timeline_stats_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                notices_scroll: gpui::ScrollHandle::new(),
                open_note: None,
                note_scroll: gpui::ScrollHandle::new(),
                finish_estimate_generation: 0,
                finish_estimate: None,
                #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                pending_play: None,
                timeline_drag: None,
                timeline_hover: None,
                _timeline_window_subscription: timeline_window_subscription,
                search_button_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                search_opened_by_keyboard: false,
                silent_scroll: None,
                transport_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                chapter: 0,
                chapter_control_book: None,
                chapter_control_chapter: 0,
                chapter_control_revision: 0,
                chapter_timeline_revision: 0,
                presented_chapter_handoff: None,
                playback_recovery: None,
                playback_recovery_revision: 0,
                status: "Loading library…".into(),
                progress_save_errors: HashMap::new(),
                sleep_warning: None,
                sleep_warning_dismissed: false,
                loading: false,
                load_epoch: crate::load_epoch::LoadEpoch::default(),
                library_notice: None,
                playing: false,
                audio_waiting: false,
                paused: false,
                playback_command: crate::playback_command::PlaybackCommand::default(),
                playback_wake: None,
                active_job: Arc::new(AtomicU64::new(0)),
                precise_word_timing: crate::reading_settings::precise_word_timing(),
                alive: Arc::new(AtomicBool::new(false)),
                timeline: Arc::new(Mutex::new(audio::TimelineState::default())),
                playback_voice_loading: None,
                startup_buffer: None,
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                preload_voice_loading: None,
                queue_view: crate::queue_state::QueueState::default(),
                #[cfg(narrator_fast_cached_start)]
                retiring_preparing: None,
                alignment_history: crate::queue_state::AlignmentHistory::default(),
                output_ahead: std::collections::BTreeSet::new(),
                output_ready: std::collections::BTreeSet::new(),
                played_sentences: Arc::new(std::collections::BTreeSet::new()),
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                retained_sentences: std::collections::BTreeSet::new(),
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                retained_aligned: std::collections::BTreeSet::new(),
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                retained_untimed: std::collections::BTreeSet::new(),
                cached_durations: crate::pace_estimate::CachedDurations::default(),
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                retained_inventory_scope: RetainedInventoryScope::Unknown,
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                chapter_preload: None,
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                pending_preload: None,
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                chapter_preload_error: None,
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                chapter_preload_status: None,
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                chapter_preload_waiting: Vec::new(),
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                chapter_preload_unavailable: std::collections::BTreeSet::new(),
                saved_sentences: std::collections::BTreeSet::new(),
                saved_aligned: std::collections::BTreeSet::new(),
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                saved_speech: None,
                estimated_sentence_ms: None,
                chapter_clock: crate::pace_estimate::ChapterClock::default(),
                finished_at: None,
                active_word: None,
                active_timing_source: None,
                previous_timing_source: None,
                spoken_progress: crate::spoken_progress::SpokenProgress::default(),
                previous_word: None,
                previous_until: None,
                active_until: None,
                highlight_fade_duration: None,
                highlight_revision: 0,
                #[cfg(feature = "reader-sentence-tap")]
                tap_rows_revision: 0,
                highlight_motion: false,
                reading_text_size: crate::reading_settings::text_size(),
                system_font_scale: gpui_mobile::android::jni::system_font_scale(),
                reading_theme: crate::reading_settings::theme(),
                imported_appearance: None,
                imported_follow: None,
                imported_playback: None,
                imported_voice: None,
                imported_appearance_loaded: false,
                voice: audio::voice_preference(),
                generation_speed: crate::reading_settings::generation_speed(),
                playback_speed,
                playback_sample_speed: Arc::new(AtomicU32::new(playback_speed)),
                speed_changing: false,
                speed_selector_open: false,
                speed_scroll: gpui::ScrollHandle::new(),
                speed_button_focus: cx.focus_handle().tab_index(0).tab_stop(true),
                speed_choice_focus: std::array::from_fn(|_| cx.focus_handle().tab_index(0).tab_stop(true)),
                playback_volume: audio::playback_volume(),
                volume_requests: crate::volume_requests::VolumeRequests::default(),
                volume_drag: None,
                last_audible_volume: audio::last_audible_volume(),
                library,
                entries: Vec::new(),
                recent_preview: None,
                preview_epoch: crate::load_epoch::LoadEpoch::default(),
                card_previews: HashMap::new(),
                card_preview_epoch: crate::load_epoch::LoadEpoch::default(),
                recent_cover: None,
                cover_attempt: None,
                cover_epoch: crate::load_epoch::LoadEpoch::default(),
                cover_busy: Arc::new(AtomicBool::new(false)),
                library_covers: HashMap::new(),
                library_cover_epoch: crate::load_epoch::LoadEpoch::default(),
                library_cover_ids: Vec::new(),
                library_cover_alive: None,
                library_list: ListState::new(2, ListAlignment::Top, px(500.)),
                library_columns: crate::library_grid::columns_at(0.),
                remove_pending: None,
                removing: false,
                book_key: None,
                sentence_index: 0,
                save_order: Arc::new((Mutex::new(()), Mutex::new(HashMap::new()))),
                last_progress_save: Instant::now(),
                blocks: Rc::new(Vec::new()),
                sentence_rows: Vec::new(),
                sentence_offsets: Vec::new(),
                #[cfg(feature = "reader-background-images")]
                image_generation: 0,
                #[cfg(feature = "reader-background-images")]
                image_work: Arc::new(Mutex::new(crate::image_work::LatestWork::default())),
                list_state,
                background_playback: crate::reading_settings::background_playback(),
                media_lineage: crate::media_commands::Lineage::default(),
                follow_enabled,
                follow_reading: follow_enabled,
                follow_manual_suspension: Default::default(),
                follow_position: crate::reading_settings::follow_position(),
                follow_line: None,
                follow_scroll: Default::default(),
                app_update: None,
                backing_up: false,
                backup_status: None,
                open_notice: None,
                theme_follows_system: crate::reading_settings::theme_follows_system(),
                open_picture: None,
                sentence_reveal: crate::sentence_reveal::SentenceReveal::default(),
                installing: false,
                installing_bundled_sky: false,
                bundled_sky_setup: BundledSkySetup::NotAttempted,
                install_cancelling: false,
                install_revision: 0,
                leokani_consent: None,
                leokani_consent_revision: 0,
                install_status: String::new(),
                word_timing_installed: None,
                missing_downloads: [false; 3],
                voice_after_install: None,
                timing_installed_during: None,
                install_percent: None,
                #[cfg(feature = "benchmark")]
                benchmark_rendered_sha: None,
            }
        }
        #[cfg(feature = "benchmark")]
        fn start_benchmark_poll(cx: &mut Context<Self>) {
            cx.spawn(async move |this, cx| {
                if let Err(error) = crate::benchmark::ready() {
                    log::error!("Benchmark bridge unavailable: {error}");
                    return;
                }
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                    if let Ok(Some(command)) = crate::benchmark::poll() {
                        if this
                            .update(cx, |reader, cx| reader.run_benchmark(command, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            })
            .detach();
        }
        /// The Android side does the work; this only shows how far it is.
        /// Look every second while the settings are open, and otherwise now
        /// and then for an update that waits for a tap.
        fn watch_app_update(while_settings_open: bool, cx: &mut Context<Self>) {
            cx.spawn(async move |this, cx| {
                loop {
                    let state = cx.background_executor().spawn(async { crate::reading_settings::app_update() }).await;
                    let watched = this.update(cx, |this, cx| {
                        if this.app_update != state { this.app_update = state; cx.notify(); }
                        !while_settings_open || this.compact_tools_open
                    });
                    if !watched.unwrap_or(false) { return; }
                    cx.background_executor().timer(Duration::from_secs(if while_settings_open { 1 } else { 300 })).await;
                }
            }).detach();
        }
        fn act_on_app_update(&mut self, cx: &mut Context<Self>) {
            let Some(update) = self.app_update.as_ref() else { return; };
            if update.busy() { return; }
            let result = if update.phase == crate::app_update::Phase::Ready {
                crate::reading_settings::install_app_update()
            } else {
                crate::reading_settings::check_for_app_update()
            };
            self.app_update_changed(result, cx);
        }
        fn toggle_automatic_app_updates(&mut self, cx: &mut Context<Self>) {
            let Some(update) = self.app_update.as_ref() else { return; };
            let result = crate::reading_settings::set_automatic_app_updates(!update.automatic);
            self.app_update_changed(result, cx);
        }
        fn app_update_changed(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
            if let Err(error) = result { log::warn!("app update: {error}"); }
            self.app_update = crate::reading_settings::app_update();
            cx.notify();
        }
        fn start_shared_book_updates(cx: &mut Context<Self>) {
            let books = audio::shared_book_receiver();
            cx.spawn(async move |this, cx| {
                while let Ok(mut book) = books.recv_async().await {
                    // Never open a book while its library entry is being deleted.
                    loop {
                        match this.update(cx, |reader, _| reader.removing) {
                            Ok(true) => cx.background_executor().timer(Duration::from_millis(100)).await,
                            Ok(false) => break,
                            Err(_) => return,
                        }
                    }
                    while let Ok(newer) = books.try_recv() {
                        if let Ok(path) = std::mem::replace(&mut book, newer) { let _ = std::fs::remove_file(path); }
                    }
                    if this.update(cx, |reader, cx| reader.open_from(BookSource::Shared(book), cx)).is_err() { return; }
                }
            }).detach();
        }
        fn start_media_command_updates(cx: &mut Context<Self>) {
            let commands = audio::media_command_receiver();
            cx.spawn(async move |this, cx| {
                let mut pending = std::collections::VecDeque::new();
                loop {
                    let (origin, generation, command) = match pending.pop_front() {
                        Some(request) => request,
                        None => match commands.recv_async().await { Ok(request) => request, Err(_) => break },
                    };
                    let mut burst = vec![command];
                    // Keep the original job alive while rapid media presses arrive.
                    cx.background_executor().timer(Duration::from_millis(150)).await;
                    while let Ok((next_origin, next_generation, next_command)) = commands.try_recv() {
                        if Arc::ptr_eq(&origin, &next_origin) && generation == next_generation && pending.is_empty() {
                            burst.push(next_command);
                        } else {
                            pending.push_back((next_origin, next_generation, next_command));
                        }
                    }
                    if this.update(cx, |reader, cx| {
                        if reader.media_lineage.accepts(&origin, &reader.alive, generation,
                            audio::media_command_generation()) {
                            let before = reader.alive.clone();
                            reader.navigate_media_burst(&burst, cx);
                            reader.media_lineage.advance(before, &reader.alive);
                        }
                    }).is_err() { break; }
                }
            }).detach();
        }
        fn navigate_media_burst(&mut self, commands: &[crate::media_commands::Command], cx: &mut Context<Self>) {
            let Some(book) = &self.book else { return; };
            let spoken_before = |chapter| self.speech_index.as_ref().and_then(|index| index.spoken_before(chapter));
            let selection = crate::media_commands::resolve(self.chapter, self.sentence_index, commands,
                audio::sleep_preset() == audio::SleepPreset::Chapter,
                |chapter, sentence, forward| reader_epub::speech_cursor::adjacent_reading_sentence(
                    book, chapter, sentence, forward),
                |index, sentence, forward| {
                    let chapter = book.chapters.get(index)?;
                    let hidden = usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter));
                    let span = crate::chapter_seek::TimelineSpan::spoken(chapter.sentences.len(), hidden, spoken_before(index));
                    crate::chapter_seek::approximate_skip_in_span(sentence, &span, forward)
                });
            let Some(selection) = selection else { return; };
            let restart_paused = self.playing && self.paused && !selection.force_play;
            self.select_sentence_with_policy(selection.chapter, selection.sentence, SentenceSelection {
                reveal: true, play: selection.force_play, restart_paused, media_restart: true,
                ..Default::default()
            }, cx);
        }
        #[cfg(feature = "reader-ime-viewport")]
        fn start_ime_viewport_updates(cx: &mut Context<Self>) {
            let changes = crate::ime_viewport_probe::changes();
            cx.spawn(async move |this, cx| {
                while changes.recv().await.is_ok() {
                    if this.update(cx, |this, cx| {
                        let dark = this.reading_theme == crate::reader_theme::Theme::Dark;
                        if this.theme_follows_system && dark != crate::ime_viewport_probe::system_dark() {
                            this.reading_theme = crate::reading_settings::theme();
                        }
                        cx.notify();
                    }).is_err() { break; }
                }
            }).detach();
        }
        #[cfg(feature = "benchmark")]
        fn run_benchmark(&mut self, command: serde_json::Value, cx: &mut Context<Self>) {
            use sha2::{Digest, Sha256};
            let Some(id) = command
                .get("run_id")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
            else {
                return;
            };
            let Some(path) = command
                .get("fixture_path")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
            else {
                return;
            };
            let Some(expected) = command
                .get("fixture_sha256")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
            else {
                return;
            };
            let voice = match command.get("model").and_then(|v| v.as_str()) {
                Some("phonon") => audio::Voice::Phonon,
                Some("leokani") => audio::Voice::Leokani,
                Some("paradee") => audio::Voice::Paradee,
                Some("mesm") => audio::Voice::Mesm(reader_tts::mesm::DEFAULT_SPEAKER),
                #[cfg(feature = "experimental-sky")]
                Some("sky") => audio::Voice::Sky,
                _ => return,
            };
            if self.loading || self.playing {
                return;
            }
            crate::benchmark::activate(id.clone());
            self.cancel_library_work();
            let load_epoch = self.load_epoch.begin();
            self.loading = true;
            self.status = "Running benchmark import…".into();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        crate::benchmark::emit("import_start", serde_json::json!({}));
                        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                        let actual = format!("{:x}", Sha256::digest(&bytes));
                        if actual != expected {
                            return Err("benchmark fixture hash mismatch".to_string());
                        }
                        let root = std::path::Path::new(&path)
                            .parent()
                            .ok_or("invalid fixture directory")?
                            .join(format!(".narrator-benchmark-{id}"));
                        let imported = (|| {
                            let library = Library::open(&root)?;
                            let (_, book) = library.import_with_book(&bytes, 0)?;
                            Ok::<_, String>(book)
                        })();
                        let _ = std::fs::remove_dir_all(&root);
                        let mut book = imported?;
                        if book
                            .chapters
                            .first()
                            .is_none_or(|chapter| chapter.sentences.is_empty())
                        {
                            return Err("benchmark fixture has no readable sentence".to_string());
                        }
                        crate::book_memory::release_chapter_markup(&mut book);
                        let speech_index = reader_epub::speech_cursor::SpeechIndex::with_text_sizes(&book);
                        Ok((book, speech_index, actual))
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if !this.load_epoch.is_current(load_epoch) { return; }
                    this.loading = false;
                    match result {
                        Ok((book, speech_index, actual)) => {
                            this.chapter = 0;
                            this.sentence_index = 0;
                            this.book_key = None;
                            this.played_sentences = Arc::new(std::collections::BTreeSet::new());
                            this.cover_epoch.cancel();
                            this.cover_attempt = None;
                            this.alignment_history.clear();
                            this.queue_view = crate::queue_state::QueueState::default();
                            this.speech_index = Some(speech_index);
                            this.book = Some(Arc::new(book));
                            this.index_book(cx);
                            this.voice = voice;
                            this.active_word = None;
                            this.active_timing_source = None;
                            this.previous_timing_source = None;
                            this.spoken_progress.clear();
                            this.previous_word = None;
                            this.previous_until = None;
                            this.rebuild_blocks(cx);
                            this.status.clear();
                            this.benchmark_rendered_sha = Some(actual);
                        }
                        Err(error) => {
                            this.status = format!("Benchmark import failed: {error}");
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        fn index_book(&mut self, cx: &mut Context<Self>) {
            self.chapter_clock = crate::pace_estimate::ChapterClock::default();
            self.cached_durations.clear();
            self.estimated_sentence_ms = None;
            self.search_epoch.cancel();
            self.search_pager_pending = None;
            self.search_cancel.store(false, Ordering::Relaxed);
            self.search_index = None;
            self.page_indicator = Default::default();
            self.search_results.clear();
            self.search_result_focus.clear();
            let Some(book) = self.book.clone() else {
                return;
            };
            let original = book.clone();
            cx.spawn(async move |this, cx| {
                let index = cx
                    .background_executor()
                    .spawn(async move { Arc::new(SearchIndex::new(&book)) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this
                        .book
                        .as_ref()
                        .is_some_and(|book| Arc::ptr_eq(book, &original))
                    {
                        this.search_index = Some(index);
                        if this.search_open { this.schedule_search(Duration::ZERO, cx); }
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        fn search(&mut self, cx: &mut Context<Self>) {
            self.schedule_search(Duration::ZERO, cx);
        }
        fn schedule_search(&mut self, delay: Duration, cx: &mut Context<Self>) {
            self.schedule_search_page(delay, 0, cx);
        }
        fn change_search_page(&mut self, offset: usize, epoch: u64, cx: &mut Context<Self>) {
            if self.search_epoch.is_current(epoch) && self.search_done && self.search_input.read(cx).value().trim() == self.search_completed_query {
                self.schedule_search_page(Duration::ZERO, offset, cx);
            }
        }
        fn schedule_search_page(&mut self, delay: Duration, offset: usize, cx: &mut Context<Self>) {
            // Page controls are only enabled for a completed result on this
            // immutable book and query; new searches always begin at zero.
            let query = self.search_input.read(cx).value().trim().to_string();
            let same_completed_query = self.search_done && query == self.search_completed_query;
            let known_total = (offset > 0 && same_completed_query).then_some(self.search_total);
            self.search_pager_pending = (same_completed_query && offset != self.search_offset && self.search_total > 50)
                .then_some((self.search_epoch.current(), self.search_total, self.search_offset, self.search_results.len()));
            let epoch = self.search_epoch.begin();
            let cancel = Arc::new(AtomicBool::new(true));
            std::mem::replace(&mut self.search_cancel, cancel.clone()).store(false, Ordering::Relaxed);
            self.search_results.clear();
            self.search_result_focus.clear();
            self.search_total = 0;
            self.search_offset = offset;
            self.search_scroll.set_offset(gpui::point(px(0.), px(0.)));
            self.search_completed_query.clear();
            self.search_done = false;
            self.search_pending = reader_search::is_searchable(&query);
            cx.notify();
            if !self.search_pending { return; }
            let Some(index) = self.search_index.clone() else {
                return;
            };
            let original = self.book.clone();
            let observed_query = query.clone();
            cx.spawn(async move |this, cx| {
                if !delay.is_zero() { cx.background_executor().timer(delay).await; }
                let current = this.update(cx, |this, _| this.search_epoch.is_current(epoch)
                    && this.book.as_ref().zip(original.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(a, b)))
                    .unwrap_or(false);
                if !current { return; }
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        if let Some(total) = known_total {
                            index.search_page_cancellable(&query, offset, 50, || cancel.load(Ordering::Relaxed))
                                .map(|matches| (matches, total))
                        } else {
                            index.search_page_with_total_cancellable(&query, offset, 50, || cancel.load(Ordering::Relaxed))
                        }
                    })
                    .await;
                let Some((matches, total)) = result else { return; };
                let _ = this.update(cx, |this, cx| {
                    if this.search_epoch.is_current(epoch) && this
                        .book
                        .as_ref()
                        .zip(original.as_ref())
                        .is_some_and(|(a, b)| Arc::ptr_eq(a, b))
                        && this.search_input.read(cx).value().trim() == observed_query
                    {
                        this.search_pending = false;
                        this.search_pager_pending = None;
                        this.search_done = true;
                        this.search_total = total;
                        this.search_result_focus = matches.iter()
                            .map(|_| cx.focus_handle().tab_index(0).tab_stop(true)).collect();
                        this.search_results = matches;
                        this.search_completed_query = observed_query;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            self.search_open = false;
            self.search_epoch.cancel();
            self.search_cancel.store(false, Ordering::Relaxed);
            self.search_pending = false;
            self.search_pager_pending = None;
            self.search_done = false;
            self.search_total = 0;
            self.search_results.clear();
            self.search_result_focus.clear();
            self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
            window.blur(cx);
            gpui_mobile::hide_keyboard();
            cx.notify();
        }
        fn clear_search_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            self.search_epoch.cancel();
            self.search_cancel.store(false, Ordering::Relaxed);
            self.search_pending = false;
            self.search_pager_pending = None;
            self.search_done = false;
            self.search_total = 0;
            self.search_results.clear();
            self.search_result_focus.clear();
            self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
            let focus = self.search_input.read(cx).focus_handle(cx);
            if focus.is_focused(window) { reopen_focused_keyboard(); }
            else { window.focus(&focus, cx); }
            cx.notify();
        }
        fn open_result(&mut self, result: reader_search::Match, epoch: u64, window: &mut Window, cx: &mut Context<Self>) {
            // Search results are asynchronous; only act while the indexed
            // sentence still belongs to the book currently being read.
            if !self.search_open || !self.search_done || self.search_pending || !self.search_epoch.is_current(epoch)
                || self.search_input.read(cx).value().trim() != self.search_completed_query
                || !self.search_results.contains(&result)
                || !self.book.as_ref().and_then(|book| book.chapters.get(result.chapter_index))
                .and_then(|chapter| chapter.sentences.get(result.sentence_index))
                .is_some_and(|sentence| sentence.id == result.sentence_id) { return; }
            self.cancel_loading();
            self.remember_place(cx);
            self.select_sentence_with_policy(result.chapter_index, result.sentence_index, SentenceSelection {
                reveal: true, play: true, retarget_chapter_sleep: result.chapter_index != self.chapter,
                ..Default::default()
            }, cx);
            self.close_search(window, cx);
        }
        /// Chapter navigation stops playback and carries the sleep timer
        /// to the selected position.
        fn navigate_stopped(&mut self, chapter: usize, sentence: usize,
            intent: crate::sentence_reveal::RevealIntent, cx: &mut Context<Self>) -> bool {
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            self.set_timeline_drag(None);
            self.cancel_loading();
            let expired = match audio::interrupt_for_navigation(&self.alive, chapter, true) {
                Ok(expired) => expired,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return false;
                }
            };
            self.alive = Arc::new(AtomicBool::new(false));
            self.playback_recovery = None;
            self.playing = false;
            self.cached_durations.discard_streamed_minimums();
            self.paused = false;
            self.active_word = None;
            self.active_timing_source = None;
            self.previous_timing_source = None;
            self.spoken_progress.clear();
            self.previous_word = None;
            self.previous_until = None;
            self.chapter = chapter;
            self.sentence_index = sentence;
            self.follow_reading = false;
            self.follow_manual_suspension.clear();
            self.follow_manual_suspension.clear();
            self.rebuild_blocks(cx);
            if sentence == 0 && intent == crate::sentence_reveal::RevealIntent::Explicit {
                if let Some(row) = self.block_for_sentence(sentence) {
                    self.reveal_reading_row(row);
                }
            }
            self.request_sentence_reveal(intent);
            let _ = self.persist_progress(cx);
            self.status = if expired { "Sleep timer finished." }
                else if intent == crate::sentence_reveal::RevealIntent::OpenChapter { "Chapter selected. Press Play to begin." }
                else { "Sentence selected. Press Play to begin." }.into();
            cx.notify();
            true
        }
        fn navigate_footer_chapter(&mut self, book: &Option<Arc<Book>>, expected: usize,
            forward: bool, cx: &mut Context<Self>) {
            let Some(target) = self.adjacent_chapter(forward) else { return; };
            self.open_place(book, expected, target, cx);
        }
        fn adjacent_chapter(&self, forward: bool) -> Option<(usize, usize)> {
            let book = self.book.as_ref()?;
            book.navigation.skip(book.chapters.len(), self.chapter, self.sentence_index, forward)
        }
        /// Act on a control only for the book and chapter that drew it.
        fn open_place(&mut self, book: &Option<Arc<Book>>, expected: usize, target: (usize, usize), cx: &mut Context<Self>) {
            let same_book = self.book.as_ref().zip(book.as_ref()).is_some_and(|(current, book)| Arc::ptr_eq(current, book));
            if !same_book || self.chapter != expected || self.compact_tools_open || self.search_open
                || self.speed_selector_open || self.leokani_consent.is_some() { return; }
            self.go_to(target, cx);
        }
        /// Move to a chapter or section. Speech carries on from there if it was
        /// playing, stays paused if it was paused, and otherwise stays stopped.
        fn go_to(&mut self, (chapter, sentence): (usize, usize), cx: &mut Context<Self>) -> bool {
            let Some(target) = self.book.as_ref().and_then(|book| book.chapters.get(chapter)) else { return false; };
            let spoken = sentence < target.sentences.len();
            self.remember_place(cx);
            let same_chapter = self.chapter == chapter;
            if self.playing && spoken {
                self.cancel_loading();
                self.select_sentence_with_policy(chapter, sentence, SentenceSelection {
                    // A chapter opens at its heading and any leading image.
                    reveal: sentence > 0, play: !self.paused, restart_paused: self.paused,
                    retarget_chapter_sleep: true, ..Default::default()
                }, cx);
                if sentence == 0 && same_chapter { self.reveal_reading_row(0); }
                return true;
            }
            self.navigate_stopped(chapter, sentence, if sentence == 0 { crate::sentence_reveal::RevealIntent::OpenChapter }
                else { crate::sentence_reveal::RevealIntent::Explicit }, cx)
        }
        /// Offer a way back for ten seconds. Several jumps in a row keep the first place.
        fn remember_place(&mut self, cx: &mut Context<Self>) {
            let Some(book) = self.book.clone() else { return; };
            if self.jump_origin.as_ref().is_none_or(|(origin, _, _)| !Arc::ptr_eq(origin, &book)) {
                self.jump_origin = Some((book, self.chapter, self.sentence_index));
            }
            self.jump_revision = self.jump_revision.wrapping_add(1);
            let revision = self.jump_revision;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_secs(10)).await;
                let _ = this.update(cx, |this, cx| if this.jump_revision == revision {
                    this.jump_origin = None;
                    cx.notify();
                });
            }).detach();
        }
        fn return_from_jump(&mut self, cx: &mut Context<Self>) {
            let Some((book, chapter, sentence)) = self.jump_origin.take() else { return; };
            if !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, &book)) { return; }
            self.go_to((chapter, sentence), cx);
            self.jump_origin = None;
            cx.notify();
        }
        fn select_adjacent_sentence(&mut self, forward: bool, cx: &mut Context<Self>) {
            self.select_adjacent_sentence_with_paused_session(forward, false, cx);
        }
        fn select_adjacent_sentence_with_paused_session(&mut self, forward: bool, keep_paused_session: bool, cx: &mut Context<Self>) {
            let restart_paused = keep_paused_session && self.playing && self.paused;
            self.cancel_loading();
            let Some(book) = &self.book else { return };
            let Some((chapter, sentence)) = reader_epub::speech_cursor::adjacent_reading_sentence(
                book, self.chapter, self.sentence_index, forward,
            ) else {
                self.status = if forward {
                    "Already at the last sentence."
                } else {
                    "Already at the first sentence."
                }
                .into();
                cx.notify();
                return;
            };
            self.select_sentence_with_policy(chapter, sentence, SentenceSelection {
                reveal: true, restart_paused, ..Default::default()
            }, cx);
        }

        fn skip_approximately_fifteen_seconds(&mut self, forward: bool, cx: &mut Context<Self>) {
            let Some(chapter) = self.book.as_ref().and_then(|book| book.chapters.get(self.chapter)) else { return; };
            let span = crate::chapter_seek::TimelineSpan::spoken(chapter.sentences.len(),
                usize::from(reader_epub::speech_cursor::first_title_is_duplicate(chapter)),
                self.speech_index.as_ref().and_then(|index| index.spoken_before(self.chapter)));
            let Some(target) = crate::chapter_seek::approximate_skip_in_span(self.sentence_index, &span, forward) else { return; };
            self.seek_and_play(self.chapter, target, true, cx);
        }

        fn seek_and_play(&mut self, chapter: usize, sentence: usize, reveal: bool, cx: &mut Context<Self>) {
            self.select_sentence_with_policy(chapter, sentence, SentenceSelection {
                reveal, play: true, ..Default::default()
            }, cx);
        }
        fn skip_unpronounceable(&mut self, revision: u64, cx: &mut Context<Self>) {
            if self.playing || self.compact_tools_open || self.search_open || self.speed_selector_open
                || self.leokani_consent.is_some()
                || self.status != "A sentence could not be spoken." { return; }
            let Some(recovery) = self.playback_recovery.as_ref() else { return; };
            if recovery.revision != revision || !Arc::ptr_eq(&recovery.session, &self.alive)
                || !self.book.as_ref().is_some_and(|book| recovery.book.ptr_eq(&Arc::downgrade(book))) { return; }
            let Some((chapter, sentence)) = recovery.target else { return; };
            self.seek_and_play(chapter, sentence, true, cx);
        }
        /// Apply an audio setting from the current sentence without turning a
        /// paused session into a stopped one or starting it audibly.
        fn restart_after_audio_setting(&mut self, cx: &mut Context<Self>) {
            let restart_paused = self.playing && self.paused;
            self.select_sentence_with_policy(self.chapter, self.sentence_index, SentenceSelection {
                reveal: true, restart_paused, ..Default::default()
            }, cx);
        }
        fn select_sentence_with_policy(&mut self, chapter: usize, sentence: usize, selection: SentenceSelection, cx: &mut Context<Self>) {
            let SentenceSelection { reveal, play, restart_paused, media_restart, retarget_chapter_sleep } = selection;
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            self.set_timeline_drag(None);
            if self.book.as_ref().and_then(|book| book.chapters.get(chapter))
                .and_then(|chapter| chapter.sentences.get(sentence)).is_none()
            {
                return;
            }
            let action = crate::sentence_navigation::seek_action(self.playing, self.paused, play);
            // A new selection creates a new sample-clock epoch. Cancel the old
            // session before starting another one.
            let timer_expired = match audio::interrupt_for_navigation(&self.alive, chapter, retarget_chapter_sleep) {
                Ok(expired) => expired,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
            // Invalidate callbacks from the cancelled session before it can
            // overwrite the new selection's status or playback state.
            self.alive = Arc::new(AtomicBool::new(false));
            self.playback_recovery = None;
            self.playing = false;
            self.cached_durations.discard_streamed_minimums();
            self.paused = false;
            self.active_word = None;
            self.active_timing_source = None;
            self.previous_timing_source = None;
            self.spoken_progress.clear();
            self.previous_word = None;
            self.previous_until = None;
            let chapter_changed = self.chapter != chapter;
            self.chapter = chapter;
            self.sentence_index = sentence;
            self.follow_reading = false;
            if chapter_changed {
                self.rebuild_blocks(cx);
            }
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if !chapter_changed && action != crate::sentence_navigation::SelectionAction::Restart {
                self.refresh_chapter_preload(cx);
            }
            if reveal && (!chapter_changed || sentence == 0) {
                if let Some(index) = self.block_for_sentence(sentence) {
                    self.reveal_reading_row(index);
                }
            }
            if reveal { self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit); } else { self.sentence_reveal.cancel(); }
            let _ = self.persist_progress(cx);
            if restart_paused && !timer_expired {
                self.start_play_with_state(true, false, cx);
                if reveal { self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit); }
            } else if action == crate::sentence_navigation::SelectionAction::Restart && !timer_expired {
                if media_restart { self.start_play_with_state(false, false, cx); }
                else { self.toggle_play_with_buffer(false, cx); }
                // The first sentence can lack word timing. Keep the explicit
                // selection visible without waiting for a mapped spoken word.
                if reveal { self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit); }
            } else {
                self.status = if timer_expired {
                    "Sleep timer finished."
                } else {
                    "Sentence selected. Press Play to begin."
                }
                .into();
                cx.notify();
            }
        }
        fn set_reading_theme(&mut self, theme: crate::reader_theme::Theme, cx: &mut Context<Self>) {
            if self.reading_theme == theme && !self.theme_follows_system { return; }
            if let Err(error) = crate::reading_settings::set_theme(theme) {
                self.status = format!("Could not save theme: {error}");
            } else {
                self.reading_theme = theme;
                self.theme_follows_system = false;
            }
            cx.notify();
        }
        fn follow_system_theme(&mut self, cx: &mut Context<Self>) {
            if self.theme_follows_system { return; }
            if let Err(error) = crate::reading_settings::follow_system_theme() {
                self.status = format!("Could not save theme: {error}");
            } else {
                self.theme_follows_system = true;
                self.reading_theme = crate::reading_settings::theme();
            }
            cx.notify();
        }
        fn apply_imported_appearance(&mut self, cx: &mut Context<Self>) {
            let Some(appearance) = self.imported_appearance else { return; };
            let theme = appearance.theme
                .map(|theme| crate::reader_theme::Theme::from_name(theme.name()))
                .unwrap_or(self.reading_theme);
            let size = appearance.text_size.unwrap_or(self.reading_text_size);
            match crate::reading_settings::set_appearance(theme, size) {
                Ok(()) => {
                    let size_changed = self.reading_text_size != size;
                    self.reading_theme = theme;
                    self.theme_follows_system = false;
                    self.reading_text_size = size;
                    if size_changed { self.list_state.remeasure(); }
                    self.status = crate::playback_status::APPEARANCE_APPLIED.into();
                }
                Err(error) => self.status = format!("Could not apply appearance: {error}"),
            }
            cx.notify();
        }
        fn apply_imported_follow(&mut self, cx: &mut Context<Self>) {
            use reader_library::web_appearance::WebScrollPosition;
            let Some(imported) = self.imported_follow else { return; };
            let enabled = imported.enabled.unwrap_or(self.follow_enabled);
            let position = imported.position.map(|position| match position {
                WebScrollPosition::Top => crate::reading_follow::FollowPosition::Top,
                WebScrollPosition::Center => crate::reading_follow::FollowPosition::Center,
            }).unwrap_or(self.follow_position);
            match crate::reading_settings::set_follow_settings(enabled, position) {
                Ok(()) => {
                    self.follow_enabled = enabled;
                    self.follow_position = position;
                    if let Some(enabled) = imported.enabled {
                        if enabled { self.follow_current_sentence(); }
                        else { self.follow_reading = false; self.follow_manual_suspension.clear(); self.sentence_reveal.cancel(); }
                    } else if self.follow_reading && self.playing {
                        self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit);
                    }
                    self.status = "Applied imported follow settings.".into();
                }
                Err(error) => self.status = format!("Could not apply follow settings: {error}"),
            }
            cx.notify();
        }
        fn apply_imported_playback(&mut self, choice: u8, cx: &mut Context<Self>) {
            let Some(imported) = self.imported_playback else { return; };
            match choice {
                0 => if let Some(volume) = imported.volume { self.set_playback_volume(volume, cx); },
                1 => if let Some(speed) = imported.speed { self.set_playback_speed(speed, cx); },
                2 => if imported.background.is_some_and(|value| value != self.background_playback) {
                    self.toggle_background_playback(cx);
                },
                3 => if let Some(speed) = imported.generation_speed { self.set_generation_speed(speed, cx); },
                4 => if imported.word_timing.is_some_and(|value| value != self.precise_word_timing) {
                    self.toggle_precise_word_timing(cx);
                },
                _ => {}
            }
        }
        fn set_generation_speed(&mut self, next: u32, cx: &mut Context<Self>) {
            if next == self.generation_speed || !crate::generation_speed::valid(next) { return; }
            match crate::reading_settings::set_generation_speed(next) {
                Ok(()) => {
                    // Phonon does not consume generation speed. Preserve its
                    // current session, in-flight preparation and cached PCM.
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let auto_playing_phonon = self.voice == audio::Voice::Auto && self.playing
                        && audio::session_uses_phonon(&self.timeline);
                    #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let auto_playing_phonon = false;
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let auto_preloading_phonon = self.voice == audio::Voice::Auto && !self.playing
                        && self.chapter_preload.as_ref().is_some_and(|handle| handle.uses_phonon());
                    #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let auto_preloading_phonon = false;
                    if self.voice == audio::Voice::Phonon || auto_playing_phonon || auto_preloading_phonon {
                        self.generation_speed = next;
                        cx.notify();
                        return;
                    }
                    #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    self.cancel_pending_play();
                    self.alignment_history.clear();
                    self.queue_view = crate::queue_state::QueueState::default();
                    self.played_sentences = Arc::new(std::collections::BTreeSet::new());
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    { self.cancel_chapter_preload(); }
                    self.generation_speed = next;
                    self.cached_durations.clear();
                    self.estimated_sentence_ms = None;
                    audio::invalidate_sentence_cache();
                    if self.playing { self.restart_after_audio_setting(cx); }
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    if !self.playing { self.refresh_chapter_preload(cx); }
                }
                Err(error) => self.status = format!("Could not change speech generation speed: {error}"),
            }
            cx.notify();
        }
        fn toggle_precise_word_timing(&mut self, cx: &mut Context<Self>) {
            if self.installing { self.status = "Wait for the voice download to finish.".into(); cx.notify(); return; }
            let next = !self.precise_word_timing;
            if let Err(error) = crate::reading_settings::set_precise_word_timing(next) {
                self.status = format!("Could not save word timing setting: {error}");
                cx.notify();
                return;
            }
            // Some voices always supply their own model timings; the alignment
            // preference affects other voices, not their PCM or cache identity.
            // Keep current audio and stopped preparation uninterrupted.
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let auto_playing_timed = self.voice == audio::Voice::Auto && self.playing
                && audio::session_times_own_words(&self.timeline);
            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let auto_playing_timed = false;
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let auto_preloading_timed = self.voice == audio::Voice::Auto && !self.playing
                && self.chapter_preload.as_ref().is_some_and(|handle| handle.times_own_words());
            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let auto_preloading_timed = false;
            if self.voice.model_word_timing() || auto_playing_timed || auto_preloading_timed {
                self.precise_word_timing = next;
                if !self.playing { self.status = "This voice uses its own word timings.".into(); }
                cx.notify();
                return;
            }
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_chapter_preload();
            self.precise_word_timing = next;
            self.alignment_history.clear();
            self.queue_view = crate::queue_state::QueueState::default();
            self.cached_durations.clear();
            audio::invalidate_sentence_cache();
            if self.playing {
                self.restart_after_audio_setting(cx);
            } else {
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                self.refresh_chapter_preload(cx);
                self.status = if next { "Precise word timing on." } else {
                    match self.voice {
                        audio::Voice::Phonon => "Precise word timing off. Phonon highlights sentences only.",
                        audio::Voice::Kale(_) => "Precise word timing off. Kale highlights sentences only.",
                        #[cfg(feature = "experimental-sky")]
                        audio::Voice::Sky => "Precise word timing off. Sky highlights sentences only.",
                        _ => "Precise word timing off. Voices without built-in timing highlight sentences only.",
                    }
                }.into();
            }
            cx.notify();
        }
        fn set_voice(&mut self, next: audio::Voice, cx: &mut Context<Self>) {
            if next == self.voice { return; }
            if self.installing {
                self.status = "Wait for the voice download to finish.".into();
                cx.notify();
                return;
            }
            if let Err(error) = audio::save_voice_preference(next) {
                self.status = format!("Could not save voice: {error}");
                cx.notify();
                return;
            }
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            self.voice = next;
            self.alignment_history.clear();
            self.queue_view = crate::queue_state::QueueState::default();
            self.played_sentences = Arc::new(std::collections::BTreeSet::new());
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            { self.cancel_chapter_preload(); }
            self.cached_durations.clear();
            self.estimated_sentence_ms = None;
            audio::invalidate_sentence_cache();
            if self.playing {
                self.restart_after_audio_setting(cx);
            } else {
                #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                self.refresh_chapter_preload(cx);
                self.status = "Voice selected.".into();
            }
            cx.notify();
        }
        fn toggle_settings(&mut self, cx: &mut Context<Self>) {
            if self.leokani_consent.is_some() { return; }
            self.speed_selector_open = false;
            self.compact_tools_open = !self.compact_tools_open;
            if self.compact_tools_open { Self::watch_app_update(true, cx); }
            if !self.compact_tools_open { self.volume_drag = None; }
            self.sleep_display_generation = self.sleep_display_generation.wrapping_add(1);
            if self.compact_tools_open {
                self.settings_section = if self.installing { SettingsSection::Voice } else { SettingsSection::Reading };
                self.settings_scroll.set_offset(gpui::point(px(0.), px(0.)));
                self.sleep_timer_notice = None;
                self.set_timeline_drag(None);
                self.sleep_display_snapshot = audio::sleep_display_snapshot();
                let generation = self.sleep_display_generation;
                let revision = self.install_revision;
                self.word_timing_installed = None;
                cx.spawn(async move |this, cx| {
                    let (installed, missing) = cx.background_executor().spawn(async {
                        (audio::word_timing_files_installed(), audio::missing_downloads())
                    }).await;
                    let _ = this.update(cx, |this, cx| {
                        if this.compact_tools_open && this.sleep_display_generation == generation && this.install_revision == revision {
                            this.word_timing_installed = Some(installed);
                            this.missing_downloads = missing;
                            cx.notify();
                        }
                    });
                }).detach();
                cx.spawn(async move |this, cx| loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let snapshot = cx.background_executor().spawn(async { audio::sleep_display_snapshot() }).await;
                    let keep = this.update(cx, |this, cx| {
                        if !this.compact_tools_open || this.sleep_display_generation != generation { return false; }
                        if snapshot.is_some() && this.sleep_display_snapshot != snapshot {
                            this.sleep_display_snapshot = snapshot;
                            cx.notify();
                        }
                        true
                    }).unwrap_or(false);
                    if !keep { break; }
                }).detach();
            }
            cx.notify();
        }
        fn open_contents(&mut self, cx: &mut Context<Self>) {
            let Some(book) = self.book.clone() else { return; };
            if self.compact_tools_open || self.search_open || self.speed_selector_open || self.leokani_consent.is_some() { return; }
            self.toggle_settings(cx);
            self.settings_section = SettingsSection::Contents;
            let current = book.navigation.current(self.chapter, self.sentence_index).unwrap_or(0);
            let page = crate::chapter_paging::for_chapter(book.navigation.contents.len(), current);
            self.settings_chapter_page = page.index;
            // Open at the current chapter, with a few before it for context.
            self.settings_scroll.scroll_to_top_of_item((current - page.chapters.start).saturating_sub(3));
            cx.notify();
        }
        fn select_settings_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
            if !self.compact_tools_open || self.leokani_consent.is_some() || self.settings_section == section {
                return;
            }
            self.volume_drag = None;
            self.settings_section = section;
            self.settings_scroll.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        }
        fn click_settings_toggle(&mut self, event: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
            self.toggle_settings(cx);
            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                window.focus(if self.compact_tools_open { &self.settings_close_focus }
                    else { &self.settings_button_focus }, cx);
            }
        }
        fn change_settings_chapter_page(&mut self, book: &Arc<Book>, expected: usize, target: usize, cx: &mut Context<Self>) {
            if !self.compact_tools_open || self.settings_chapter_page != expected
                || !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book)) { return; }
            let page = crate::chapter_paging::page(book.navigation.contents.len(), target);
            if page.index != target || target == expected { return; }
            self.settings_chapter_page = target;
            self.settings_scroll.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        }
        fn select_settings_chapter(&mut self, book: &Arc<Book>, index: usize, expected_page: usize, cx: &mut Context<Self>) {
            if !self.compact_tools_open || self.settings_chapter_page != expected_page
                || !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book))
                || !crate::chapter_paging::page(book.navigation.contents.len(), expected_page).chapters.contains(&index) { return; }
            let entry = &book.navigation.contents[index];
            if self.go_to((entry.chapter, entry.sentence), cx) { self.toggle_settings(cx); }
        }
        fn choose_sleep_timer(&mut self, preset: audio::SleepPreset, generation: u64,
            expected: Option<(audio::SleepPreset, u64)>, cx: &mut Context<Self>) -> bool {
            if !self.compact_tools_open || self.sleep_display_generation != generation || self.leokani_consent.is_some()
                || audio::sleep_display_snapshot().map(|snapshot| (snapshot.preset, snapshot.revision)) != expected { return false; }
            let mut failed = false;
            if !crate::speed_sleep_policy::timer_change_allowed(self.speed_changing) {
                failed = true;
                self.status = "Wait for the speed change before setting a sleep timer.".into();
            } else if self.book.is_none() && preset != audio::SleepPreset::Off {
                failed = true;
                self.status = "Open a book to set a sleep timer.".into();
            } else if !cfg!(feature = "reader-active-sleep") && !self.playing && preset != audio::SleepPreset::Off {
                failed = true;
                self.status = "Start playback to set a sleep timer in this build.".into();
            } else if !cfg!(feature = "reader-active-sleep") && self.playback_speed != 100
                && !matches!(preset, audio::SleepPreset::Off | audio::SleepPreset::Chapter) {
                failed = true;
                self.status = "Timed sleep requires 1× playback in this build.".into();
            } else if let Err(error) = if !self.playing && preset != audio::SleepPreset::Off {
                audio::set_sleep_preset_while_stopped(preset, self.chapter)
            } else {
                audio::set_sleep_preset(preset, self.chapter, &self.active_job, &self.timeline)
            } {
                failed = true;
                self.status = format!("Sleep timer unavailable: {error}");
            } else if preset == audio::SleepPreset::Off {
                self.status = "Sleep timer off.".into();
            } else if !self.playing {
                self.status = "Sleep timer set; starts when playback begins.".into();
            } else if self.status == "Sleep timer off."
                || self.status == "Start playback to set a sleep timer."
                || self.status == "Open a book to set a sleep timer."
                || self.status == "Start playback to set a sleep timer in this build."
                || self.status == "Sleep timer set; starts when playback begins."
                || self.status.starts_with("Sleep timer unavailable")
                || self.status == "Wait for the speed change before setting a sleep timer."
                || self.status == "Timed sleep requires 1× playback in this build." {
                self.status = "Sleep timer set.".into();
            }
            self.sleep_timer_notice = failed.then(|| self.status.clone());
            cx.notify();
            !failed
        }
        fn toggle_footer_speed(&mut self, cx: &mut Context<Self>) {
            if self.book.is_none() || self.compact_tools_open || self.search_open
                || self.speed_changing || self.leokani_consent.is_some() { return; }
            self.speed_selector_open = !self.speed_selector_open;
            if self.speed_selector_open {
                self.set_timeline_drag(None);
                self.speed_scroll.set_offset(gpui::point(px(0.), px(0.)));
            }
            cx.notify();
        }
        fn focus_next_speed_choice(&self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
            let len = self.speed_choice_focus.len();
            let current = self.speed_choice_focus.iter().position(|choice| choice.is_focused(window));
            let next = match (current, backwards) {
                (Some(index), false) => (index + 1) % len,
                (Some(index), true) => (index + len - 1) % len,
                (None, false) => 0,
                (None, true) => len - 1,
            };
            window.focus(&self.speed_choice_focus[next], cx);
        }
        fn select_footer_speed(&mut self, speed: u32, cx: &mut Context<Self>) -> bool {
            if !self.speed_selector_open || self.book.is_none() || self.compact_tools_open
                || self.search_open || self.leokani_consent.is_some() { return false; }
            self.speed_selector_open = false;
            self.set_playback_speed(speed, cx);
            cx.notify();
            true
        }
        fn scroll_speed_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if !self.speed_selector_open { return; }
            let current = self.speed_scroll.offset();
            let max = self.speed_scroll.max_offset().y.max(px(0.));
            let step = (self.speed_scroll.bounds().size.height * 0.8).max(px(44.));
            let next = (current.y + if forward { -step } else { step }).clamp(-max, px(0.));
            if next != current.y {
                self.speed_scroll.set_offset(gpui::point(current.x, next));
                cx.notify();
            }
        }
        fn set_playback_speed(&mut self, next: u32, cx: &mut Context<Self>) {
            if self.speed_changing || self.playback_speed == next || ![50, 75, 100, 125, 150, 200].contains(&next) { return; }
            let timed = !matches!(audio::sleep_preset(), audio::SleepPreset::Off | audio::SleepPreset::Chapter);
            if !cfg!(feature = "reader-active-sleep") && !crate::speed_sleep_policy::speed_allowed(timed, next) {
                self.status = "Turn off the timed sleep timer before changing speed.".into();
                cx.notify();
                return;
            }
            self.speed_changing = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move { audio::set_playback_speed(next) }).await;
                let _ = this.update(cx, |this, cx| {
                    this.speed_changing = false;
                    match result {
                        Ok(()) => {
                            this.playback_speed = next;
                            this.playback_sample_speed.store(next, Ordering::Release);
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            if let Some(handle) = this.chapter_preload.as_ref() { handle.set_playback_speed(next); }
                            // The updated control label confirms success. Do not
                            // overwrite playback or word-alignment warnings.
                            if !this.playing {
                                this.status = crate::playback_status::PLAYBACK_SPEED_SAVED.into();
                            } else if this.status == "Turn off the timed sleep timer before changing speed."
                                || this.status.starts_with("Could not change playback speed:") {
                                this.status = if this.paused { "Paused." } else { "Loading voice…" }.into();
                            }
                        }
                        Err(error) => this.status = format!("Could not change playback speed: {error}"),
                    }
                    cx.notify();
                });
            }).detach();
        }
        fn adjust_playback_volume(&mut self, increase: bool, cx: &mut Context<Self>) {
            if self.volume_requests.busy() { return; }
            let next = if increase { self.playback_volume.saturating_add(10).min(100) }
                else { self.playback_volume.saturating_sub(10) };
            self.set_playback_volume(next, cx);
        }
        fn adjust_volume_slider(&mut self, increase: bool, cx: &mut Context<Self>) {
            let value = self.volume_requests.desired().unwrap_or(self.playback_volume);
            let next = if increase { value.saturating_add(5).min(100) }
                else { value.saturating_sub(5) };
            self.set_playback_volume(next, cx);
            cx.notify();
        }
        fn toggle_mute(&mut self, cx: &mut Context<Self>) {
            let desired = self.volume_requests.desired().unwrap_or(self.playback_volume);
            let next = if desired == 0 { self.last_audible_volume } else { 0 };
            self.set_playback_volume(next, cx);
        }
        fn set_playback_volume(&mut self, next: u32, cx: &mut Context<Self>) {
            let Some(next) = self.volume_requests.request(next, self.playback_volume) else { return; };
            self.apply_playback_volume(next, cx);
        }
        fn apply_playback_volume(&mut self, next: u32, cx: &mut Context<Self>) {
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move { audio::set_playback_volume(next) }).await;
                let _ = this.update(cx, |this, cx| {
                    match result {
                        Ok(()) => {
                            if next > 0 { this.last_audible_volume = next; }
                            else if this.playback_volume > 0 { this.last_audible_volume = this.playback_volume; }
                            this.playback_volume = next;
                            if this.status.starts_with("Could not change volume:") { this.status.clear(); }
                        }
                        Err(error) => this.status = format!("Could not change volume: {error}"),
                    }
                    if let Some(pending) = this.volume_requests.finish(this.playback_volume) {
                        this.apply_playback_volume(pending, cx);
                    }
                    cx.notify();
                });
            }).detach();
        }
        fn adjust_text_size(&mut self, increase: bool, cx: &mut Context<Self>) {
            let next = crate::reading_settings::stepped_text_size(self.reading_text_size, increase);
            if next == self.reading_text_size { return; }
            if let Err(error) = crate::reading_settings::set_text_size(next) {
                self.status = format!("Could not save text size: {error}");
                cx.notify();
                return;
            }
            // Preserve the proportional position within the current row as
            // typography changes, including for paragraphs taller than a screen.
            self.reading_text_size = next;
            self.list_state.remeasure();
            cx.notify();
        }
        fn scroll_settings_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if !self.compact_tools_open { return; }
            let current = self.settings_scroll.offset();
            let max = self.settings_scroll.max_offset().y.max(px(0.));
            let step = (self.settings_scroll.bounds().size.height * 0.8).max(px(44.));
            let next = (current.y + if forward { -step } else { step }).clamp(-max, px(0.));
            if next != current.y {
                self.settings_scroll.set_offset(gpui::point(current.x, next));
                cx.notify();
            }
        }
        /// The open note, until the reader moves to another chapter or book.
        fn shown_note(&self) -> Option<(Arc<Book>, usize)> {
            let (book, index) = self.open_note.as_ref()?;
            let current = self.book.as_ref().filter(|current| std::ptr::eq(Arc::as_ptr(current), book.as_ptr()))?;
            (current.navigation.notes.get(*index)?.chapter == self.chapter).then(|| (current.clone(), *index))
        }
        /// Show a marker's note without disturbing playback. Tapping it again
        /// closes the note, and a marker inside a note leads back to the text.
        #[cfg_attr(not(feature = "reader-sentence-tap"), allow(dead_code))]
        fn follow_note(&mut self, book: &Arc<Book>, index: usize, cx: &mut Context<Self>) {
            let Some(note) = book.navigation.notes.get(index) else { return; };
            if note.back {
                self.cancel_loading();
                self.go_to(note.target, cx);
                return;
            }
            let shown = self.shown_note().is_some_and(|(_, shown)| shown == index);
            self.open_note = (!shown).then(|| (Arc::downgrade(book), index));
            self.note_scroll.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        }
        fn scroll_note_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            let current = self.note_scroll.offset();
            let max = self.note_scroll.max_offset().y.max(px(0.));
            let step = (self.note_scroll.bounds().size.height * 0.8).max(px(44.));
            self.note_scroll.set_offset(gpui::point(current.x, (current.y + if forward { -step } else { step }).clamp(-max, px(0.))));
            cx.notify();
        }
        /// The note sits between the text and the player, so its sentence stays in
        /// view and listening carries on.
        fn note_card(&self, max_height: gpui::Pixels, font_scale: f32, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
            let (book, index) = self.shown_note()?;
            let palette = self.reading_theme.palette();
            let note = &book.navigation.notes[index];
            let label = book.note_label(note);
            let text = SharedString::from(book.note_text(note));
            let button = |id: &'static str, label: &'static str| div().id(id).min_w(px(48.)).min_h(px(48.)).px_2()
                .flex().flex_shrink_0().items_center().justify_center().text_color(rgb(palette.accent))
                .role(gpui::Role::Button).focusable().focus_visible(move |style| style.border_2().border_color(rgb(palette.accent)))
                .aria_label(label);
            let scroll = |forward: bool| {
                let reader = cx.weak_entity();
                move |_: Option<&gpui::accesskit::ActionData>, _: &mut Window, cx: &mut App| {
                    let _ = reader.update(cx, |this, cx| this.scroll_note_accessibly(forward, cx));
                }
            };
            let target = note.target;
            // Moving would take speech along with it, so offer it only at rest.
            let can_move = !self.playing || self.paused;
            Some(div().id("note-card").flex_shrink_0().mx_3().mb_2().max_h(max_height).flex().flex_col().occlude()
                .rounded_lg().bg(rgb(palette.sheet)).border_1().border_color(rgb(palette.border)).text_color(rgb(palette.text))
                .child(div().flex().flex_shrink_0().items_center().pl_4().pr_2().text_sm()
                    .child(div().id("note-title").flex_1().min_w_0().truncate().role(gpui::Role::Heading).aria_level(2).aria_label(label.clone())
                        .font_weight(FontWeight::SEMIBOLD).child(label))
                    .when(can_move, |row| row.child(button("show-note", "Show this note in the book").child("Show in book")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_note = None;
                            this.cancel_loading();
                            this.go_to(target, cx);
                        }))))
                    .child(button("close-note", "Close note").child("Close")
                        .on_click(cx.listener(|this, _, _, cx| { this.open_note = None; cx.notify(); }))))
                .child(div().id("note-text").min_h_0().px_4().pb_3().overflow_y_scroll().track_scroll(&self.note_scroll)
                    .role(gpui::Role::ScrollView).aria_label(text.clone())
                    .on_a11y_action(gpui::AccessibleAction::ScrollDown, scroll(true))
                    .on_a11y_action(gpui::AccessibleAction::ScrollUp, scroll(false))
                    .font_family(self.reading_font)
                    .text_size(px(self.reading_text_size as f32 * font_scale * 0.85))
                    .line_height(gpui::relative(1.5))
                    .child(text)))
        }
        fn scroll_notices_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if (self.book.is_none() && self.progress_save_errors.is_empty()) || self.compact_tools_open || self.search_open || self.speed_selector_open { return; }
            let current = self.notices_scroll.offset();
            let max = self.notices_scroll.max_offset().y.max(px(0.));
            let step = (self.notices_scroll.bounds().size.height * 0.8).max(px(44.));
            let next = (current.y + if forward { -step } else { step }).clamp(-max, px(0.));
            if next != current.y {
                self.notices_scroll.set_offset(gpui::point(current.x, next));
                cx.notify();
            }
        }
        fn scroll_timeline_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if self.book.is_none() || self.compact_tools_open || self.search_open
                || self.speed_selector_open || self.leokani_consent.is_some() { return; }
            let current = self.timeline_scroll.offset();
            let max = self.timeline_scroll.max_offset().y.max(px(0.));
            let step = (self.timeline_scroll.bounds().size.height * 0.8).max(px(44.));
            let next = (current.y + if forward { -step } else { step }).clamp(-max, px(0.));
            if next != current.y {
                self.timeline_scroll.set_offset(gpui::point(current.x, next));
                cx.notify();
            }
        }
        fn scroll_search_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if !self.search_open || self.search_results.is_empty() { return; }
            let current = self.search_scroll.offset();
            let max = self.search_scroll.max_offset().y.max(px(0.));
            let step = (self.search_scroll.bounds().size.height * 0.8).max(px(44.));
            let next = (current.y + if forward { -step } else { step }).clamp(-max, px(0.));
            if next != current.y {
                self.search_scroll.set_offset(gpui::point(current.x, next));
                cx.notify();
            }
        }
        fn scroll_reading_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if self.book.is_none() || self.compact_tools_open || self.search_open || self.speed_selector_open { return; }
            let height = self.list_state.viewport_bounds().size.height;
            if height <= px(0.) { return; }
            let before = self.list_state.logical_scroll_top();
            if (forward && self.list_state.is_scrolled_to_end() == Some(true))
                || (!forward && before.item_ix == 0 && before.offset_in_item <= px(0.)) { return; }
            self.suspend_follow_for_manual_scroll();
            self.sentence_reveal.cancel();
            let distance = (height * 0.8).max(px(44.));
            self.list_state.scroll_by(if forward { distance } else { -distance });
            cx.notify();
        }
        fn scroll_library_accessibly(&mut self, forward: bool, cx: &mut Context<Self>) {
            if self.book.is_some() || self.compact_tools_open || self.loading || self.removing { return; }
            let height = self.library_list.viewport_bounds().size.height;
            if height <= px(0.) { return; }
            let before = self.library_list.logical_scroll_top();
            if (forward && self.library_list.is_scrolled_to_end() == Some(true))
                || (!forward && before.item_ix == 0 && before.offset_in_item <= px(0.)) { return; }
            let distance = (height * 0.8).max(px(44.));
            self.library_list.scroll_by(if forward { distance } else { -distance });
            cx.notify();
        }
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn cancel_pending_preload(&mut self) {
            if let Some(pending) = self.pending_preload.take() {
                audio::chapter_preload_worker::cancel_start(&pending.alive);
            }
        }
        fn observe_alignment_history(&mut self) {
            let Some(total) = self.book.as_ref().and_then(|book| book.chapters.get(self.chapter))
                .map(|chapter| chapter.sentences.len()) else { return; };
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.alignment_history.observe(self.chapter, total, &self.queue_view, &self.retained_aligned);
            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            self.alignment_history.observe(self.chapter, total, &self.queue_view, &std::collections::BTreeSet::new());
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.alignment_history.observe_prepared(self.chapter, total, &self.retained_sentences);
            self.alignment_history.observe_prepared(self.chapter, total, &self.played_sentences);
        }
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn saved_speech_for(&mut self, book: &Arc<Book>) -> audio::SavedSpeech {
            let book = Arc::downgrade(book);
            if let Some((_, observed)) = self.saved_speech.as_ref().filter(|(current, _)| current.ptr_eq(&book)) {
                return observed.clone();
            }
            let observed = audio::SavedSpeech::default();
            self.saved_speech = Some((book, observed.clone()));
            observed
        }
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn observe_retained(&mut self, inventory: audio::RetainedInventory, install_revision: u64) {
            self.retained_sentences = inventory.locations;
            self.saved_sentences = inventory.saved;
            self.saved_aligned = inventory.saved_aligned;
            self.retained_aligned = inventory.aligned;
            self.retained_untimed = inventory.untimed;
            self.cached_durations = inventory.durations;
            self.retained_inventory_scope = RetainedInventoryScope::Book { install_revision };
        }
        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn clear_retained_inventory(&mut self) {
            self.retained_sentences.clear();
            self.retained_aligned.clear();
            self.retained_untimed.clear();
            self.saved_sentences.clear();
            self.saved_aligned.clear();
            self.retained_inventory_scope = RetainedInventoryScope::Unknown;
        }
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn stop_chapter_preload(&mut self) {
            self.cancel_pending_preload();
            self.chapter_preload = None;
            self.chapter_preload_error = None;
            self.chapter_preload_status = None;
            self.preload_voice_loading = None;
            self.chapter_preload_waiting.clear();
            self.chapter_preload_unavailable.clear();
        }
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn cancel_chapter_preload(&mut self) {
            self.stop_chapter_preload();
            self.clear_retained_inventory();
            self.cached_durations.clear();
        }
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn retry_chapter_preload(&mut self, book: &Arc<Book>, chapter: usize, cx: &mut Context<Self>) {
            if !crate::playback_status::can_retry_preload(self.chapter_preload_error, self.playing, self.installing)
                || self.chapter != chapter
                || !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book)) { return; }
            self.cancel_chapter_preload();
            self.refresh_chapter_preload(cx);
        }
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn retry_failed_preparation(&mut self, book: &Arc<Book>, chapter: usize, focus: usize, cx: &mut Context<Self>) {
            if self.playing || self.installing || self.compact_tools_open || self.search_open || self.speed_selector_open
                || self.leokani_consent.is_some()
                || self.chapter != chapter || self.sentence_index != focus
                || !self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book))
                || self.chapter_preload_unavailable.is_empty() { return; }
            let Some(handle) = self.chapter_preload.as_ref().filter(|handle| handle.matches(book, chapter, self.generation_speed)) else { return; };
            #[cfg(feature = "diagnostic-preload-retry")]
            log::info!("retry_probe requested chapter={chapter} focus={focus}");
            handle.retry_failures(focus);
            cx.notify();
        }
        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn refresh_chapter_preload(&mut self, cx: &mut Context<Self>) {
            let Some(book) = self.book.as_ref().filter(|_| !self.playing && !self.installing).cloned() else {
                self.cancel_chapter_preload();
                return;
            };
            let confirmed = self.finished_at.as_ref().is_some_and(|(session, chapter, sentence)|
                Arc::ptr_eq(session, &self.alive) && *chapter == self.chapter && *sentence == self.sentence_index);
            if book.chapters.get(self.chapter).is_some_and(|chapter|
                crate::reading_progress::chapter_complete(reader_epub::speech_cursor::spoken_end(chapter), self.sentence_index, confirmed)) {
                self.cancel_chapter_preload();
                return;
            }
            if let Some(handle) = self.chapter_preload.as_ref().filter(|h| h.matches(&book, self.chapter, self.generation_speed)) {
                handle.replan_from(self.sentence_index);
                return;
            }
            if self.pending_preload.as_ref().is_some_and(|p| p.alive.load(Ordering::Acquire) && Arc::ptr_eq(&p.book, &book)
                && p.chapter == self.chapter && p.voice == self.voice
                && crate::generation_speed::same_preparation(p.voice.fixed_generation_speed(), p.speed, self.generation_speed)) {
                return;
            }
            self.cancel_chapter_preload();
            let alive = Arc::new(AtomicBool::new(true));
            let chapter = self.chapter;
            let sentence = self.sentence_index;
            let speed = self.generation_speed;
            let voice = self.voice;
            let precise_word_timing = self.precise_word_timing;
            let prepared_storage = (self.library.clone(), self.book_key.clone(), self.saved_speech_for(&book));
            self.pending_preload = Some(PendingPreload { alive: alive.clone(), book: book.clone(), chapter, speed, voice });
            cx.notify();
            cx.spawn(async move |this, cx| {
                let request = alive.clone();
                let result = cx.background_executor().spawn(async move {
                    audio::chapter_preload_worker::start(book, chapter, sentence, speed, voice, precise_word_timing, request, prepared_storage)
                }).await;
                let inventory = this.update(cx, |this, cx| {
                    let Some(pending) = this.pending_preload.as_ref().filter(|pending|
                        Arc::ptr_eq(&pending.alive, &alive)) else { return None; };
                    let current = alive.load(Ordering::Acquire) && !this.playing && !this.installing
                        && this.voice == pending.voice && this.chapter == pending.chapter
                        && crate::generation_speed::same_preparation(pending.voice.fixed_generation_speed(), pending.speed, this.generation_speed)
                        && this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &pending.book));
                    let history_book = Arc::downgrade(&pending.book);
                    this.pending_preload = None;
                    if !current { return None; }
                    match result {
                        Ok(handle) => {
                            this.observe_alignment_history();
                            let history_revision = this.alignment_history.revision();
                            handle.replan_from(this.sentence_index);
                            handle.set_playback_speed(this.playback_speed);
                            let inventory = handle.inventory();
                            this.chapter_preload_error = handle.missing_word_timing()
                                .then_some(crate::playback_status::PRELOAD_NEEDS_WORD_TIMING);
                            handle.activate();
                            this.chapter_preload = Some(handle);
                            cx.notify();
                            Some((inventory, history_book, history_revision))
                        }
                        Err(error) => {
                            log::warn!("Chapter preload unavailable: {error}");
                            if error == crate::playback_status::NO_VOICE_INSTALLED && this.set_up_bundled_sky(false, cx) {
                                return None;
                            }
                            this.chapter_preload_error = Some(if error == "Alignment model is missing" {
                                crate::playback_status::PRELOAD_NEEDS_WORD_TIMING
                            } else if error == crate::playback_status::NO_VOICE_INSTALLED {
                                crate::playback_status::NO_VOICE_INSTALLED
                            } else {
                                "Chapter preparation unavailable. Check voice downloads."
                            });
                            cx.notify();
                            None
                        }
                    }
                }).ok().flatten();
                let Some((inventory, history_book, history_revision)) = inventory else { return; };
                while inventory.alive() {
                    cx.background_executor().timer(Duration::from_millis(300)).await;
                    let probe = inventory.clone();
                    let (snapshot, animations_enabled) = cx.background_executor().spawn(async move {
                        (probe.snapshot(), audio::highlight_animations_enabled())
                    }).await;
                    let applied = this.update(cx, |this, cx| {
                        if this.playing || !inventory.alive() || !this.chapter_preload.as_ref().is_some_and(|h| h.owns(&inventory)) {
                            return false;
                        }
                        if this.highlight_motion != animations_enabled {
                            this.highlight_motion = animations_enabled;
                            cx.notify();
                        }
                        if let Some(snapshot) = snapshot {
                            if this.preload_voice_loading != snapshot.voice_loading {
                                this.preload_voice_loading = snapshot.voice_loading;
                                cx.notify();
                            }
                            let load_failure = crate::playback_status::PRELOAD_WORD_TIMING_LOAD_FAILED;
                            if snapshot.alignment_load_failed && this.chapter_preload_error != Some(load_failure) {
                                this.chapter_preload_error = Some(load_failure);
                                cx.notify();
                            } else if !snapshot.alignment_load_failed && this.chapter_preload_error == Some(load_failure) {
                                this.chapter_preload_error = None;
                                cx.notify();
                            }
                            let total = this.book.as_ref().and_then(|book| book.chapters.get(chapter))
                                .map_or(0, |chapter| chapter.sentences.len());
                            if this.alignment_history.observe_prepared_if_current(history_revision, chapter, total, &snapshot.completed) {
                                cx.notify();
                            }
                            let retained = snapshot.retained.into_iter().map(|sentence| (chapter, sentence)).collect();
                            let saved = snapshot.saved.into_iter().map(|sentence| (chapter, sentence)).collect();
                            let saved_aligned = snapshot.saved_aligned.into_iter().map(|sentence| (chapter, sentence)).collect();
                            let retained_aligned = snapshot.aligned.into_iter().map(|sentence| (chapter, sentence)).collect();
                            let retained_untimed = snapshot.untimed.into_iter().map(|sentence| (chapter, sentence)).collect();
                            let status = Some((snapshot.waiting, snapshot.preparing, snapshot.unavailable, snapshot.cache_full, snapshot.waiting_for_alignment, snapshot.missing_pronunciation));
                            let inventory_scope = RetainedInventoryScope::Chapter { chapter, install_revision: this.install_revision };
                            if this.retained_inventory_scope != inventory_scope
                                || this.retained_sentences != retained || this.retained_aligned != retained_aligned || this.retained_untimed != retained_untimed
                                || this.cached_durations != snapshot.durations || this.chapter_preload_status != status
                                || this.chapter_preload_waiting != snapshot.waiting_ranges
                                || this.chapter_preload_unavailable != snapshot.unavailable_sentences
                                || this.saved_sentences != saved || this.saved_aligned != saved_aligned {
                                this.retained_sentences = retained;
                                this.retained_aligned = retained_aligned;
                                this.retained_untimed = retained_untimed;
                                this.retained_inventory_scope = inventory_scope;
                                this.cached_durations = snapshot.durations;
                                this.observe_alignment_history();
                                this.chapter_preload_status = status;
                                this.chapter_preload_waiting = snapshot.waiting_ranges;
                                this.chapter_preload_unavailable = snapshot.unavailable_sentences;
                                this.saved_sentences = saved;
                                this.saved_aligned = saved_aligned;
                                cx.notify();
                            }
                        }
                        true
                    }).unwrap_or(false);
                    if !applied { break; }
                }
                let _ = this.update(cx, |this, cx| {
                    if !this.playing && !inventory.alive()
                        && this.chapter_preload.as_ref().is_some_and(|h| h.owns(&inventory)) {
                        this.clear_retained_inventory();
                        this.cached_durations.clear();
                        this.chapter_preload_status = None;
                        this.preload_voice_loading = None;
                        this.chapter_preload_waiting.clear();
                        this.chapter_preload_unavailable.clear();
                        cx.notify();
                    }
                });
                // Cancellation releases the UI immediately while one inference
                // may still finish. Merge its accepted cache admission after the
                // worker exits, fenced to the original book and history epoch.
                while !inventory.done() {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                }
                if inventory.exited_unexpectedly() {
                    let _ = this.update(cx, |this, cx| {
                        if !this.playing && !this.installing
                            && this.chapter_preload.as_ref().is_some_and(|h| h.owns(&inventory)) {
                            this.chapter_preload_error = Some(crate::playback_status::PRELOAD_STOPPED);
                            cx.notify();
                        }
                    });
                }
                if let Some(completed) = inventory.completed() {
                    let _ = this.update(cx, |this, cx| {
                        let Some(book) = this.book.as_ref().filter(|book|
                            std::sync::Weak::ptr_eq(&Arc::downgrade(book), &history_book)) else { return; };
                        if this.chapter != chapter { return; }
                        let Some(total) = book.chapters.get(chapter).map(|chapter| chapter.sentences.len()) else { return; };
                        if this.alignment_history.observe_prepared_if_current(history_revision, chapter, total, &completed) {
                            cx.notify();
                        }
                    });
                }
            }).detach();
        }
        fn rebuild_blocks(&mut self, cx: &mut Context<Self>) {
            self.release_pictures(cx);
            self.observe_alignment_history();
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if !self.playing { self.refresh_chapter_preload(cx); }
            #[cfg(feature = "reader-sentence-tap")]
            { self.tap_rows_revision = self.tap_rows_revision.wrapping_add(1); }
            let (blocks, sentence_rows, requests) = self.book.as_ref()
                .map(|book| reading_blocks(book, self.chapter))
                .unwrap_or_default();
            self.blocks = Rc::new(blocks);
            self.sentence_rows = sentence_rows;
            self.silent_scroll = None;
            self.sentence_offsets = self.book.as_ref().and_then(|book| book.chapters.get(self.chapter))
                .map(|chapter| crate::sentence_offsets::starts(chapter.sentences.iter().map(|sentence| sentence.text.len())))
                .unwrap_or_default();
            // The web reader ends each chapter with an in-flow navigation row.
            self.list_state.reset(self.blocks.len() + usize::from(self.book.is_some()));
            let index =
                crate::reading_layout::initial_row_at_start(self.sentence_index, self.blocks.len())
                    .or_else(|| self.block_for_sentence(self.sentence_index));
            if let Some(index) = index {
                self.list_state.scroll_to(gpui::ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
            }
            #[cfg(not(feature = "reader-background-images"))]
            let _ = (requests, cx);
            #[cfg(feature = "reader-background-images")]
            {
                self.image_generation = self.image_generation.wrapping_add(1);
                let job = self.book.clone().filter(|_| !requests.is_empty()).map(|book| ImageJob {
                    book, chapter: self.chapter, generation: self.image_generation,
                    #[cfg(feature = "benchmark")]
                    benchmark_id: crate::benchmark::current_id(),
                    requests,
                });
                let start = self.image_work.lock().map(|mut work| work.submit(job)).unwrap_or(false);
                if start {
                    let work = self.image_work.clone();
                    cx.spawn(async move |this, cx| {
                        loop {
                            let next = work.lock().ok().and_then(|mut work| work.next());
                            let Some(job) = next else { break; };
                            let Some(job) = job else { continue; };
                            #[cfg(feature = "benchmark")]
                            let start = Instant::now();
                            #[cfg(feature = "benchmark")]
                            let total = job.requests.len();
                            #[cfg(feature = "benchmark")]
                            let mut completed = 0usize;
                            #[cfg(feature = "benchmark")]
                            let mut failed = 0usize;
                            #[cfg(feature = "benchmark")]
                            let mut decode_ns = 0u128;
                            #[cfg(not(feature = "benchmark-background-image-batches"))]
                            for (row, image_index) in job.requests {
                                if work.lock().map(|work| work.superseded()).unwrap_or(true) { break; }
                                let book = job.book.clone();
                                let chapter = job.chapter;
                                let image = cx.background_executor().spawn(async move {
                                    #[cfg(feature = "benchmark")]
                                    let start = Instant::now();
                                    let image = book.chapters.get(chapter)
                                        .and_then(|chapter| chapter.images.get(image_index))
                                        .and_then(|image| image_from_data_url(&image.src));
                                    #[cfg(feature = "benchmark")]
                                    { (image, start.elapsed().as_nanos()) }
                                    #[cfg(not(feature = "benchmark"))]
                                    { image }
                                }).await;
                                #[cfg(feature = "benchmark")]
                                let (image, elapsed) = image;
                                #[cfg(feature = "benchmark")]
                                { decode_ns = decode_ns.saturating_add(elapsed); }
                                let succeeded = image.is_some();
                                let applied = this.update(cx, |this, cx| {
                                    if !crate::image_work::is_current(this.image_generation, job.generation,
                                        this.chapter, job.chapter,
                                        this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &job.book))) {
                                        return false;
                                    }
                                    let Some(ReadingBlock::Image { image: slot, .. }) = this.blocks.get(row) else { return false; };
                                    let mut slot = slot.borrow_mut();
                                    slot.image = image;
                                    slot.pending = false;
                                    drop(slot);
                                    if !succeeded {
                                        // A failed image is replaced by a shorter text row;
                                        // invalidate its cached height without resetting the list.
                                        this.list_state.remeasure_items(row..row + 1);
                                    }
                                    cx.notify();
                                    true
                                }).unwrap_or(false);
                                if !applied { break; }
                                #[cfg(feature = "benchmark")]
                                {
                                    completed += 1;
                                    failed += usize::from(!succeeded);
                                    if completed == 1 {
                                        if let Some(id) = &job.benchmark_id {
                                            crate::benchmark::emit_for(id, "chapter_first_image_handoff", serde_json::json!({"decoded":succeeded}));
                                        }
                                    }
                                }
                            }
                            #[cfg(feature = "benchmark-background-image-batches")]
                            while completed < total {
                                if work.lock().map(|work| work.superseded()).unwrap_or(true) { break; }
                                let count = crate::image_work::batch_len(completed, total - completed);
                                let requests = job.requests[completed..completed + count].to_vec();
                                let book = job.book.clone();
                                let chapter = job.chapter;
                                let worker_queue = work.clone();
                                let scheduled = Instant::now();
                                let (images, elapsed, queue_ns) = cx.background_executor().spawn(async move {
                                    let queue_ns = scheduled.elapsed().as_nanos();
                                    let mut images = Vec::with_capacity(requests.len());
                                    let mut elapsed = 0u128;
                                    for (row, image_index) in requests {
                                        if worker_queue.lock().map(|work| work.superseded()).unwrap_or(true) { break; }
                                        let started = Instant::now();
                                        let image = book.chapters.get(chapter)
                                            .and_then(|chapter| chapter.images.get(image_index))
                                            .and_then(|image| image_from_data_url(&image.src));
                                        elapsed = elapsed.saturating_add(started.elapsed().as_nanos());
                                        images.push((row, image));
                                    }
                                    (images, elapsed, queue_ns)
                                }).await;
                                if images.is_empty() { break; }
                                decode_ns = decode_ns.saturating_add(elapsed);
                                let count = images.len();
                                let batch_failed = images.iter().filter(|(_, image)| image.is_none()).count();
                                let apply_start = Instant::now();
                                let applied = this.update(cx, |this, cx| {
                                    if !crate::image_work::is_current(this.image_generation, job.generation,
                                        this.chapter, job.chapter,
                                        this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &job.book))) {
                                        return false;
                                    }
                                    // Check the complete plan before mutating any slot.
                                    if !images.iter().all(|(row, _)| matches!(this.blocks.get(*row), Some(ReadingBlock::Image { .. }))) {
                                        return false;
                                    }
                                    for (row, image) in images {
                                        let ReadingBlock::Image { image: slot, .. } = &this.blocks[row] else { unreachable!() };
                                        let failed = image.is_none();
                                        let mut slot = slot.borrow_mut();
                                        slot.image = image;
                                        slot.pending = false;
                                        drop(slot);
                                        if failed {
                                            this.list_state.remeasure_items(row..row + 1);
                                        }
                                    }
                                    cx.notify();
                                    true
                                }).unwrap_or(false);
                                let apply_ns = apply_start.elapsed().as_nanos();
                                if !applied { break; }
                                completed += count;
                                failed += batch_failed;
                                if let Some(id) = &job.benchmark_id {
                                    crate::benchmark::emit_repeated_for(id, "chapter_image_batch_handoff", serde_json::json!({
                                        "images":count, "failed":batch_failed,
                                        "queue_ns":queue_ns.min(u64::MAX as u128) as u64,
                                        "decode_ns":elapsed.min(u64::MAX as u128) as u64,
                                        "ui_apply_ns":apply_ns.min(u64::MAX as u128) as u64,
                                    }));
                                    if completed == 1 {
                                        crate::benchmark::emit_for(id, "chapter_first_image_handoff", serde_json::json!({"decoded":batch_failed == 0}));
                                    }
                                }
                            }
                            #[cfg(feature = "benchmark")]
                            if completed == total {
                                if let Some(id) = &job.benchmark_id {
                                    crate::benchmark::emit_for(id, "chapter_all_images_handoff", serde_json::json!({
                                        "images":completed, "failed":failed,
                                        "elapsed_ns":start.elapsed().as_nanos().min(u64::MAX as u128) as u64,
                                        "decode_ns":decode_ns.min(u64::MAX as u128) as u64,
                                    }));
                                }
                            }
                            if this.update(cx, |_, _| ()).is_err() {
                                if let Ok(mut work) = work.lock() { work.stop(); }
                                break;
                            }
                        }
                    }).detach();
                }
            }
        }
        /// Reading without audio moves the saved position too, as in other
        /// ebook readers. Paused speech keeps its own place.
        fn note_silent_scroll(&mut self, cx: &mut Context<Self>) {
            if self.playing || self.book.is_none() { return; }
            if self.silent_scroll.replace(Instant::now()).is_some() { return; }
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(300)).await;
                    let settled = this.update(cx, |this, cx| {
                        // Opening another chapter or book drops the pending scroll.
                        let Some(at) = this.silent_scroll else { return true; };
                        let settled = at.elapsed() >= Duration::from_millis(600);
                        if settled {
                            this.silent_scroll = None;
                            this.adopt_visible_position(cx);
                        }
                        settled
                    });
                    if settled.unwrap_or(true) { break; }
                }
            }).detach();
        }
        fn adopt_visible_position(&mut self, cx: &mut Context<Self>) {
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if self.pending_play.is_some() { return; }
            let finished = self.finished_at.as_ref().is_some_and(|(session, chapter, sentence)|
                Arc::ptr_eq(session, &self.alive) && *chapter == self.chapter && *sentence == self.sentence_index);
            if self.playing || self.loading || self.book.is_none() || self.timeline_drag.is_some() || finished { return; }
            let viewport = self.list_state.viewport_bounds();
            let first = self.list_state.logical_scroll_top().item_ix;
            let rows: Vec<_> = self.blocks.iter().enumerate().skip(first).map_while(|(index, block)| {
                let bounds = self.list_state.bounds_for_item(index)?;
                (bounds.top() < viewport.bottom()).then_some((bounds, block))
            }).filter_map(|(bounds, block)| match block {
                ReadingBlock::Text { sentence_ranges, .. } => Some(crate::reading_position::Row {
                    top: f32::from(bounds.top()), height: f32::from(bounds.size.height), sentences: sentence_ranges }),
                _ => None,
            }).collect();
            let Some(sentence) = crate::reading_position::after_scroll(&rows, self.sentence_index,
                f32::from(viewport.top()), f32::from(viewport.bottom())) else { return; };
            self.sentence_index = sentence;
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.refresh_chapter_preload(cx);
            let _ = self.persist_progress(cx);
            cx.notify();
        }
        fn block_for_sentence(&self, sentence_index: usize) -> Option<usize> {
            self.sentence_rows.get(sentence_index).copied().flatten()
        }
        /// Unmeasured virtual rows have no reliable height. Jump directly to an
        /// offscreen row so it can be laid out before refining the sentence's
        /// position; preserve normal reveal behavior for an already visible row.
        fn reveal_reading_row(&mut self, index: usize) {
            let viewport = self.list_state.viewport_bounds();
            let visible = self.list_state.bounds_for_item(index).is_some_and(|bounds|
                bounds.bottom() > viewport.top() && bounds.top() < viewport.bottom());
            if visible {
                // The glide brings a row on screen to its place without a jump.
                if !(self.follow_reading && self.playing) { self.list_state.scroll_to_reveal_item(index); }
            } else {
                self.list_state.scroll_to(gpui::ListOffset { item_ix: index, offset_in_item: px(0.) });
            }
        }
        /// Reveal the exact sentence within its row after GPUI has measured
        /// and painted it. Opening a chapter at sentence zero retains leading
        /// images; an explicit selection may reveal sentence zero itself.
        fn request_sentence_reveal(&mut self, intent: crate::sentence_reveal::RevealIntent) {
            self.sentence_reveal.cancel();
            if self.follow_reading && self.playing { return; }
            if !crate::sentence_reveal::should_reveal(self.sentence_index, intent)
                || self.block_for_sentence(self.sentence_index).is_none() {
                return;
            }
            let Some(offset) = self.book.as_ref()
                .and_then(|book| book.chapters.get(self.chapter))
                .and_then(|chapter| crate::reading_layout::target_offset(chapter, self.sentence_index))
            else { return; };
            self.sentence_reveal.request(self.chapter, self.sentence_index, offset);
        }
        /// The place being read: the spoken word, or the start of its sentence
        /// until a word is known. A gap between words keeps the last one.
        fn follow_place(&mut self) -> Option<(usize, bool)> {
            let sentence = (self.chapter, self.sentence_index);
            if self.follow_line.as_ref().is_none_or(|line| line.sentence != sentence) {
                let start = self.book.as_ref()
                    .and_then(|book| book.chapters.get(self.chapter))
                    .and_then(|chapter| crate::reading_layout::target_offset(chapter, self.sentence_index))?;
                let timed = self.follow_line.as_ref().is_some_and(|line| line.word.is_some());
                self.follow_line = Some(FollowLine { sentence, start, word: None, timed });
            }
            let line = self.follow_line.as_mut()?;
            if let Some(word) = self.active_word.as_ref().filter(|word| word.start >= line.start) {
                line.word = Some(word.start);
            }
            Some((line.word.unwrap_or(line.start), line.timed || line.word.is_some()))
        }
        fn follow_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            use crate::follow_scroll::Frame;
            let row = self.block_for_sentence(self.sentence_index);
            match self.follow_scroll.frame(&self.list_state, self.follow_reading && self.playing, row,
                self.highlight_motion, window.scale_factor()) {
                Frame::Draw => cx.notify(),
                Frame::Wait => cx.on_next_frame(window, |this, window, cx| this.follow_frame(window, cx)),
                Frame::Rest => {}
            }
        }
        /// Resuming follow must reveal the selected sentence even when its
        /// paragraph already intersects the viewport and has no word timing.
        fn follow_current_sentence(&mut self) {
            self.follow_manual_suspension.clear();
            self.follow_reading = true;
            if let Some(index) = self.block_for_sentence(self.sentence_index) {
                self.reveal_reading_row(index);
            }
            self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit);
        }
        fn suspend_follow_for_manual_scroll(&mut self) {
            self.follow_reading = false;
            self.follow_manual_suspension.suspend(self.follow_enabled && self.playing);
        }
        fn toggle_follow_reading(&mut self, cx: &mut Context<Self>) {
            let follow = match crate::reading_follow::action(self.follow_enabled, self.follow_reading) {
                crate::reading_follow::FollowAction::Resume => {
                    self.follow_current_sentence();
                    cx.notify();
                    return;
                }
                crate::reading_follow::FollowAction::SetPreference(follow) => follow,
            };
            self.set_follow_preference(follow, cx);
        }
        fn set_follow_preference(&mut self, follow: bool, cx: &mut Context<Self>) {
            if let Err(error) = crate::reading_settings::set_follow_reading(follow) {
                self.status = format!("Could not save follow setting: {error}");
            } else {
                self.follow_enabled = follow;
                if follow {
                    self.follow_current_sentence();
                } else {
                    self.follow_reading = false;
                    self.follow_manual_suspension.clear();
                    self.sentence_reveal.cancel();
                }
            }
            cx.notify();
        }
        fn set_follow_position(&mut self, position: crate::reading_follow::FollowPosition, cx: &mut Context<Self>) {
            if self.follow_position == position { return; }
            match crate::reading_settings::set_follow_position(position) {
                Ok(()) => {
                    self.follow_position = position;
                    if self.follow_reading && self.playing {
                        self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit);
                    }
                }
                Err(error) => self.status = format!("Could not save follow position: {error}"),
            }
            cx.notify();
        }
        fn toggle_background_playback(&mut self, cx: &mut Context<Self>) {
            let next = !self.background_playback;
            match crate::reading_settings::set_background_playback(next) {
                Ok(()) => self.background_playback = next,
                Err(error) => self.status = format!("Could not save background playback: {error}"),
            }
            cx.notify();
        }
        fn persist_progress(&mut self, cx: &mut Context<Self>) -> Option<(String, Progress)> {
            let (Some(id), Some(book)) = (self.book_key.clone(), &self.book) else {
                return None;
            };
            let chapter = &book.chapters[self.chapter];
            let sentence_text = match chapter.sentences.get(self.sentence_index) {
                Some(sentence) => sentence.text.clone(),
                None if chapter.sentences.is_empty() && self.sentence_index == 0 => String::new(),
                None => return None,
            };
            self.last_progress_save = Instant::now();
            let sentence_finished = self.finished_at.as_ref().is_some_and(|(session, c, s)|
                Arc::ptr_eq(session, &self.alive) && *c == self.chapter && *s == self.sentence_index);
            let completed_chapter_ms = crate::reading_progress::chapter_complete(
                reader_epub::speech_cursor::spoken_end(chapter), self.sentence_index, sentence_finished)
                .then(|| self.chapter_clock.at_ms(self.chapter, self.sentence_index)).flatten();
            let progress = Progress { sentence_finished, completed_chapter_ms,
                chapter_id: chapter.id.clone(),
                sentence_index: self.sentence_index,
                sentence_text,
                updated_at_ms: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
            };
            let preview = match self.speech_index.as_ref() {
                Some(index) => ProgressPreview::for_indexed_position(book, index, self.chapter, &progress),
                None => ProgressPreview::for_position(book, self.chapter, &progress),
            };
            self.recent_preview = preview.clone().map(|value| (id.clone(), value));
            if let Some(value) = preview.as_ref() { self.card_previews.insert(id.clone(), value.clone()); }
            else { self.card_previews.remove(&id); }
            self.preview_epoch.cancel();
            let library = self.library.clone();
            let save_order = self.save_order.clone();
            let snapshot = (id.clone(), progress.clone());
            let version = {
                let Ok(mut revisions) = save_order.1.lock() else {
                    return None;
                };
                let version = revisions.entry(id.clone()).or_default();
                *version = version.wrapping_add(1);
                *version
            };
            let save_id = id.clone();
            let title = book.title.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move {
                    let _guard = save_order.0.lock().map_err(|_| "progress save lock poisoned".to_string())?;
                    let current = save_order.1.lock().map_err(|_| "progress revision lock poisoned".to_string())?
                        .get(&id).copied();
                    if current != Some(version) { return Ok(false); }
                    library.set_progress_with_preview(&id, progress, preview)?;
                    Ok::<bool, String>(true)
                }).await;
                let _ = this.update(cx, |this, cx| {
                    // A newer save supersedes both success and failure from
                    // this write, even if it was queued while I/O ran.
                    let current = this.save_order.1.lock().ok()
                        .and_then(|revisions| revisions.get(&save_id).copied());
                    if current != Some(version) { return; }
                    match result {
                        Ok(true) => { this.progress_save_errors.remove(&save_id); }
                        Ok(false) => return,
                        Err(error) => {
                            log::warn!("Could not save reading position for {save_id}: {error}");
                            this.progress_save_errors.insert(save_id, title);
                        }
                    }
                    cx.notify();
                });
            }).detach();
            Some(snapshot)
        }
        /// Invalidate audio callbacks before saving a library/picker snapshot,
        /// while retaining a completed sentence across that identity change.
        fn cancel_session_preserving_completion(&mut self) {
            let finished = self.finished_at.as_ref().is_some_and(|(session, chapter, sentence)|
                Arc::ptr_eq(session, &self.alive) && *chapter == self.chapter && *sentence == self.sentence_index);
            crate::poll_gate::cancel_session(&mut self.alive);
            self.finished_at = finished.then(|| (self.alive.clone(), self.chapter, self.sentence_index));
        }
        // The library keeps the header and each row as separate list
        // items so off-screen cards do not create GPUI elements on every frame.
        fn library_list_item(&self, index: usize, entries: &[BookEntry], width: gpui::Pixels, cover_height: gpui::Pixels, compact: bool,
            cx: &mut Context<Self>) -> gpui::AnyElement {
            let palette = self.reading_theme.palette();
            if index == 0 {
                let recent_book = crate::library_recent::most_recent(&self.entries, |entry|
                    entry.progress.as_ref().map(|progress| progress.updated_at_ms)).cloned();
                let recent_preview = recent_book.as_ref().and_then(|entry| {
                    let progress = entry.progress.as_ref()?;
                    self.recent_preview.as_ref().filter(|(id, preview)| id == &entry.id && preview.matches(progress))
                        .map(|(_, preview)| preview.clone())
                });
                let recent_cover = recent_book.as_ref().and_then(|entry|
                    self.recent_cover.as_ref().filter(|(id, _)| id == &entry.id).map(|(_, image)| image.clone()));
                return (div().w(width).flex().flex_col().items_stretch()
                                .px_5()
                                .pt_4().when(compact, |library| library.pt(px(5.)))
                                .when_some(recent_book, |view, entry| {
                                    let resume = entry.clone();
                                    let open = entry.clone();
                                    let entry_for_card = entry.clone();
                                    let resume_id = entry.id.clone();
                                    let open_id = entry.id.clone();
                                    let resume_reader = cx.weak_entity();
                                    let open_reader = cx.weak_entity();
                                    let resume_label = format!("Resume {} with audio", entry.title);
                                    let open_label = format!("Open {} at saved position", entry.title);
                                    let last_read = entry.progress.as_ref().map(|p| {
                                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                                            .unwrap_or_default().as_millis().min(u64::MAX as u128) as u64;
                                        crate::library_recent::relative_time(now, p.updated_at_ms)
                                    });
                                    let cover = div().w(px(64.)).h(px(88.)).flex_shrink_0().rounded_md().overflow_hidden()
                                        .when(compact, |cover| cover.w(px(52.)).h(px(68.)))
                                        .bg(rgb(palette.button)).text_color(rgb(palette.button_text))
                                        .when_some(recent_cover, |cover, image| cover.child(img(image).w_full().h_full().object_fit(gpui::ObjectFit::Cover)))
                                        .when(self.recent_cover.as_ref().is_none_or(|(id, _)| id != &entry.id), |cover|
                                            cover.flex().items_center().justify_center().text_lg().child("N"));
                                    let heading = div().text_sm().text_color(rgb(palette.muted)).child("CONTINUE READING");
                                    let title = div().text_lg().text_color(rgb(palette.text)).child(entry.title);
                                    let progress = recent_preview.map(|preview| {
                                        let percentage = preview.book_percent.map(|percent| percent.min(100));
                                        div().child(div().pt_2().text_sm().text_color(rgb(palette.text))
                                            .when(compact, |label| label.pt_0().text_size(px(15.)).line_height(px(18.)).truncate())
                                            .child(percentage.map_or(preview.chapter_title.clone(), |percent| format!("{} · {}%", preview.chapter_title, percent))))
                                            .when_some(percentage, |row, percent| row.child(percent_progress("continue-book-progress", "Book progress", percent as u8, palette)
                                                .mt_2().w_full().when(compact, |bar| bar.mt(px(3.)))))
                                    });
                                    let details = if compact {
                                        let byline = match (entry.author.is_empty(), last_read) {
                                            (false, Some(time)) => format!("{} · Last read {}", entry.author, time.replacen("Just", "just", 1)),
                                            (true, Some(time)) => format!("Last read {}", time.replacen("Just", "just", 1)),
                                            (_, None) => entry.author,
                                        };
                                        div().flex_1().min_w_0().flex().items_center().gap(px(10.)).child(cover)
                                            .child(div().flex_1().min_w_0()
                                                .child(heading.text_size(px(13.)).line_height(px(16.)).truncate())
                                                .child(title.text_size(px(18.)).line_height(px(20.)).truncate())
                                                .child(div().text_color(rgb(palette.muted)).text_size(px(14.)).line_height(px(18.)).truncate().child(byline))
                                                .children(progress))
                                    } else {
                                        div().child(heading)
                                            .child(div().flex().flex_row().gap_3().pt_2().child(cover)
                                                .child(div().flex_1().min_w_0().child(title)
                                                    .child(div().text_sm().text_color(rgb(palette.muted)).child(entry.author))))
                                            .children(progress)
                                            .when_some(last_read, |card, time| card.child(div().pt_2().text_sm().text_color(rgb(palette.muted)).child(format!("Last read {}", time.replacen("Just", "just", 1)))))
                                    };
                                    let card_entry = entry_for_card;
                                    view.child(div().id("continue-reading").mb_4().p_4().rounded_md().bg(rgb(palette.bar))
                                        .when(compact, |card| card.mb_2().p(px(10.)).flex().items_center().gap(px(12.)))
                                        .child(div().id("continue-details").when(compact, |details| details.flex_1().min_w_0()).child(details)
                                            .on_click(cx.listener(move |this, _, _, cx| this.load_book(card_entry.clone(), false, cx))))
                                        .child(div().flex().flex_row().gap_3().pt_3()
                                            .when(compact, |actions| actions.pt_0().w(px(192.)).flex_shrink_0().gap(px(8.)).text_size(px(16.)))
                                            .child(div().id("continue-resume").flex_1().min_w_0().min_h(px(48.)).px_2().rounded_md()
                                                .when(compact, |button| button.px(px(5.)))
                                                .role(gpui::Role::Button).focusable().aria_label(resume_label).aria_disabled(self.removing)
                                                .flex().items_center().justify_center().bg(rgb(palette.button)).text_color(rgb(palette.button_text))
                                                .child("Resume")
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = resume_reader.update(cx, |this, cx| this.open_accessible_library_book(&resume_id, true, cx));
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| this.load_book(resume.clone(), true, cx))))
                                            .child(div().id("continue-open").flex_1().min_w_0().min_h(px(48.)).px_2().rounded_md()
                                                .when(compact, |button| button.px(px(5.)))
                                                .role(gpui::Role::Button).focusable().aria_label(open_label).aria_disabled(self.removing)
                                                .flex().items_center().justify_center().text_color(rgb(palette.accent))
                                                .child("Open book")
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = open_reader.update(cx, |this, cx| this.open_accessible_library_book(&open_id, false, cx));
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| this.load_book(open.clone(), false, cx))))))
                                })
                                .when_some(self.app_update.as_ref().filter(|update| update.waits_for_tap() && !update.local_build())
                                    .and_then(|update| update.action()), |view, action| view.child(
                                        div().id("library-app-update").min_h(px(48.)).mb_3().px_4().rounded_md().flex().items_center().justify_between()
                                            .bg(rgb(palette.bar)).text_sm().role(gpui::Role::Button).focusable()
                                            .aria_label(format!("A new version is ready. {action}"))
                                            .child("A new version is ready")
                                            .child(div().text_color(rgb(palette.accent)).child(action))
                                            .on_click(cx.listener(|this, _, _, cx| this.act_on_app_update(cx)))))
                                .when(entries.is_empty() && !self.loading, |view| view.child(div().py_4().flex().flex_col().gap_2()
                                    .child(div().text_lg().text_color(rgb(palette.text)).child("Listen to your books"))
                                    .child(div().text_sm().text_color(rgb(palette.muted))
                                        .child("Narrator reads EPUB books aloud and highlights each word. Add a book from this phone, or share one to Narrator from another app."))
                                    .child(div().text_sm().text_color(rgb(palette.muted)).child("Everything stays on this phone."))))
                                .child(div()
                                    .when(compact, |actions| actions.flex().items_center().gap_3())
                                    .child(div().id("open").min_h(px(52.)).rounded_md()
                                        .when(compact, |button| button.min_h(px(48.)).flex_1())
                                        .when(!compact, |button| button.w_full())
                                        .role(gpui::Role::Button).focusable().aria_label(if self.loading { "Cancel opening" } else { "Add an EPUB" })
                                        .flex().items_center().justify_center().bg(rgb(palette.button)).text_color(rgb(palette.button_text))
                                        .child(if self.loading { "Cancel opening" } else { "Add an EPUB" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.loading { this.cancel_loading(); this.refresh_recent_preview(cx); cx.notify(); }
                                            else { this.open(cx); }
                                        })))
                                    .child(div().id("import-backup")
                                        .role(gpui::Role::Button).focusable().aria_label("Restore a backup")
                                        .when(compact, |button| button.min_h(px(48.)).flex_1().flex().items_center().justify_center())
                                        .when(!compact, |button| button.py_3())
                                        .text_color(rgb(palette.accent)).child("Restore a backup")
                                        .on_click(cx.listener(|this, _, _, cx| this.import_backup(cx)))))
                                .when(!entries.is_empty(), |view| view.child(div().pt_3().pb_2().text_sm()
                                    .when(compact, |heading| heading.pt(px(4.)).pb(px(4.)).text_xs().line_height(px(16.)))
                                    .text_color(rgb(palette.muted)).child("YOUR LIBRARY")))).into_any_element();
            }
            let Some(books) = entries.chunks(self.library_columns).nth(index - 1) else {
                return div().px_5().pb_8()
                    .when(!self.loading && !self.status.is_empty(), |footer| footer.child(div().pt_2().text_color(rgb(palette.muted)).child(self.status.clone())))
                    .when_some(self.app_update.as_ref(), |footer, update| footer.child(
                        div().id("library-version").min_h(px(48.)).pt_2().flex().items_center().justify_center().text_sm()
                            .text_color(rgb(palette.muted)).role(gpui::Role::Button).focusable()
                            .aria_label(format!("Narrator {}. Opens About", update.version))
                            .child(format!("Narrator {}", update.version))
                            .on_click(cx.listener(|this, _, _, cx| this.open_about(cx)))))
                    .into_any_element();
            };
            let library_cover_height = cover_height;
            (div().w(width).flex().flex_row().items_start().gap_3().children(books.iter().cloned().map(|entry| {
                                        let id = entry.id.clone();
                                        let pending = self.remove_pending.as_deref() == Some(id.as_str());
                                        let request_id = id.clone();
                                        let accessible_open_id = id.clone();
                                        let accessible_request_id = id.clone();
                                        let accessible_open_reader = cx.weak_entity();
                                        let accessible_reader = cx.weak_entity();
                                        let confirm_id = id.clone();
                                        let cover = self.library_covers.get(&id).cloned();
                                        let fallback = entry.title.clone();
                                        let title = entry.title.clone();
                                        let author = entry.author.clone();
                                        let open_label = format!("Open {}, by {}", entry.title, entry.author);
                                        let remove_label = format!("Remove {}", entry.title);
                                        let confirm_label = format!("Confirm removal of {}", entry.title);
                                        let title_entry = entry.clone();
                                        let progress = entry.progress.as_ref().and_then(|saved| self.card_previews.get(&id)
                                            .filter(|preview| preview.matches(saved)).and_then(|preview| preview.book_percent))
                                            .map(|percent| percent.min(100)).filter(|percent| *percent > 0);
                                        div().flex_1().min_w_0().flex().flex_col().pb_4()
                                            .child(div().id(id.clone()).relative().w_full().h(library_cover_height).rounded_md().overflow_hidden()
                                                .role(gpui::Role::Button).focusable().aria_label(open_label).aria_disabled(self.removing)
                                                .bg(rgb(palette.bar)).text_color(rgb(palette.text))
                                                .when(compact, |card| card.h(px(56.)).flex().items_center().gap_2().px_2()
                                                    .when_some(cover.clone(), |card, image| card.child(img(image)
                                                        .w(px(32.)).h(px(44.)).flex_shrink_0().rounded_sm().object_fit(gpui::ObjectFit::Cover)))
                                                    .child(div().flex_1().min_w_0()
                                                        .child(div().text_sm().truncate().child(title.clone()))
                                                        .child(div().text_xs().truncate().text_color(rgb(palette.muted)).child(author.clone()))))
                                                .when_some(cover.clone().filter(|_| !compact), |card, image| card.child(img(image).w_full().h_full().object_fit(gpui::ObjectFit::Cover)))
                                                .when(!compact && cover.is_none(), |card| card.flex().items_center().justify_center().p_3()
                                                    .child(div().w_full().min_w_0().text_center().text_sm().child(fallback)))
                                                .when_some(progress, |card, percent| card.child(
                                                    div().absolute().bottom_0().left_0().w_full().h(px(3.)).bg(rgb(0x262626))
                                                        .child(div().h_full().w(gpui::relative(percent as f32 / 100.)).bg(rgb(palette.accent)))))
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = accessible_open_reader.update(cx, |this, cx|
                                                        this.open_accessible_library_book(&accessible_open_id, false, cx));
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| this.load_book(entry.clone(), false, cx))))
                                            .when(!compact, |card| card
                                                .child(div().id(format!("book-title-{id}")).pt_2().text_sm().text_color(rgb(palette.text)).child(title)
                                                    .on_click(cx.listener(move |this, _, _, cx| this.load_book(title_entry.clone(), false, cx))))
                                                .child(div().text_sm().text_color(rgb(palette.muted)).child(author)))
                                            .when(!pending, |card| card.child(div().id(format!("remove-book-{id}"))
                                                .role(gpui::Role::Button).focusable().aria_label(remove_label).aria_disabled(self.removing)
                                                .min_h(px(48.)).flex().items_center().text_xs().text_color(rgb(palette.muted)).child("Remove")
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = accessible_reader.update(cx, |this, cx| this.request_book_removal(&accessible_request_id, true, cx));
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| this.request_book_removal(&request_id, false, cx)))))
                                            .when(pending, |card| card.child(div().flex().flex_col().gap_2().text_sm()
                                                .child("Remove this book and its saved reading position?")
                                                .child(div().id(format!("confirm-remove-{confirm_id}")).min_h(px(48.)).flex().items_center()
                                                    .role(gpui::Role::Button).focusable().aria_label(confirm_label).aria_disabled(self.removing)
                                                    .child("Remove book")
                                                    .on_click(cx.listener(move |this, _, _, cx| this.remove_book(confirm_id.clone(), cx))))
                                                .child(div().id("cancel-remove").min_h(px(48.)).flex().items_center().child("Cancel")
                                                    .role(gpui::Role::Button).focusable().aria_label("Cancel removal").aria_disabled(self.removing)
                                                    .on_click(cx.listener(|this, _, _, cx| { this.remove_pending = None; this.invalidate_library_layout(); cx.notify(); })))))
                                    })).children((books.len()..self.library_columns).map(|_| div().flex_1()))).px_5().into_any_element()
        }
        fn invalidate_library_layout(&self) {
            self.library_list.remeasure_items(0..self.library_list.item_count());
        }
        fn sync_library_rows(&mut self, columns: usize) {
            let books = self.entries.len();
            let item_count = books.div_ceil(columns) + 2;
            let old_count = self.library_list.item_count();
            if self.library_columns != columns {
                let top_row = crate::library_grid::resized_row(
                    self.library_list.logical_scroll_top().item_ix, self.library_columns, columns, books,
                );
                self.library_columns = columns;
                self.library_list.reset(item_count);
                self.library_list.scroll_to(gpui::ListOffset { item_ix: top_row, offset_in_item: px(0.) });
            } else if old_count != item_count {
                // Keep the scroll anchor on catalog edits. The final item is the status footer.
                if item_count > old_count {
                    self.library_list.splice(old_count - 1..old_count - 1, item_count - old_count);
                } else {
                    self.library_list.splice(item_count - 1..old_count - 1, 0);
                }
                self.invalidate_library_layout();
            }
        }
        fn request_book_removal(&mut self, id: &str, reveal: bool, cx: &mut Context<Self>) {
            if self.removing || self.book.is_some() { return; }
            // Resolve the current row, since the library can be reordered
            // while an accessibility action is in flight.
            let Some(position) = sorted_library(&self.entries).iter().position(|entry| entry.id == id) else { return; };
            self.remove_pending = Some(id.to_owned());
            self.invalidate_library_layout();
            if reveal {
                self.library_list.scroll_to(gpui::ListOffset {
                    item_ix: crate::library_grid::book_row(position, self.library_columns), offset_in_item: px(0.),
                });
            }
            cx.notify();
        }
        fn cancel_library_work(&mut self) {
            if let Some(alive) = self.library_cover_alive.take() { alive.store(false, Ordering::Release); }
            self.library_cover_epoch.cancel();
            self.library_cover_ids.clear();
        }
        fn refresh_library_covers(&mut self, cx: &mut Context<Self>) {
            if self.book.is_some() { return; }
            let start = crate::library_grid::cover_start(
                self.library_list.logical_scroll_top().item_ix, self.library_columns, self.entries.len());
            let entries: Vec<_> = sorted_library(&self.entries).into_iter().skip(start)
                .take(crate::library_grid::COVER_WINDOW).collect();
            let ids: Vec<_> = entries.iter().map(|entry| entry.id.clone()).collect();
            if self.library_cover_ids == ids { return; }
            self.cancel_library_work();
            let alive = Arc::new(AtomicBool::new(true));
            self.library_cover_alive = Some(alive.clone());
            self.library_cover_ids = ids.clone();
            self.library_covers.retain(|id, _| ids.contains(id));
            let epoch = self.library_cover_epoch.begin();
            let missing: Vec<_> = entries.into_iter().filter_map(|entry| {
                let needs_cover = !self.library_covers.contains_key(&entry.id);
                (needs_cover || entry.progress.is_some()).then_some((entry, needs_cover))
            }).collect();
            let library = self.library.clone();
            let gate = self.cover_busy.clone();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    let keep = this.update(cx, |this, cx| {
                        if !this.library_cover_epoch.is_current(epoch) { return false; }
                        if this.book.is_some() || this.loading { this.cancel_library_work(); return false; }
                        let next = crate::library_grid::cover_start(
                            this.library_list.logical_scroll_top().item_ix, this.library_columns, this.entries.len());
                        if next != start { this.refresh_library_covers(cx); cx.notify(); return false; }
                        true
                    }).unwrap_or(false);
                    if !keep { break; }
                }
            }).detach();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(800)).await;
                for (entry, needs_cover) in missing {
                    let permit = loop {
                        let active = this.update(cx, |this, _| {
                            if !this.library_cover_epoch.is_current(epoch) { return false; }
                            if this.book.is_some() || this.loading {
                                this.cancel_library_work();
                                return false;
                            }
                            true
                        }).unwrap_or(false);
                        if !active { return; }
                        if let Some(permit) = crate::cover_gate::Permit::try_acquire(gate.clone()) { break permit; }
                        cx.background_executor().timer(Duration::from_millis(100)).await;
                    };
                    let id = entry.id.clone();
                    let library = library.clone();
                    let item_alive = alive.clone();
                    let (image, preview) = cx.background_executor().spawn(async move {
                        let _permit = permit;
                        if !item_alive.load(Ordering::Acquire) { return (None, None); }
                        // Keep optional background parsing bounded. Larger or
                        // unusually expanded books are handled when opened.
                        let preview = library.backfill_preview_bounded_and_cancel(&entry, 8 * 1024 * 1024, 16 * 1024 * 1024,
                            &|| !item_alive.load(Ordering::Acquire)).ok().flatten();
                        if !item_alive.load(Ordering::Acquire) { return (None, None); }
                        let image = (|| {
                        if !needs_cover { return None; }
                        let bytes = match library.read_cover_thumbnail(&entry.id).ok().flatten() {
                            Some(bytes) => Some(bytes),
                            None => {
                                let thumbnail = match entry.format {
                                    BookFormat::Epub => audio::epub_cover_thumbnail(&library, &entry.id),
                                    BookFormat::ParsedJson => {
                                        #[derive(serde::Deserialize)]
                                        struct CoverOnly { cover: Option<String> }
                                        let data = library.read_book_bounded(&entry.id, 32 * 1024 * 1024).ok()?;
                                        serde_json::from_slice::<CoverOnly>(&data).ok().and_then(|book| book.cover)
                                            .and_then(|cover| audio::cover_thumbnail(&cover))
                                    }
                                }?;
                                let _ = library.store_cover_thumbnail(&entry.id, &thumbnail);
                                Some(thumbnail)
                            }
                        }?;
                        Some(Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes)))
                        })();
                        (image, preview)
                    }).await;
                    let _ = this.update(cx, |this, cx| {
                        if this.library_cover_epoch.is_current(epoch) && (this.book.is_some() || this.loading) {
                            this.cancel_library_work();
                            return;
                        }
                        if this.library_cover_epoch.is_current(epoch) && this.book.is_none()
                            && this.entries.iter().any(|entry| entry.id == id) {
                            if let Some(image) = image { this.library_covers.insert(id.clone(), image); cx.notify(); }
                            if let Some(preview) = preview.filter(|preview| this.entries.iter().any(|entry|
                                entry.id == id && entry.progress.as_ref().is_some_and(|progress| preview.matches(progress)))) {
                                this.card_previews.insert(id.clone(), preview.clone());
                                if crate::library_recent::most_recent(&this.entries, |entry| entry.progress.as_ref().map(|p| p.updated_at_ms))
                                    .is_some_and(|entry| entry.id == id) {
                                    this.preview_epoch.cancel();
                                    this.recent_preview = Some((id, preview));
                                }
                                cx.notify();
                            }
                        }
                    });
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                }
            }).detach();
        }

        fn refresh_recent_cover(&mut self, cx: &mut Context<Self>) {
            if self.book.is_some() { return; }
            let id = crate::library_recent::most_recent(&self.entries, |entry|
                entry.progress.as_ref().map(|progress| progress.updated_at_ms)).map(|entry| entry.id.clone());
            if id.is_none() {
                self.cover_epoch.cancel();
                self.cover_attempt = None;
                self.recent_cover = None;
                return;
            }
            if id.as_ref().is_some_and(|id| self.recent_cover.as_ref().is_some_and(|(key, _)| key == id)) {
                self.cover_attempt = id;
                return;
            }
            if self.cover_attempt == id { return; }
            self.cover_epoch.cancel();
            self.cover_attempt = id.clone();
            self.recent_cover = None;
            let Some(id) = id else { return; };
            let epoch = self.cover_epoch.begin();
            let library = self.library.clone();
            cx.spawn(async move |this, cx| {
                let request_id = id.clone();
                let result = cx.background_executor().spawn(async move {
                    library.read_cover_thumbnail(&request_id).map(|bytes| bytes.map(|bytes|
                        Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes))))
                }).await;
                let _ = this.update(cx, |this, cx| {
                    if !this.cover_epoch.is_current(epoch) || this.book.is_some() { return; }
                    let current = crate::library_recent::most_recent(&this.entries, |entry|
                        entry.progress.as_ref().map(|progress| progress.updated_at_ms));
                    if !current.is_some_and(|entry| entry.id == id) { return; }
                    match result {
                        Ok(image) => this.recent_cover = image.map(|image| (id, image)),
                        Err(error) => log::warn!("Could not load cover thumbnail: {error}"),
                    }
                    cx.notify();
                });
            }).detach();
        }

        fn schedule_recent_cover(&mut self, id: String, book: Arc<Book>, cx: &mut Context<Self>) {
            if book.cover.is_none() { return; }
            let library = self.library.clone();
            let gate = self.cover_busy.clone();
            cx.spawn(async move |this, cx| {
                // Give a quick return-to-reading action priority over thumbnail work.
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let ready = this.update(cx, |this, _| {
                    !this.loading && this.book.is_none() && crate::library_recent::most_recent(&this.entries, |entry|
                        entry.progress.as_ref().map(|p| p.updated_at_ms)).is_some_and(|entry| entry.id == id)
                }).unwrap_or(false);
                if !ready { return; }
                let Some(permit) = crate::cover_gate::Permit::try_acquire(gate) else { return; };
                let key = id.clone();
                let stored = cx.background_executor().spawn(async move {
                    let _permit = permit;
                    if library.read_cover_thumbnail(&key).ok().flatten().is_some() { return true; }
                    let Some(bytes) = book.cover.as_deref().and_then(audio::cover_thumbnail) else { return false; };
                    library.store_cover_thumbnail(&key, &bytes).is_ok()
                }).await;
                if stored {
                    let _ = this.update(cx, |this, cx| {
                        if this.book.is_none() && this.cover_attempt.as_deref() == Some(&id) {
                            this.cover_attempt = None;
                            this.refresh_recent_cover(cx);
                        }
                    });
                }
            }).detach();
        }

        fn refresh_recent_preview(&mut self, cx: &mut Context<Self>) {
            // Progress can change the header and reorder rows; removal can
            // shift cards between rows of different heights.
            self.invalidate_library_layout();
            self.refresh_library_covers(cx);
            self.refresh_recent_cover(cx);
            if self.book.is_some() { return; }
            let card_epoch = self.card_preview_epoch.begin();
            let card_library = self.library.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move { card_library.progress_previews() }).await;
                let _ = this.update(cx, |this, cx| {
                    if !this.card_preview_epoch.is_current(card_epoch) || this.book.is_some() { return; }
                    if let Ok(previews) = result {
                        this.card_previews = this.entries.iter().filter_map(|entry| {
                            let progress = entry.progress.as_ref()?;
                            crate::library_recent::matching_preview(this.card_previews.get(&entry.id), previews.get(&entry.id),
                                |preview| preview.matches(progress))
                                .map(|preview| (entry.id.clone(), preview.clone()))
                        }).collect();
                        cx.notify();
                    }
                });
            }).detach();
            let selected = crate::library_recent::most_recent(&self.entries, |entry|
                entry.progress.as_ref().map(|progress| progress.updated_at_ms))
                .and_then(|entry| entry.progress.clone().map(|progress| (entry.id.clone(), progress)));
            let Some((id, progress)) = selected else {
                self.preview_epoch.cancel();
                self.recent_preview = None;
                return;
            };
            if self.recent_preview.as_ref().is_some_and(|(key, preview)| key == &id && preview.matches(&progress)) { return; }
            self.recent_preview = None;
            let epoch = self.preview_epoch.begin();
            let library = self.library.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move { library.progress_previews() }).await;
                let _ = this.update(cx, |this, cx| {
                    if !this.preview_epoch.is_current(epoch) || this.book.is_some() { return; }
                    let current = crate::library_recent::most_recent(&this.entries, |entry|
                        entry.progress.as_ref().map(|p| p.updated_at_ms));
                    if !current.is_some_and(|entry| entry.id == id && entry.progress.as_ref() == Some(&progress)) { return; }
                    match result {
                        Ok(previews) => this.recent_preview = previews.get(&id)
                            .filter(|preview| preview.matches(&progress)).cloned().map(|preview| (id, preview)),
                        Err(error) => log::warn!("Could not load reading preview: {error}"),
                    }
                    this.library_list.remeasure_items(0..1);
                    cx.notify();
                });
            }).detach();
        }
        fn cancel_loading(&mut self) {
            self.library_notice = None;
            if self.loading {
                self.load_epoch.cancel();
                self.loading = false;
                self.status.clear();
            }
        }
        /// A picker supersedes the startup/library read. If it closes before
        /// that read completed, recover an empty library without replacing the
        /// picker's status or any newer book/import operation.
        fn refresh_empty_library_after_picker(&mut self, cx: &mut Context<Self>) {
            if self.book.is_some() { return; }
            if !self.entries.is_empty() { self.refresh_recent_preview(cx); return; }
            let epoch = self.load_epoch.begin();
            let library = self.library.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move { library.books() }).await;
                let _ = this.update(cx, |this, cx| {
                    if !this.load_epoch.is_current(epoch) || this.book.is_some() || !this.entries.is_empty() { return; }
                    match result {
                        Ok(entries) => this.entries = entries,
                        Err(error) => log::warn!("Could not refresh library after picker: {error}"),
                    }
                    this.refresh_recent_preview(cx);
                    cx.notify();
                });
            }).detach();
        }
        fn show_library(&mut self, cx: &mut Context<Self>) {
            self.leokani_consent = None;
            self.search_epoch.cancel();
            self.search_pager_pending = None;
            self.search_cancel.store(false, Ordering::Relaxed);
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            if self.removing { return; }
            self.cancel_library_work();
            self.set_timeline_drag(None);
            self.remove_pending = None;
            self.cancel_loading();
            self.sentence_reveal.cancel();
            self.cancel_session_preserving_completion();
            let cover_source = self.book_key.clone().zip(self.book.clone());
            let pending = self.persist_progress(cx);
            let pending_revision = pending.as_ref().and_then(|(id, _)| {
                self.save_order.1.lock().ok().and_then(|revisions| revisions.get(id).copied())
            });
            audio::interrupt();
            self.playing = false;
            self.queue_view = crate::queue_state::QueueState::default();
            self.alignment_history.clear();
            self.timeline_details_open = false;
            self.speed_selector_open = false;
            self.playback_recovery = None;
            self.book = None;
            // Returning to the library may reorder books by reading time.
            self.invalidate_library_layout();
            self.speech_index = None;
            self.played_sentences = Arc::new(std::collections::BTreeSet::new());
            self.search_index = None;
            self.page_indicator = Default::default();
            self.search_results.clear();
            self.search_result_focus.clear();
            self.search_open = false;
            self.book_key = None;
            self.active_word = None;
            self.active_timing_source = None;
            self.previous_timing_source = None;
            self.spoken_progress.clear();
            self.previous_word = None;
            self.previous_until = None;
            self.rebuild_blocks(cx);
            // Keep the existing rows responsive while the disk refresh runs.
            crate::pending_progress::overlay(&mut self.entries, pending.clone());
            self.refresh_recent_preview(cx);
            if let Some((id, book)) = cover_source { self.schedule_recent_cover(id, book, cx); }
            self.status = "Choose a book or open an EPUB.".into();
            let epoch = self.load_epoch.begin();
            let library = self.library.clone();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move { library.books() }).await;
                let _ = this.update(cx, |this, cx| {
                    if !this.load_epoch.is_current(epoch) || this.book.is_some() { return; }
                    match result {
                        Ok(mut entries) => {
                            let pending = pending.filter(|(id, _)| this.save_order.1.lock().ok()
                                .is_some_and(|revisions| crate::pending_progress::revision_is_current(&revisions, id, pending_revision)));
                            crate::pending_progress::overlay(&mut entries, pending);
                            this.entries = entries;
                        }
                        Err(error) => this.status = format!("Could not refresh library: {error}"),
                    }
                    this.refresh_recent_preview(cx);
                    cx.notify();
                });
            }).detach();
        }
        fn remove_book(&mut self, id: String, cx: &mut Context<Self>) {
            if self.removing || self.book.is_some() || self.remove_pending.as_deref() != Some(id.as_str()) { return; }
            self.cancel_loading();
            let epoch = self.load_epoch.begin();
            self.remove_pending = None;
            self.invalidate_library_layout();
            self.removing = true;
            self.status = "Removing book…".into();
            let library = self.library.clone();
            let removed_id = id.clone();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let (result, entries) = cx.background_executor().spawn(async move {
                    let result = library.remove(&id);
                    let entries = library.books();
                    if result.is_ok() || entries.as_ref().is_ok_and(|books| books.iter().all(|book| book.id != id)) {
                        audio::remove_saved_speech(&id);
                    }
                    (result, entries)
                }).await;
                let _ = this.update(cx, |this, cx| {
                    this.removing = false;
                    if !this.load_epoch.is_current(epoch) || this.book.is_some() { return; }
                    match entries {
                        Ok(entries) => this.entries = entries,
                        Err(error) => { this.status = format!("Could not refresh library: {error}"); cx.notify(); return; }
                    }
                    this.status = match result {
                        Ok(()) => {
                            this.progress_save_errors.remove(&removed_id);
                            if let Ok(mut revisions) = this.save_order.1.lock() {
                                let revision = revisions.entry(removed_id).or_default();
                                *revision = revision.wrapping_add(1);
                            }
                            "Book removed from library.".into()
                        },
                        Err(error) => {
                            this.library_notice = Some((epoch, LibraryNotice::Remove, import_problem(&error)));
                            String::new()
                        }
                    };
                    this.refresh_recent_preview(cx);
                    cx.notify();
                });
            }).detach();
        }
        fn open_accessible_library_book(&mut self, id: &str, autoplay: bool, cx: &mut Context<Self>) {
            if self.book.is_some() || self.compact_tools_open || self.removing { return; }
            if let Some(entry) = self.entries.iter().find(|entry| entry.id == id).cloned() {
                self.load_book(entry, autoplay, cx);
            }
        }

        fn load_book(&mut self, entry: BookEntry, autoplay: bool, cx: &mut Context<Self>) {
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            if self.removing { return; }
            self.cancel_library_work();
            self.preview_epoch.cancel();
            self.queue_view = crate::queue_state::QueueState::default();
            self.alignment_history.clear();
            self.timeline_details_open = false;
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            { self.cancel_chapter_preload(); }
            self.remove_pending = None;
            self.cancel_loading();
            self.sentence_reveal.cancel();
            crate::poll_gate::cancel_session(&mut self.alive);
            audio::interrupt();
            self.playing = false;
            let library = self.library.clone();
            let load_epoch = self.load_epoch.begin();
            self.loading = true;
            self.status = "Opening book…".into();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let bytes = library.read_book(&entry.id)?;
                        let mut book: Book = match entry.format {
                            BookFormat::Epub => reader_epub::parse_epub(&bytes)?,
                            BookFormat::ParsedJson => serde_json::from_slice(&bytes)
                                .map_err(|e| format!("Invalid stored book: {e}"))?,
                        };
                        if book.chapters.is_empty() {
                            return Err("Book has no readable chapters".to_string());
                        }
                        crate::book_memory::release_chapter_markup(&mut book);
                        let speech_index = reader_epub::speech_cursor::SpeechIndex::with_text_sizes(&book);
                        Ok((entry, book, speech_index))
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if !this.load_epoch.is_current(load_epoch) { return; }
                    this.loading = false;
                    match result {
                        Ok((entry, book, speech_index)) => {
                            let chapter = entry
                                .progress
                                .as_ref()
                                .and_then(|p| {
                                    book.chapters.iter().position(|c| c.id == p.chapter_id)
                                })
                                .unwrap_or_else(|| book.first_linear_chapter());
                            let sentence = entry
                                .progress
                                .as_ref()
                                .map(|p| reader_library::resolve_sentence_progress(&book.chapters[chapter], p))
                                .unwrap_or(0);
                            let finished = entry.progress.as_ref().is_some_and(|progress|
                                progress.finished_at(&book.chapters[chapter], sentence));
                            let completion_ms = entry.progress.as_ref().and_then(|progress|
                                progress.chapter_completion_ms(&book.chapters[chapter], sentence));
                            this.book_key = Some(entry.id);
                            this.chapter = chapter;
                            this.sentence_index = sentence;
                            this.finished_at = finished.then(|| (this.alive.clone(), chapter, sentence));
                            this.played_sentences = Arc::new(std::collections::BTreeSet::new());
                            this.cover_epoch.cancel();
                            this.cover_attempt = None;
                            this.alignment_history.clear();
                            this.queue_view = crate::queue_state::QueueState::default();
                            this.speech_index = Some(speech_index);
                            this.book = Some(Arc::new(book));
                            this.index_book(cx);
                            this.rebuild_blocks(cx);
                            this.chapter_clock.restore_completion(chapter, sentence, completion_ms);
                            this.request_sentence_reveal(crate::sentence_reveal::RevealIntent::OpenChapter);
                            this.status.clear();
                            this.persist_progress(cx);
                            if autoplay { this.toggle_play(cx); }
                        }
                        Err(e) => {
                            this.status.clear();
                            this.library_notice = Some((load_epoch, LibraryNotice::Open, import_problem(&e)));
                            this.refresh_empty_library_after_picker(cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        fn cancel_model_install(&mut self, cx: &mut Context<Self>) {
            if !self.installing || self.install_cancelling { return; }
            audio::cancel_install();
            self.install_cancelling = true;
            self.install_percent = None;
            self.install_status = if self.installing_bundled_sky { "Cancelling Sky setup…" } else { "Cancelling download…" }.into();
            cx.notify();
        }
        fn install_notice_dismissal(&self, cx: &Context<Self>) -> impl Fn(&mut App) + Clone + 'static {
            let revision = self.install_revision;
            let expected = self.install_status.clone();
            let reader = cx.weak_entity();
            move |cx| {
                let _ = reader.update(cx, |this, cx| {
                    if !this.compact_tools_open && !this.installing
                        && this.install_revision == revision && this.install_status == expected {
                        this.install_status.clear();
                        cx.notify();
                    }
                });
            }
        }
        fn preload_offers_word_timing_download(&self) -> bool {
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            { !self.playing && self.chapter_preload_error.is_some_and(crate::playback_status::offers_word_timing_download) }
            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            { false }
        }
        fn word_timing_recovery_button(&self, restart: bool, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
            let book = Arc::downgrade(self.book.as_ref().expect("word timing recovery requires an open book"));
            let chapter = self.chapter;
            let revision = self.install_revision;
            let reader = cx.weak_entity();
            let recover = move |cx: &mut App| {
                let _ = reader.update(cx, |this, cx| {
                    if this.installing || this.install_revision != revision || this.chapter != chapter
                        || this.compact_tools_open || this.search_open || this.speed_selector_open || this.leokani_consent.is_some()
                        || !this.book.as_ref().is_some_and(|current| book.ptr_eq(&Arc::downgrade(current)))
                        || !(crate::playback_status::offers_word_timing_download(&this.status) || this.preload_offers_word_timing_download())
                        || restart != crate::playback_status::timing_install_needs_restart(
                            this.playing, &this.alive, this.timing_installed_during.as_ref()) {
                        return;
                    }
                    if restart {
                        this.seek_and_play(this.chapter, this.sentence_index, true, cx);
                    } else {
                        this.install_voice(false, false, true, cx);
                    }
                });
            };
            let accessible_recover = recover.clone();
            let label = if restart { "Restart playback for word timing" } else { "Download word timing" };
            let id = if restart { "reader-restart-word-timing" } else { "reader-download-word-timing" };
            div().id((id, revision as usize)).min_h(px(48.))
                .flex().items_center().text_color(rgb(self.reading_theme.palette().accent))
                .role(gpui::Role::Button).focusable().aria_label(label).child(label)
                .on_click(move |_, _, cx| recover(cx))
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| accessible_recover(cx))
        }
        fn missing_auto_voice(&self) -> bool {
            use crate::playback_status::offers_voice_install;
            let auto = self.voice == audio::Voice::Auto;
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let preload_missing = self.chapter_preload_error.is_some_and(|status| offers_voice_install(status, auto));
            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let preload_missing = false;
            preload_missing || offers_voice_install(&self.status, auto)
        }
        fn bundled_sky_loading(&self) -> bool {
            matches!(self.bundled_sky_setup, BundledSkySetup::Installing(_))
        }
        fn set_up_bundled_sky(&mut self, start_playback: bool, cx: &mut Context<Self>) -> bool {
            let Some(book) = self.book.as_ref() else { return false; };
            if !cfg!(feature = "experimental-sky") || self.voice != audio::Voice::Auto
                || !matches!(self.bundled_sky_setup, BundledSkySetup::NotAttempted)
                || self.playing || self.installing || self.leokani_consent.is_some() { return false; }
            self.bundled_sky_setup = BundledSkySetup::Installing(start_playback.then(|| BundledSkyPlay {
                book: Arc::downgrade(book), chapter: self.chapter, sentence: self.sentence_index,
                session: self.alive.clone(), stop_generation: audio::service_stop_generation(),
            }));
            self.start_voice_install(false, true, false, cx);
            if !self.installing {
                self.bundled_sky_setup = BundledSkySetup::Attempted;
                return false;
            }
            if self.status == crate::playback_status::NO_VOICE_INSTALLED { self.status.clear(); }
            cx.notify();
            true
        }
        fn install_missing_voice(&mut self, book: &Arc<Book>, chapter: usize, revision: u64, sky: bool, cx: &mut Context<Self>) {
            if !crate::playback_status::missing_voice_action_allowed(self.missing_auto_voice(),
                self.compact_tools_open || self.search_open || self.speed_selector_open || self.leokani_consent.is_some(),
                self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book)), self.chapter == chapter,
                self.installing, self.install_revision, revision)
                || (sky && !cfg!(feature = "experimental-sky")) { return; }
            self.install_voice(!sky, sky, false, cx);
        }
        fn reader_cancel_install_button(&self, label: &'static str, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
            let revision = self.install_revision;
            let reader = cx.weak_entity();
            let cancel = move |cx: &mut gpui::App| {
                let _ = reader.update(cx, |this, cx| {
                    if !this.compact_tools_open && crate::install_progress::cancel_action_allowed(
                        this.installing, this.install_cancelling, this.install_revision, revision,
                    ) {
                        this.cancel_model_install(cx);
                    }
                });
            };
            let accessible_cancel = cancel.clone();
            div().id(format!("reader-cancel-install-{revision}")).min_h(px(48.)).min_w(px(48.))
                .flex().items_center().text_color(rgb(self.reading_theme.palette().accent))
                .role(gpui::Role::Button).focusable().aria_label(label).child(label)
                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| accessible_cancel(cx))
                .on_click(move |_, _, cx| cancel(cx))
        }
        fn missing_voice_actions(&self, cx: &mut Context<Self>) -> gpui::Div {
            let book = self.book.as_ref().expect("voice recovery requires an open book").clone();
            let chapter = self.chapter;
            let revision = self.install_revision;
            let color = self.reading_theme.palette().accent;
            let mut row = div().flex().flex_row().flex_wrap().gap_4().text_color(rgb(color));
            for (id, label, accessible_label, sky) in [("missing-install-leokani", "Install Leokani", "Install Leokani voice", false),
                ("missing-install-sky", "Install Sky", "Install Sky voice", true)] {
                if sky && !cfg!(feature = "experimental-sky") { continue; }
                let click_reader = cx.weak_entity();
                let accessible_reader = click_reader.clone();
                let click_book = book.clone();
                let accessible_book = book.clone();
                row = row.child(div().id(id).min_h(px(48.)).flex().items_center()
                    .role(gpui::Role::Button).focusable().aria_label(accessible_label).child(label)
                    .on_click(move |_, _, cx| { let _ = click_reader.update(cx, |this, cx|
                        this.install_missing_voice(&click_book, chapter, revision, sky, cx)); })
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                        let _ = accessible_reader.update(cx, |this, cx|
                            this.install_missing_voice(&accessible_book, chapter, revision, sky, cx));
                    }));
            }
            row
        }
        fn install_voice(&mut self, leokani: bool, sky: bool, aligner_only: bool, cx: &mut Context<Self>) {
            if self.installing || self.leokani_consent.is_some() { return; }
            if leokani {
                self.set_timeline_drag(None);
                self.leokani_consent_revision = self.leokani_consent_revision.wrapping_add(1);
                self.leokani_consent = Some(self.leokani_consent_revision);
                cx.notify();
                return;
            }
            self.start_voice_install(leokani, sky, aligner_only, cx);
        }
        fn respond_to_leokani_consent(&mut self, revision: u64, accept: bool, cx: &mut Context<Self>) {
            if self.leokani_consent != Some(revision) { return; }
            self.leokani_consent = None;
            if accept && !self.installing {
                self.start_voice_install(true, false, false, cx);
            } else { self.voice_after_install = None; cx.notify(); }
        }
        fn start_voice_install(&mut self, leokani: bool, sky: bool, aligner_only: bool, cx: &mut Context<Self>) {
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            if self.installing {
                return;
            }
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let Some(preload_barrier) = audio::chapter_preload_worker::reserve_installation() else {
                self.install_status = crate::install_progress::RESERVATION_FAILED.into();
                cx.notify();
                return;
            };
            if let Err(error) = audio::begin_install(sky) {
                self.install_status = format!("{}{error}", crate::install_progress::FAILURE_PREFIX);
                cx.notify();
                return;
            }
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let previous_preload = {
                self.cancel_pending_preload();
                self.chapter_preload.take()
            };
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if let Some(handle) = previous_preload.as_ref() { handle.cancel(); }
            self.installing = true;
            self.installing_bundled_sky = sky;
            self.saved_sentences.clear();
            self.saved_aligned.clear();
            self.install_cancelling = false;
            self.install_percent = None;
            self.install_revision = self.install_revision.wrapping_add(1);
            let revision = self.install_revision;
            self.install_status = if aligner_only {
                "Downloading word-timing model…"
            } else if self.bundled_sky_loading() {
                "Setting up bundled Sky…"
            } else if sky {
                "Installing Sky…"
            } else if leokani {
                "Downloading Leokani…"
            } else {
                "Downloading Phonon and alignment model…"
            }
            .into();
            cx.notify();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    let progress = cx.background_executor().spawn(async { audio::install_progress() }).await;
                    let keep_polling = this.update(cx, |this, cx| {
                        if !this.installing || this.install_revision != revision { return false; }
                        if !this.install_cancelling {
                            if let Some(progress) = progress {
                                if this.install_status != progress.message || this.install_percent != progress.percent {
                                    this.install_status = progress.message;
                                    this.install_percent = progress.percent;
                                    cx.notify();
                                }
                            }
                        }
                        true
                    }).unwrap_or(false);
                    if !keep_polling { break; }
                }
            }).detach();
            cx.spawn(async move |this, cx| {
                let (result, timing_files_installed, missing_downloads) = cx
                    .background_executor()
                    .spawn(async move {
                        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        if let Some(handle) = previous_preload {
                            if let Err(error) = handle.cancel_and_wait() {
                                log::warn!("Chapter preload stopped unexpectedly: {error}");
                            }
                        }
                        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        if let Err(error) = preload_barrier.wait() {
                            audio::cancel_install();
                            let _ = audio::install_models(leokani, leokani, sky, aligner_only);
                            return (Err(error.to_string()), audio::word_timing_files_installed(), audio::missing_downloads());
                        }
                        let result = audio::install_models(leokani, leokani, sky, aligner_only);
                        (result, audio::word_timing_files_installed(), audio::missing_downloads())
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.installing = false;
                    this.installing_bundled_sky = false;
                    let pending_play = if let BundledSkySetup::Installing(queued) = &mut this.bundled_sky_setup {
                        let pending_play = queued.take();
                        this.bundled_sky_setup = BundledSkySetup::Attempted;
                        pending_play
                    } else { None };
                    let cancelled = this.install_cancelling;
                    this.install_cancelling = false;
                    this.install_percent = None;
                    this.install_revision = this.install_revision.wrapping_add(1);
                    this.word_timing_installed = Some(timing_files_installed);
                    this.missing_downloads = missing_downloads;
                    let installed = result.is_ok();
                    let chosen = this.voice_after_install.take();
                    if installed && (leokani || sky) && crate::playback_status::offers_voice_install(
                        &this.status, this.voice == audio::Voice::Auto) {
                        this.status.clear();
                    }
                    if installed && aligner_only && this.playing {
                        this.timing_installed_during = Some(this.alive.clone());
                    }
                    this.install_status = match result {
                        Ok(()) if aligner_only && this.playing =>
                            crate::install_progress::TIMING_READY_RESTART.into(),
                        Ok(()) => crate::install_progress::success_message(sky, aligner_only, timing_files_installed).into(),
                        Err(error) if error == "Model installation cancelled" =>
                            if sky { crate::install_progress::SKY_CANCELLED } else { crate::install_progress::DOWNLOAD_CANCELLED }.into(),
                        Err(error) => format!("{}{error}", crate::install_progress::FAILURE_PREFIX),
                    };
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let may_start = audio::chapter_preload_worker::is_foreground();
                    #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let may_start = false;
                    if installed && !cancelled && may_start && pending_play.is_some_and(|queued|
                        Arc::ptr_eq(&this.alive, &queued.session) && this.chapter == queued.chapter
                        && this.sentence_index == queued.sentence && audio::service_stop_generation() == queued.stop_generation
                        && this.book.as_ref().is_some_and(|book| queued.book.ptr_eq(&Arc::downgrade(book)))) {
                        this.toggle_play(cx);
                        return;
                    }
                    if let Some(voice) = chosen.filter(|_| installed && !cancelled) { this.set_voice(voice, cx); }
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    if !this.playing { this.refresh_chapter_preload(cx); }
                    // A probe can load two models and run inference for a long
                    // time. Report installation first and only begin that
                    // optional work after an idle grace period. Playback may
                    // cancel the probe, including between its expensive steps.
                    if installed && !leokani && !sky && !aligner_only && this.voice == audio::Voice::Auto && !this.playing {
                        let idle_session = this.alive.clone();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_secs(3)).await;
                            let still_idle = this.update(cx, |this, _| {
                                crate::poll_gate::is_completed_idle(&this.alive, &idle_session, this.playing)
                                    && this.voice == audio::Voice::Auto && !this.installing
                            }).unwrap_or(false);
                            if still_idle {
                                cx.background_executor().spawn(async move {
                                    if let Err(error) = audio::probe_phonon_idle() {
                                        log::warn!("Idle Phonon probe skipped: {error}");
                                    }
                                }).await;
                            }
                        }).detach();
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
        fn cancel_pending_play(&mut self) {
            if let Some(pending) = self.pending_play.take() { pending.store(false, Ordering::Release); }
        }

        fn toggle_play(&mut self, cx: &mut Context<Self>) {
            tick();
            self.toggle_play_with_buffer(true, cx);
        }

        fn toggle_play_with_buffer(&mut self, allow_startup_buffer: bool, cx: &mut Context<Self>) {
            if self.book.is_some() { self.cancel_loading(); }
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if self.pending_play.is_some() {
                self.cancel_pending_play();
                #[cfg(narrator_fast_cached_start)]
                if self.chapter_preload.as_ref().is_some_and(|handle| handle.retiring()) {
                    // A retired preloader cannot accept more tickets. A
                    // cancelled Play request restores ordinary preparation.
                    self.cancel_chapter_preload();
                    self.refresh_chapter_preload(cx);
                }
                self.status = "Playback cancelled.".into();
                cx.notify();
                return;
            }
            if self.playing {
                // The service may still own the previous job during a restart.
                // Never send a command unless it belongs to this UI session.
                let job = self.active_job.load(Ordering::Acquire);
                if let Some(command) = audio::request_playback(job, self.paused) {
                    self.playback_command.request(command, Instant::now());
                    if let Some(wake) = &self.playback_wake { let _ = wake.force_send(Instant::now()); }
                    self.paused = !self.paused;
                    self.follow_manual_suspension.pause_changed(self.paused, Instant::now());
                    self.finish_estimate = None;
                    if let Some(status) = crate::playback_status::manual_change_status(&self.status, self.paused) {
                        self.status = status.into();
                    }
                    let _ = self.persist_progress(cx);
                } else {
                    // A one-tap change must survive service startup. Replacing
                    // this still-starting session also fences its old worker.
                    // Preserve a requested pause, or restart playing at the
                    // currently selected sentence for a requested resume.
                    let want_paused = !self.paused;
                    self.select_sentence_with_policy(self.chapter, self.sentence_index, SentenceSelection {
                        reveal: true, play: !want_paused, restart_paused: want_paused,
                        ..Default::default()
                    }, cx);
                    return;
                }
                cx.notify();
                return;
            }
            #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
            log::info!("preload_contention play_requested");
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if let Some(book) = self.book.clone() {
                let chapter = book.chapters.get(self.chapter);
                let target = chapter.and_then(|chapter| reader_epub::speech_cursor::next_spoken_sentence_in_chapter(chapter, self.sentence_index));
                #[cfg(feature = "experimental-sky")]
                let next = target.and_then(|index| index.checked_add(1)).and_then(|index|
                    chapter.and_then(|chapter| reader_epub::speech_cursor::next_spoken_sentence_in_chapter(chapter, index)));
                let handoff = target.and_then(|sentence| self.chapter_preload.as_ref().and_then(|handle| {
                    #[cfg(all(narrator_fast_cached_start, feature = "experimental-leokani-early-cache"))]
                    if handle.inventory().preparing().is_some_and(|active|
                        active > sentence && handle.leokani_preparing(&book, self.chapter, active, self.generation_speed).is_some()
                            && handle.retained().is_some_and(|retained| audio::chapter_preload_worker::retained_prefix(
                                sentence, active, |index| retained.contains(&index))))
                        && handle.retire_after_current() {
                        log::info!("early_cache leokani_retirement_requested");
                        return None;
                    }
                    #[cfg(not(feature = "diagnostic-no-leokani-handoff"))]
                    if let Some(preparing) = handle.leokani_preparing_for_play(&book, self.chapter, sentence, self.generation_speed) {
                        #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                        log::info!("preload_contention leokani_handoff sentence={sentence}");
                        return Some((true, preparing));
                    }
                    // Cached audio also needs the voice lock. Give short
                    // or nearly finished synthesis a chance to complete
                    // when the preceding prefix is cached.
                    #[cfg(not(feature = "diagnostic-no-leokani-handoff"))]
                    if let Some((_preparing_sentence, preparing)) = handle.inventory().preparing().and_then(|preparing_sentence|
                        handle.leokani_preparing_for_play(&book, self.chapter, preparing_sentence, self.generation_speed)
                            .map(|preparing| (preparing_sentence, preparing))) {
                        if handle.retained().is_some_and(|retained| audio::chapter_preload_worker::retained_prefix(
                            sentence, _preparing_sentence, |index| retained.contains(&index))) {
                            #[cfg(any(feature = "benchmark-preload-contention", feature = "diagnostic-preload-timing"))]
                            log::info!("preload_contention leokani_prefix_handoff selected={sentence} preparing={_preparing_sentence}");
                            return Some((true, preparing));
                        }
                    }
                    #[cfg(feature = "experimental-sky")]
                    if let Some(preparing) = handle.sky_preparing(&book, self.chapter, sentence, self.generation_speed) {
                        return Some((true, preparing));
                    }
                    // Preserve an in-flight later sentence while a verified
                    // cached prefix is sent to output. The producer stops at
                    // the first cache miss, so it cannot skip an earlier gap.
                    #[cfg(all(narrator_fast_cached_start, narrator_sky_early_cached_start))]
                    if handle.inventory().preparing().is_some_and(|active|
                        active > sentence && handle.sky_preparing(&book, self.chapter, active, self.generation_speed).is_some())
                        && handle.retained().is_some_and(|retained| retained.contains(&sentence))
                        && handle.retire_after_current() {
                            log::info!("early_cache retirement_requested");
                            return None;
                    }
                    // Playback must acquire the same voice lock even when its
                    // first sentence is cached. If the immediate next one is
                    // already using that lock, preserve it too rather than
                    // waiting for it to be discarded and then generating it again.
                    #[cfg(feature = "experimental-sky")]
                    if let Some(preparing) = next.and_then(|next| handle.sky_preparing(&book, self.chapter, next, self.generation_speed)) {
                        if handle.retained().is_some_and(|retained| retained.contains(&sentence)) {
                            return Some((true, preparing));
                        }
                    }
                    handle.aligning(&book, self.chapter, sentence, self.generation_speed).map(|aligning| (false, aligning))
                }));
                if let Some((synthesis, preparing)) = handoff {
                    let pending = Arc::new(AtomicBool::new(true));
                    self.pending_play = Some(pending.clone());
                    let chapter = self.chapter;
                    let sentence = self.sentence_index;
                    let voice = self.voice;
                    let phonon_handoff = voice == audio::Voice::Phonon || self.chapter_preload.as_ref().is_some_and(|handle|
                        handle.matches(&book, chapter, self.generation_speed) && handle.uses_phonon());
                    let speed = self.generation_speed;
                    let old_session = self.alive.clone();
                    let stop_generation = audio::service_stop_generation();
                    self.status = if synthesis { "Finishing prepared speech…" } else { "Finishing word timing…" }.into();
                    cx.notify();
                    cx.spawn(async move |this, cx| {
                        let now = Instant::now();
                        let wait = if synthesis { audio::chapter_preload_worker::HandoffWait::synthesis(now) }
                            else { audio::chapter_preload_worker::HandoffWait::new(now) };
                        while wait.should_wait(pending.load(Ordering::Acquire), preparing(), Instant::now()) {
                            cx.background_executor().timer(Duration::from_millis(20)).await;
                        }
                        let _ = this.update(cx, |this, cx| {
                            let current = this.pending_play.as_ref().is_some_and(|current| Arc::ptr_eq(current, &pending))
                                && pending.load(Ordering::Acquire) && !this.playing && !this.installing
                                && Arc::ptr_eq(&this.alive, &old_session) && this.chapter == chapter
                                && this.sentence_index == sentence && this.voice == voice
                                && crate::generation_speed::same_preparation(phonon_handoff, speed, this.generation_speed)
                                && this.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, &book))
                                && audio::service_stop_generation() == stop_generation;
                            if this.pending_play.as_ref().is_some_and(|current| Arc::ptr_eq(current, &pending)) {
                                this.pending_play = None;
                                if current { this.start_play_with_state(false, allow_startup_buffer, cx); }
                                else { this.status = "Playback cancelled.".into(); cx.notify(); }
                            }
                        });
                    }).detach();
                    return;
                }
            }
            self.start_play_with_state(false, allow_startup_buffer, cx);
        }
        fn follow_presented_chapter(&mut self, chapter: usize) -> bool {
            if self.chapter == chapter { return false; }
            // A held seek targets the previous chapter's track. Restore
            // normal input handling even if its release arrives after this.
            self.set_timeline_drag(None);
            self.chapter = chapter;
            self.presented_chapter_handoff = Some(chapter);
            true
        }
        fn start_play_with_state(&mut self, start_paused: bool, allow_startup_buffer: bool, cx: &mut Context<Self>) {
            if self.bundled_sky_loading() { return; }
            self.playback_recovery = None;
            #[cfg(feature = "experimental-chapter-sleep-gate")]
            {
                let finished = self.finished_at.as_ref().is_some_and(|(session, chapter, sentence)|
                    Arc::ptr_eq(session, &self.alive) && *chapter == self.chapter && *sentence == self.sentence_index);
                let next = self.book.as_ref().filter(|book| finished && book.chapters.get(self.chapter)
                    .is_some_and(|chapter| self.sentence_index.checked_add(1) == Some(reader_epub::speech_cursor::spoken_end(chapter))))
                    .and_then(|book| {
                        crate::sentence_navigation::adjacent_spoken_by(book.chapters.len(), |index| book.chapters[index].sentences.len(), self.chapter, self.sentence_index, true,
                            |chapter| crate::sentence_navigation::candidate_chapter(self.chapter, chapter, book.chapters[chapter].linear),
                            |chapter, sentence| reader_epub::speech_cursor::is_spoken_sentence(&book.chapters[chapter], sentence))
                    });
                if let Some((chapter, sentence)) = next {
                    log::info!("experimental_chapter_resume from_chapter={} from_sentence={} to_chapter={} to_sentence={}",
                        self.chapter, self.sentence_index, chapter, sentence);
                    self.chapter = chapter;
                    self.sentence_index = sentence;
                    self.finished_at = None;
                    self.rebuild_blocks(cx);
                    self.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit);
                }
            }
            #[cfg(narrator_fast_cached_start)]
            let retiring_preload = if self.chapter_preload.as_ref().is_some_and(|handle| handle.retiring()) {
                self.chapter_preload.take()
            } else { None };
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.stop_chapter_preload();
            // Keep the last applicable inventory while the new worker checks
            // the cache. Live queue and output counts still start empty.
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if !cfg!(feature = "reader-chapter-preload") || !self.retained_inventory_scope.covers(self.chapter)
                || !self.retained_inventory_scope.matches_installation(self.install_revision) {
                self.clear_retained_inventory();
            }
            self.observe_alignment_history();
            let Some(book) = self.book.clone() else { return };
            let service_stop_generation = audio::service_stop_generation();
            let sleep_epoch = audio::begin_sleep_session(self.chapter);
            let progress_sink = audio::ProgressSink {
                library: self.library.clone(),
                book: book.clone(),
                key: self.book_key.clone(),
                order: self.save_order.clone(),
                #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                saved_speech: self.saved_speech_for(&book),
            };
            let start_chapter = self.chapter;
            let start_sentence = self.sentence_index;
            let history_book = book.clone();
            let history_revision = self.alignment_history.revision();
            #[cfg(narrator_fast_cached_start)]
            { self.retiring_preparing = retiring_preload.as_ref().and_then(|handle| handle.inventory().preparing())
                .map(|sentence| (start_chapter, sentence)); }
            self.alive = Arc::new(AtomicBool::new(true));
            self.playback_command.reset();
            self.active_job = Arc::new(AtomicU64::new(0));
            let active_job = self.active_job.clone();
            let alive = self.alive.clone();
            #[cfg(narrator_fast_cached_start)]
            if let Some(handle) = retiring_preload {
                let job_alive = alive.clone();
                let inventory = handle.inventory();
                cx.spawn(async move |this, cx| {
                    while job_alive.load(Ordering::Acquire) && !inventory.done() {
                        cx.background_executor().timer(Duration::from_millis(120)).await;
                        let probe = inventory.clone();
                        let preparing = cx.background_executor().spawn(async move { probe.preparing() }).await;
                        let _ = this.update(cx, |this, cx| {
                            if Arc::ptr_eq(&this.alive, &job_alive) && job_alive.load(Ordering::Acquire) {
                                let next = preparing.map(|sentence| (start_chapter, sentence));
                                if this.retiring_preparing != next { this.retiring_preparing = next; cx.notify(); }
                            }
                        });
                    }
                    if !job_alive.load(Ordering::Acquire) { handle.cancel(); }
                    let _ = this.update(cx, |this, cx| {
                        if Arc::ptr_eq(&this.alive, &job_alive) && this.retiring_preparing.take().is_some() { cx.notify(); }
                    });
                }).detach();
            }
            let token = alive.clone();
            let mut timeline_state = audio::TimelineState::default();
            timeline_state.allow_startup_buffer = allow_startup_buffer;
            self.timeline = Arc::new(Mutex::new(timeline_state));
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            if let Ok(mut timeline) = self.timeline.lock() {
                timeline.playback_durations = self.cached_durations.cache_limit_minimums();
            }
            self.playback_voice_loading = None;
            self.startup_buffer = None;
            let timeline = self.timeline.clone();
            let voice = self.voice;
            let generation_speed = self.generation_speed;
            let precise_word_timing = self.precise_word_timing;
            #[cfg(feature = "benchmark")]
            let playback_benchmark_run = crate::benchmark::current_id();
            self.queue_view = crate::queue_state::QueueState::default();
            self.output_ahead.clear();
            self.output_ready.clear();
            self.sleep_warning = None;
            self.sleep_warning_dismissed = false;
            self.estimated_sentence_ms = None;
            self.chapter_clock = crate::pace_estimate::ChapterClock::default();
            let queue_alive = alive.clone();
            let queue_timeline = timeline.clone();
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let queue_book = book.clone();
            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let install_revision = self.install_revision;
            cx.spawn(async move |this, cx| {
                #[cfg(feature = "diagnostic-inventory-checking-delay")]
                cx.background_executor().timer(Duration::from_secs(3)).await;
                #[cfg(feature = "diagnostic-queue-audit")]
                let mut audit_sequence = 0u64;
                let (mut unchanged, mut paused) = (0u32, false);
                while queue_alive.load(Ordering::Acquire) {
                    cx.background_executor().timer(Duration::from_millis(
                        crate::highlight_poll::queue_delay_ms(unchanged, paused))).await;
                    #[cfg(feature = "diagnostic-queue-audit")]
                    let audit_sample = { audit_sequence += 1; audit_sequence };
                    let shared = queue_timeline.clone();
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let book = queue_book.clone();
                    let snapshot = cx.background_executor().spawn(async move {
                        let (queue, pace, sleep_warning, job, voice_loading, startup_buffer) = shared.lock().ok()
                            .map(|timeline| {
                                #[cfg(feature = "diagnostic-queue-audit")]
                                log::info!("queue_audit snapshot job={} sample={audit_sample} queued={} whole={}",
                                    timeline.output_submission.job(), timeline.queue.queued.len(), timeline.queue.whole_queued.len());
                                (timeline.queue.clone(), timeline.pace.average_ms(), timeline.sleep_warning,
                                    timeline.output_submission.job(), timeline.voice_loading, timeline.startup_buffer)
                            })?;
                        if let Some(submitted) = audio::submitted_frames_for_job(job) {
                            if let Ok(mut timeline) = shared.lock() { timeline.output_submission.observe(job, submitted); }
                        }
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        let retained = audio::retained_sentences(&shared, &book);
                        #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                        let retained: Option<std::collections::BTreeSet<(usize, usize)>> = None;
                        Some((queue, pace, retained, sleep_warning, job, voice_loading, startup_buffer))
                    }).await;
                    let Some((snapshot, estimate, retained, sleep_warning, _job, voice_loading, startup_buffer)) = snapshot else { continue; };
                    let Ok(changed) = this.update(cx, |this, cx| {
                        paused = this.paused;
                        if crate::poll_gate::is_live_session(&this.alive, &queue_alive) {
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            let retained_changed = retained.as_ref().is_some_and(|inventory|
                                this.retained_inventory_scope != (RetainedInventoryScope::Book { install_revision })
                                    || inventory.locations != this.retained_sentences || inventory.aligned != this.retained_aligned
                                    || inventory.untimed != this.retained_untimed || inventory.saved != this.saved_sentences
                                    || inventory.saved_aligned != this.saved_aligned
                                    || inventory.durations != this.cached_durations);
                            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            let retained_changed = { let _ = retained; false };
                            let next_sleep_warning = if this.sleep_warning_dismissed { None } else { sleep_warning };
                            if this.queue_view == snapshot && this.estimated_sentence_ms == estimate && !retained_changed
                                && this.sleep_warning == next_sleep_warning && this.playback_voice_loading == voice_loading
                                && this.startup_buffer == startup_buffer { return false; }
                            this.queue_view = snapshot;
                            this.playback_voice_loading = voice_loading;
                            this.startup_buffer = startup_buffer;
                            #[cfg(feature = "diagnostic-queue-audit")]
                            log::info!("queue_audit ui job={_job} sample={audit_sample} chapter={} queued={} whole={}", this.chapter,
                                crate::timeline_runs::count_queued_in_range(&this.queue_view.queued, this.chapter, 0, usize::MAX),
                                crate::timeline_runs::count_keys_in_range(&this.queue_view.whole_queued, this.chapter, 0, usize::MAX));
                            this.estimated_sentence_ms = estimate;
                            this.sleep_warning = next_sleep_warning;
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            if let Some(retained) = retained { this.observe_retained(retained, install_revision); }
                            this.observe_alignment_history();
                            cx.notify();
                        }
                        true
                    }) else { break; };
                    unchanged = if changed { 0 } else { unchanged.saturating_add(1) };
                }
            }).detach();
            let watch_alive = alive.clone();
            let watch_timeline = timeline.clone();
            let command_revision = self.playback_command.handle();
            let command_pending = self.playback_command.pending_handle();
            #[cfg(feature = "benchmark-leokani-primed-observe")]
            let primed_trace = crate::benchmark::trace_run_id();
            #[cfg(feature = "benchmark-leokani-primed-observe")]
            let primed_session = PRIMED_OBSERVE_SESSION.fetch_add(1, Ordering::Relaxed);
            #[cfg(feature = "benchmark-highlight-observe")]
            let highlight_trace = crate::benchmark::trace_run_id().and_then(|id| {
                HIGHLIGHT_OBSERVE_SESSION.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| value.checked_add(1))
                    .ok().map(|session| (id, session))
            });
            let (sample_tx, sample_rx) = async_channel::bounded(1);
            let (earlier_tx, earlier_rx) = async_channel::bounded(1);
            self.playback_wake = Some(earlier_tx.clone());
            let sample_alive = watch_alive.clone();
            let sample_timeline = watch_timeline.clone();
            let sample_job = active_job.clone();
            let sampling_speed = self.playback_sample_speed.clone();
            let executor = cx.background_executor().clone();
            #[cfg(feature = "benchmark-highlight-observe")]
            let poll_trace = highlight_trace.clone();
            #[cfg(not(feature = "reader-adaptive-highlight-poll"))]
            let sample_executor = executor.clone();
            executor.spawn(async move {
                let interval = Duration::from_millis(33);
                let mut poll_at = Instant::now() + interval;
                let mut motion_check = Instant::now() - Duration::from_secs(1);
                let mut motion = false;
                let mut brief_sample = None;
                let mut idle = crate::highlight_poll::IdlePoll::default();
                let mut word_paint_clock = crate::highlight_transition::WordPaintClock::default();
                #[cfg(feature = "benchmark-highlight-observe")]
                let mut poll_summary = (0u64, 0u64, 0u64, 0u64);
                while sample_alive.load(Ordering::Acquire) && !sample_tx.is_closed() {
                    // The default Android timer runs independently of the GPUI looper.
                    #[cfg(feature = "reader-adaptive-highlight-poll")]
                    let timer = async_io::Timer::at(poll_at);
                    #[cfg(not(feature = "reader-adaptive-highlight-poll"))]
                    let timer = sample_executor.timer(poll_at.saturating_duration_since(Instant::now()));
                    match playback_poll_wake(timer, &earlier_rx).await {
                        Ok(Some(earlier)) => { poll_at = poll_at.min(earlier); continue; }
                        Ok(None) => {},
                        Err(_) => break,
                    }
                    if !sample_alive.load(Ordering::Acquire) || sample_tx.is_closed() { break; }
                    #[cfg(feature = "benchmark-highlight-observe")]
                    let poll_started = Instant::now();
                    if motion_check.elapsed() >= Duration::from_millis(500) {
                        motion_check = Instant::now();
                        motion = audio::highlight_animations_enabled();
                    }
                    let sampled_revision = command_revision.load(Ordering::Acquire);
                    let check_command_ack = command_pending.load(Ordering::Acquire);
                    let sample_speed = sampling_speed.load(Ordering::Acquire);
                    let sample_job = sample_job.load(Ordering::Acquire);
                    let sample = (|| {
                        let (frame, visual_frame) = if sample_speed >= 150 {
                            audio::ui_positions_for_job(sample_job)
                                .map_or((None, None), |(confirmed, visual)| (Some(confirmed), Some(visual)))
                        } else {
                            (audio::position_frames_for_job(sample_job), None)
                        };
                        let sampled_at = Instant::now();
                        let command_ack = check_command_ack.then(audio::applied_playback_command).flatten();
                        let paused = frame.and_then(|_| audio::paused());

                        let (frame, word_frame, paused, awaiting_output, current, gap_word, segment, presented, ahead, ready, completed, played, warning, preparation, next_poll_ms) = {
                            // A failed lock is not a valid empty timeline;
                            // retain the previous display until a real sample.
                            let timeline = sample_timeline.lock().ok()?;
                            let output_registered = timeline.submitted_frames != 0 || !timeline.segments.is_empty();
                            let awaiting_output = frame.is_none() && !output_registered;
                            let (frame, paused) = crate::position_sample::ui_sample(frame, paused, output_registered, false)?;
                            let segment_ref = crate::timeline_sample::at_presented_frame(
                                &timeline.segments, frame, |segment| segment.start, |segment| segment.end,
                            );
                            // Word paint follows the smoothed clock within the confirmed output segment.
                            // The chapter, queue and sleep clock consume only confirmed frames.
                            let raw_word_frame = segment_ref.filter(|_| !paused)
                                .map_or(frame, |segment| visual_frame.unwrap_or(frame).clamp(segment.start + 1, segment.end));
                            let fast_segment = segment_ref.filter(|_| !paused && sample_speed >= 150);
                            let scope = fast_segment.map(|s| (sample_job, sampled_revision, sample_speed, s.chapter, s.sentence));
                            let (word_frame, previous) = word_paint_clock.observe(scope, raw_word_frame, sampled_at);
                            let sampled_word = |word: &audio::TimedWord| crate::highlight_transition::SampledWord {
                                chapter: word.chapter, source: word.source.clone(),
                                start: word.start, end: word.end, timing_source: word.timing_source,
                            };
                            let next_word = timeline.words.partition_point(|word| word.start < word_frame);
                            let preceding_word = next_word.checked_sub(1).and_then(|index| timeline.words.get(index));
                            let current = preceding_word.filter(|word| word_frame <= word.end).map(sampled_word);
                            let presented = segment_ref.map(|s| (s.chapter, s.sentence,
                                frame.min(s.end).saturating_sub(s.sentence_start), s.sample_rate));
                            let gap_word = if let Some(s) = fast_segment {
                                let clock = (word_frame, sampled_at);
                                if previous.is_none() { brief_sample = None; }
                                if let Some(word) = current.as_ref() {
                                    brief_sample = crate::highlight_transition::BriefWordSample::new(
                                        word, word_frame, s.sample_rate, sample_speed, sampled_at,
                                    );
                                    None
                                } else {
                                    let preceding = preceding_word.filter(|word| word.chapter == s.chapter
                                        && word.start >= s.sentence_start && word.end <= s.end);
                                    brief_sample = preceding.zip(previous).and_then(|(word, previous)| {
                                        brief_sample.take().filter(|brief| brief.word.start == word.start
                                            && brief.word.end == word.end && brief.word.source == word.source)
                                            .or_else(|| crate::highlight_transition::BriefWordSample::crossed(
                                                &sampled_word(word), previous, clock, s.sample_rate, sample_speed,
                                            ))
                                    });
                                    let gap_end = timeline.words.get(next_word).map_or(s.end, |word| s.end.min(word.start));
                                    brief_sample.as_ref().and_then(|brief|
                                        brief.in_gap(word_frame, gap_end, s.sample_rate, sample_speed, sampled_at))
                                }
                            } else {
                                brief_sample = None;
                                None
                            };
                            let segment = segment_ref.map(|segment| (segment.chapter, segment.sentence, segment.warning));
                            let submitted = timeline.output_submission.prefix(timeline.submitted_frames);
                            let ahead = crate::output_ahead::sentences(frame, submitted,
                                segment.map(|(chapter, sentence, _)| (chapter, sentence)),
                                timeline.segments.iter().map(|s| ((s.chapter, s.sentence), s.start, s.end)));
                            let last = timeline.segments.last().map(|s| ((s.chapter, s.sentence), s.end));
                            let ready = timeline.completion.fully_submitted(frame, submitted, last,
                                |key| timeline.queue.completion_eligible(key));
                            let played_chapter = segment.map_or(start_chapter, |(chapter, _, _)| chapter);
                            let played = timeline.completion.played_in_chapter(played_chapter)
                                .map(|sentences| (played_chapter, sentences));
                            #[cfg(feature = "reader-adaptive-highlight-poll")]
                            let next_poll_ms = crate::highlight_poll::delay_ms(
                                &timeline.words, word_frame, paused,
                                segment_ref.map_or(0, |segment| segment.sample_rate), sample_speed,
                                |word| word.start, |word| word.end,
                            );
                            #[cfg(not(feature = "reader-adaptive-highlight-poll"))]
                            let next_poll_ms = 33;
                            let preparation = (submitted, timeline.startup_buffer.is_some()
                                || (timeline.queue.preparing.is_some() && timeline.voice_loading.is_none()));
                            (frame, word_frame, paused, awaiting_output, current, gap_word, segment, presented, ahead, ready, timeline.completion.snapshot(), played, timeline.warning.clone(), preparation, next_poll_ms)
                        };
                        audio::observe_sleep_frame(sleep_epoch, &sample_alive, frame);
                        let next_poll_at = sampled_at + Duration::from_millis(
                            idle.delay_ms(paused && !check_command_ack, frame, sampled_at, next_poll_ms));
                        Some((next_poll_at, (frame, word_frame, paused, awaiting_output, motion, current, gap_word, segment,
                            presented, ahead, ready, completed, played, warning, preparation, command_ack)))
                    })();
                    #[cfg(feature = "benchmark-highlight-observe")]
                    {
                        let elapsed = poll_started.elapsed().as_micros().min(u64::MAX as u128) as u64;
                        poll_summary.0 = poll_summary.0.saturating_add(1);
                        poll_summary.1 = poll_summary.1.saturating_add(u64::from(sample.is_some()));
                        poll_summary.2 = poll_summary.2.saturating_add(elapsed);
                        poll_summary.3 = poll_summary.3.max(elapsed);
                    }
                    let Some((next_poll_at, sample)) = sample else { poll_at = Instant::now() + interval; continue; };
                    poll_at = next_poll_at;
                    // Keep the latest clock and queue state. A gap can also carry
                    // one recent brief mark with a bounded paint deadline.
                    if sample_tx.force_send((sampled_revision, sample_speed, next_poll_at, sample)).is_err() { break; }
                }
                #[cfg(feature = "benchmark-highlight-observe")]
                if let Some((id, session)) = poll_trace.as_ref() {
                    crate::benchmark::emit_repeated_for(id, "ui_highlight_session", serde_json::json!({
                        "session": session, "phase": "end", "poll_attempts": poll_summary.0,
                        "poll_successes": poll_summary.1, "poll_elapsed_us": poll_summary.2,
                        "poll_max_us": poll_summary.3,
                    }));
                }
            }).detach();
            cx.spawn(async move |this, cx| {
                #[cfg(feature = "benchmark-highlight-observe")]
                let mut highlight_last = None;
                #[cfg(feature = "benchmark-highlight-observe")]
                let mut highlight_count = 0usize;
                #[cfg(feature = "benchmark-highlight-observe")]
                if let Some((id, session)) = highlight_trace.as_ref() {
                    crate::benchmark::emit_repeated_for(id, "ui_highlight_session", serde_json::json!({
                        "session": session, "phase": "start", "chapter": start_chapter,
                        "sentence": start_sentence,
                    }));
                }
                #[cfg(feature = "benchmark-leokani-primed-observe")]
                let mut primed_last = None;
                #[cfg(feature = "benchmark-leokani-primed-observe")]
                let mut primed_count = 0usize;
                #[cfg(feature = "benchmark-leokani-primed-observe")]
                if let Some(id) = primed_trace.as_deref() {
                    crate::benchmark::emit_repeated_for(id, "experimental_primed_ui_session", serde_json::json!({
                        "session": primed_session, "phase": "start", "chapter": start_chapter,
                        "sentence": start_sentence,
                    }));
                }
                let mut completion_seen = Arc::new(std::collections::BTreeSet::new());
                let mut last_sampled_word: Option<crate::highlight_transition::SampledWord> = None;
                let mut last_displayed_word_end = 0;
                let mut brief_word_display: Option<crate::highlight_transition::BriefWordDisplay> = None;
                let mut warning_status = crate::playback_status::WarningStatus::default();
                let mut preparation_wait = crate::playback_status::PreparationWait::default();
                while let Ok((sampled_revision, sample_speed, next_poll_at, sample)) = sample_rx.recv().await {
                    let (frame, word_frame, paused, awaiting_output, motion, current, gap_word, segment, presented, ahead, ready,
                        completed, played, warning, (submitted, preparing), command_ack) = sample;
                    if this
                        .update(cx, |this, cx| {
                            if crate::poll_gate::is_live_session(&this.alive, &watch_alive) {
                                if sample_speed != this.playback_speed
                                    || !this.playback_command.accepts(sampled_revision, command_ack, Instant::now()) {
                                    return;
                                }
                                let paused = if awaiting_output { this.paused } else { paused };
                                let mut changed = this.paused != paused;
                                let audio_waiting = preparation_wait.observe(frame, submitted, paused, preparing, Instant::now());
                                if this.audio_waiting != audio_waiting {
                                    #[cfg(feature = "diagnostic-leokani-inference-threads")]
                                    log::info!("leokani_thread_study waiting active={audio_waiting} frame={frame} submitted={submitted}");
                                    this.audio_waiting = audio_waiting;
                                    changed = true;
                                }
                                let completion_changed = !Arc::ptr_eq(&completion_seen, &completed);
                                if completion_changed {
                                    let played = Arc::make_mut(&mut this.played_sentences);
                                    let before = played.len();
                                    played.extend(completed.iter().copied());
                                    changed |= before != played.len();
                                    if played.len() > 300 {
                                        let (chapter, sentence) = segment.map(|(c, s, _)| (c, s))
                                            .unwrap_or((this.chapter, this.sentence_index));
                                        played.retain(|(c, s)| *c == chapter && s.abs_diff(sentence) <= 100);
                                        changed = true;
                                    }
                                    completion_seen = completed;
                                }
                                // A restarted sentence becomes active again, even if it
                                // had completed in an earlier session.
                                if let Some((chapter, sentence, _)) = segment {
                                    if !completion_seen.contains(&(chapter, sentence))
                                        && this.played_sentences.contains(&(chapter, sentence)) {
                                        Arc::make_mut(&mut this.played_sentences).remove(&(chapter, sentence));
                                        changed = true;
                                    }
                                }

                                if let Some((chapter, sentence, frames, rate)) = presented {
                                    let old_elapsed = this.chapter_clock.elapsed_at_speed(chapter, sentence, this.playback_speed);
                                    let prefix_ms = if this.chapter_clock.in_chapter(chapter) { Some(0) } else {
                                        this.chapter_prefix_ms(chapter, sentence)
                                    };
                                    if let Some(prefix_ms) = prefix_ms {
                                        let clock_changed = this.chapter_clock.observe_stream(chapter, sentence,
                                            prefix_ms, (frames, frame), rate, this.playback_speed);
                                        let new_elapsed = this.chapter_clock.elapsed_at_speed(chapter, sentence, this.playback_speed);
                                        // The wall clock and rate-scaled remaining estimate
                                        // can cross second boundaries on different samples.
                                        changed |= this.timeline_details_open && clock_changed;
                                        if old_elapsed != new_elapsed && this.chapter == chapter && this.sentence_index == sentence {
                                            if let Some(counts) = this.speech_index.as_ref().and_then(|index| index.counts(chapter, sentence)) {
                                                let (start, total) = this.book.as_ref().and_then(|book| book.chapters.get(chapter))
                                                    .map_or((0, sentence), |chapter| (usize::from(
                                                        reader_epub::speech_cursor::first_title_is_duplicate(chapter)), chapter.sentences.len()));
                                                let range = sentence.max(start)..total;
                                                let chapter_audio = this.chapter_durations(chapter, range.clone());
                                                let chapter_left = counts.chapter_total.saturating_sub(counts.chapter_before);
                                                let chapter_pace = this.remaining_pace(chapter, range.clone(), chapter_left, chapter_audio, false);
                                                changed |= chapter_audio.display_changed(chapter_left, chapter_pace,
                                                    this.playback_speed, old_elapsed, new_elapsed);
                                                let known = this.book_durations(chapter, chapter_audio);
                                                let pace = this.remaining_pace(chapter, range, counts.book_remaining, known, true);
                                                changed |= known.has_minimum() || known.display_changed(counts.book_remaining, pace,
                                                    this.playback_speed, old_elapsed, new_elapsed);
                                            }
                                        }
                                    }
                                }
                                if this.output_ahead != ahead {
                                    this.output_ahead = ahead;
                                    changed = true;
                                }
                                if this.output_ready != ready {
                                    this.output_ready = ready;
                                    changed = true;
                                }
                                if this.highlight_motion != motion {
                                    this.highlight_motion = motion;
                                    this.previous_word = None;
                                    this.previous_until = None;
                                    this.active_until = None;
                                    this.highlight_fade_duration = None;
                                    changed = true;
                                }
                                if let Some(status) = crate::playback_status::pause_change_status(
                                    &this.status,
                                    this.paused,
                                    paused,
                                    frame,
                                    segment.is_some(),
                                ) {
                                    this.status = status.into();
                                    changed = true;
                                }
                                if this.paused != paused {
                                    this.finish_estimate = None;
                                    this.follow_manual_suspension.pause_changed(paused, Instant::now());
                                }
                                this.paused = paused;
                                this.follow_manual_suspension.refresh(Instant::now());
                                if let Some(status) = crate::playback_status::started_status(
                                    &this.status,
                                    paused,
                                    frame,
                                    segment.is_some(),
                                ) {
                                    this.status = status.into();
                                    changed = true;
                                }
                                let old_chapter = this.chapter;
                                if let Some((chapter, presented_sentence, _)) = segment {
                                    let selected = (this.chapter == chapter).then_some(this.sentence_index);
                                    let sentence = crate::timeline_sample::selection_after_boundary(
                                        presented_sentence, selected,
                                        completion_seen.contains(&(chapter, presented_sentence)),
                                        audio_waiting && selected.is_some(),
                                        || reader_epub::speech_cursor::next_spoken_sentence_in_chapter(
                                            this.book.as_ref()?.chapters.get(chapter)?,
                                            presented_sentence.checked_add(1)?,
                                        ),
                                    );
                                    if (this.chapter != chapter || this.sentence_index != sentence)
                                        && this.follow_enabled && !this.follow_reading
                                        && this.follow_manual_suspension.advance() {
                                        this.follow_reading = true;
                                        changed = true;
                                    }
                                    if this.chapter != chapter || this.sentence_index != sentence {
                                        this.sentence_reveal.cancel();
                                    }
                                    if this.follow_presented_chapter(chapter) {
                                        this.sentence_index = sentence;
                                        this.rebuild_blocks(cx);
                                        if this.follow_reading {
                                            // A chapter can start with images, and a
                                            // spoken sentence can be below the viewport
                                            // inside a tall row. Put the row in layout
                                            // so the word follower can run; without a
                                            // current word, position the measured sentence.
                                            if let Some(block) = this.block_for_sentence(sentence) {
                                                // This list was just reset, so image-row
                                                // heights are not measured yet. A reveal
                                                // based on their zero-height summaries can
                                                // leave the target row unpainted. Address
                                                // the sentence row directly for this new
                                                // chapter, then refine within the row.
                                                this.list_state.scroll_to(gpui::ListOffset {
                                                    item_ix: block,
                                                    offset_in_item: px(0.),
                                                });
                                            }
                                        }
                                        changed = true;
                                    } else if this.sentence_index != sentence {
                                        // The next paint measures it and glides there.
                                        this.sentence_index = sentence;
                                        changed = true;
                                    }
                                }
                                if completion_changed || old_chapter != this.chapter {
                                    if let Some((chapter, played)) = played.filter(|(chapter, _)| *chapter == this.chapter) {
                                        let total = this.book.as_ref().and_then(|book| book.chapters.get(chapter))
                                            .map_or(0, |chapter| chapter.sentences.len());
                                        changed |= this.alignment_history.observe_played(chapter, total, &played);
                                    }
                                }
                                {
                                    let total = this.book.as_ref().and_then(|book| book.chapters.get(this.chapter))
                                        .map_or(0, reader_epub::speech_cursor::spoken_end);
                                    let key = (this.chapter, this.sentence_index);
                                    let confirmed = completion_seen.contains(&key);
                                    let already_marked = this.finished_at.as_ref().is_some_and(|(session, chapter, sentence)|
                                        Arc::ptr_eq(session, &this.alive) && (*chapter, *sentence) == key);
                                    if !already_marked && crate::reading_progress::chapter_end_during_hold(
                                        paused, audio_waiting, key.1, total, confirmed) {
                                        this.finished_at = Some((this.alive.clone(), key.0, key.1));
                                        changed = true;
                                    }
                                }
                                let sentence_range = segment.and_then(|(chapter, sentence, _)| {
                                    if chapter != this.chapter { return None; }
                                    let length = this.book.as_ref()?.chapters.get(chapter)?.sentences.get(sentence)?.text.len();
                                    crate::sentence_offsets::range(&this.sentence_offsets, sentence, length)
                                });
                                let current = current.filter(|word| crate::timeline_sample::word_in_presented_sentence(
                                    word.chapter, &word.source, segment.map(|(chapter, _, _)| chapter), sentence_range.as_ref()));
                                let previous_sample = last_sampled_word.as_ref().filter(|word| word.chapter == this.chapter)
                                    .map(|word| (&word.source, word.end));
                                changed |= this.spoken_progress.observe(segment.map(|(chapter, sentence, _)| (chapter, sentence)),
                                    sentence_range.clone(), word_frame, current.as_ref().map(|word| (&word.source, word.end)), previous_sample);
                                let now = Instant::now();
                                let recovered = gap_word.as_ref().filter(|gap| current.is_none() && !paused
                                    && crate::timeline_sample::word_in_presented_sentence(
                                        gap.word.chapter, &gap.word.source, segment.map(|(chapter, _, _)| chapter), sentence_range.as_ref(),
                                    )).and_then(|gap| gap.recover(last_displayed_word_end, now).map(|display| (&gap.word, display)));
                                let painted = current.as_ref().or_else(|| recovered.as_ref().map(|(word, _)| *word));
                                if let Some(word) = painted { last_displayed_word_end = last_displayed_word_end.max(word.end); }
                                let active = painted.map(|word| word.source.clone());
                                let active_source = painted.map(|word| word.timing_source);
                                let same_chapter = old_chapter == this.chapter;
                                let hold = brief_word_display.as_ref().filter(|_| {
                                    active.is_none() && !paused && this.playback_speed >= 150 && this.active_word.as_ref().is_some_and(|source|
                                        crate::timeline_sample::word_in_presented_sentence(old_chapter, source,
                                            segment.map(|(chapter, _, _)| chapter), sentence_range.as_ref()))
                                }).and_then(|display| display.deadline_in_gap(word_frame, now));
                                if let Some(until) = hold {
                                    // A real next word takes precedence. If the next sample
                                    // would be later, wake at the end of this visual hold.
                                    if until < next_poll_at { let _ = earlier_tx.force_send(until); }
                                } else if this.active_word != active || this.active_timing_source != active_source || !same_chapter {
                                    brief_word_display = if let Some((_, display)) = recovered {
                                        if let Some(until) = display.deadline_in_gap(word_frame, now).filter(|until| *until < next_poll_at) {
                                            let _ = earlier_tx.force_send(until);
                                        }
                                        Some(display)
                                    } else { current.as_ref().zip(presented)
                                        .and_then(|(word, (_, _, _, rate))| crate::highlight_transition::BriefWordDisplay::new(
                                            word, rate, this.playback_speed, now)) };
                                    let fade = if motion {
                                        current.as_ref().zip(presented).and_then(|(word, (_, _, _, rate))|
                                            crate::highlight_transition::fade_duration(word.end, word_frame, rate, this.playback_speed))
                                    } else { None };
                                    let deadline = fade.and_then(|duration| now.checked_add(duration));
                                    let contiguous = crate::highlight_transition::intervals_touch(
                                        last_sampled_word.as_ref(), current.as_ref(), &this.active_word,
                                    );
                                    this.previous_word =
                                        crate::highlight_transition::previous_for_change(
                                            &this.active_word,
                                            &active,
                                            same_chapter,
                                            deadline.is_some(),
                                            contiguous,
                                        );
                                    this.previous_timing_source = this.previous_word.as_ref().and(this.active_timing_source);
                                    this.previous_until =
                                        this.previous_word.as_ref().and(deadline);
                                    this.active_word = active;
                                    this.active_timing_source = active_source;
                                    this.active_until = deadline;
                                    this.highlight_fade_duration = fade;
                                    this.highlight_revision =
                                        this.highlight_revision.wrapping_add(1);
                                    changed = true;
                                }
                                last_sampled_word = current;
                                #[cfg(feature = "benchmark-highlight-observe")]
                                if frame != 0 && highlight_count < 128 {
                                    let spoken = this.spoken_progress.range();
                                    let observed = (this.chapter, this.sentence_index, this.active_word.clone(), spoken.clone(), paused);
                                    if highlight_last.as_ref() != Some(&observed) {
                                        if let Some((id, session)) = highlight_trace.as_ref() {
                                            // These values come from the same background sample
                                            // accepted by the UI above. This is state telemetry,
                                            // not a claim that pixels or sound were presented.
                                            let word = last_sampled_word.as_ref();
                                            crate::benchmark::emit_repeated_for(id, "ui_highlight_observation", serde_json::json!({
                                                "session": session, "frame": frame, "paused": paused,
                                                "chapter": this.chapter, "sentence": this.sentence_index,
                                                "observed_segment": segment.map(|(chapter, sentence, _)| [chapter, sentence]),
                                                "source_start": this.active_word.as_ref().map(|range| range.start),
                                                "source_end": this.active_word.as_ref().map(|range| range.end),
                                                "timing_source": this.active_timing_source.map(|source| match source {
                                                    crate::highlight_transition::TimingSource::Model => "model",
                                                    crate::highlight_transition::TimingSource::Alignment => "alignment",
                                                }),
                                                "spoken_start": spoken.as_ref().map(|range| range.start),
                                                "spoken_end": spoken.as_ref().map(|range| range.end),
                                                "word_start_frame": word.map(|word| word.start),
                                                "word_end_frame": word.map(|word| word.end),
                                            }));
                                            highlight_count += 1;
                                            highlight_last = Some(observed);
                                        }
                                    }
                                }
                                if let Some(status) = warning_status.update(
                                    &this.status,
                                    warning.as_deref(),
                                    segment.and_then(|(_, _, warning)| warning),
                                    paused,
                                    frame,
                                    segment.is_some(),
                                ) {
                                    this.status = status;
                                    changed = true;
                                }
                                #[cfg(feature = "benchmark-leokani-primed-observe")]
                                if frame != 0 && primed_count < 128 {
                                    let snapshot = (this.chapter, this.sentence_index, this.active_word.clone(), paused);
                                    if primed_last.as_ref() != Some(&snapshot) {
                                        let bounds = watch_timeline.lock().ok().and_then(|timeline| {
                                            crate::timeline_sample::at_presented_frame(&timeline.words, frame, |word| word.start, |word| word.end)
                                                .filter(|word| word.chapter == this.chapter && this.active_word.as_ref() == Some(&word.source))
                                                .map(|word| (word.start, word.end))
                                        });
                                        if let Some(id) = primed_trace.as_deref() {
                                            crate::benchmark::emit_repeated_for(id, "experimental_primed_ui_observed", serde_json::json!({
                                                "session": primed_session, "frame": frame, "paused": paused,
                                                "chapter": this.chapter, "sentence": this.sentence_index,
                                                "observed_segment": segment.map(|(chapter, sentence, _)| [chapter, sentence]),
                                                "source_start": this.active_word.as_ref().map(|word| word.start),
                                                "source_end": this.active_word.as_ref().map(|word| word.end),
                                                "word_start_frame": bounds.map(|(start, _)| start),
                                                "word_end_frame": bounds.map(|(_, end)| end),
                                            }));
                                            primed_count += 1;
                                            primed_last = Some(snapshot);
                                        }
                                    }
                                }
                                if changed {
                                    cx.notify();
                                }
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                    // Leave the render loop a turn if a new sample arrived
                    // while we were applying this one.
                    if !sample_rx.is_empty() {
                        cx.background_executor().timer(Duration::from_millis(1)).await;
                    }
                }
                #[cfg(feature = "benchmark-leokani-primed-observe")]
                if let Some(id) = primed_trace.as_deref() {
                    crate::benchmark::emit_repeated_for(id, "experimental_primed_ui_session", serde_json::json!({
                        "session": primed_session, "phase": "end",
                    }));
                }
            })
            .detach();
            let (finished_queue_tx, finished_queue_rx) = async_channel::bounded(1);
            let late_history_book = Arc::downgrade(&history_book);
            cx.spawn(async move |this, cx| {
                let Ok(queue) = finished_queue_rx.recv().await else { return; };
                let _ = this.update(cx, |this, cx| {
                    let Some(book) = this.book.as_ref().filter(|book|
                        std::sync::Weak::ptr_eq(&Arc::downgrade(book), &late_history_book)) else { return; };
                    if this.chapter != start_chapter { return; }
                    let Some(total) = book.chapters.get(start_chapter).map(|chapter| chapter.sentences.len()) else { return; };
                    if this.alignment_history.observe_if_current(history_revision, start_chapter, total, &queue) { cx.notify(); }
                });
            }).detach();
            self.playing = true;
            self.audio_waiting = false;
            if self.follow_enabled { self.follow_current_sentence(); }
            self.paused = start_paused;
            self.status = if start_paused { "Paused." } else { "Loading voice…" }.into();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let finish_timeline = timeline.clone();
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        let finish_book = progress_sink.book.clone();
                        let result = audio::play(
                            start_chapter,
                            start_sentence,
                            start_paused,
                            token,
                            active_job,
                            timeline,
                            voice,
                            generation_speed,
                            precise_word_timing,
                            progress_sink,
                            sleep_epoch,
                            service_stop_generation,
                            finished_queue_tx,
                            #[cfg(feature = "benchmark")]
                            playback_benchmark_run,
                        );
                        let (final_position, final_clock, failed_position, final_queue, final_completed, final_played, final_sleep_warning, unpronounceable) = finish_timeline.lock().ok().map(|state| {
                            let completed = state.completion.snapshot();
                            let last = state.segments.last();
                            let last_range = last.map(|s| (s.chapter, s.sentence, s.start, s.end));
                            let boundary_confirmed = last.is_some_and(|s| completed.contains(&(s.chapter, s.sentence)));
                            let final_position = crate::reading_progress::finished_position(
                                matches!(result, Ok(audio::PlaybackEnd::Finished)),
                                state.submitted_frames,
                                boundary_confirmed, last_range,
                            );
                            let final_clock = final_position.and(last).map(|s|
                                (s.end.saturating_sub(s.sentence_start), s.end, s.sample_rate));
                            (final_position, final_clock, crate::reading_progress::failed_sentence_position(
                                matches!(&result, Err(error) if error == "no pronounceable text"),
                                state.submitted_frames, boundary_confirmed, last_range, state.unpronounceable_sentence,
                            ), Some(state.queue.clone()), Some(completed), state.completion.played_chapters(), state.sleep_warning, state.unpronounceable_sentence)
                        }).unwrap_or_default();
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        let final_retained = final_position.and_then(|_| audio::retained_sentences(&finish_timeline, &finish_book));
                        #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                        let final_retained = ();
                        (result, final_position, final_clock, failed_position, final_queue, final_completed, final_played, final_retained, final_sleep_warning, unpronounceable)
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let (result, final_position, final_clock, failed_position, final_queue, final_completed, final_played, final_retained, final_sleep_warning, unpronounceable) = result;
                    #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let _ = final_retained;
                    // A seek can replace the session before its latest queue
                    // snapshot reaches the UI. Preserve completed alignment
                    // only for the same history identity. Cancellation can
                    // return before the worker has fully exited.
                    if this.chapter == start_chapter && this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &history_book)) {
                        if let Some(chapter) = history_book.chapters.get(start_chapter) {
                            let total = chapter.sentences.len();
                            if let Some(queue) = final_queue.as_ref() {
                                if this.alignment_history.observe_if_current(history_revision, start_chapter, total, queue) { cx.notify(); }
                            }
                            if !Arc::ptr_eq(&this.alive, &alive) && this.alignment_history.revision() == history_revision {
                                if final_played.get(&start_chapter).is_some_and(|played|
                                    this.alignment_history.observe_played(start_chapter, total, played)) { cx.notify(); }
                            }
                        }
                    }
                    if Arc::ptr_eq(&this.alive, &alive) {
                        this.playback_recovery = None;
                        if matches!(&result, Err(error) if error == "no pronounceable text") {
                            if let Some((failed_chapter, failed_sentence)) = unpronounceable {
                                if this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &history_book)) {
                                    let target = crate::sentence_navigation::adjacent_spoken_by(
                                        history_book.chapters.len(), |index| history_book.chapters[index].sentences.len(),
                                        failed_chapter, failed_sentence, true,
                                        |chapter| crate::sentence_navigation::candidate_chapter(failed_chapter, chapter, history_book.chapters[chapter].linear),
                                        |chapter, sentence| reader_epub::speech_cursor::is_spoken_sentence(&history_book.chapters[chapter], sentence));
                                    this.playback_recovery_revision = this.playback_recovery_revision.wrapping_add(1);
                                    this.playback_recovery = Some(PlaybackRecovery { session: alive.clone(), book: Arc::downgrade(&history_book),
                                        failed: (failed_chapter, failed_sentence), target, revision: this.playback_recovery_revision });
                                }
                            }
                        }
                        if !this.sleep_warning_dismissed { this.sleep_warning = final_sleep_warning; }
                        if let Some(completed) = final_completed {
                            let played = Arc::make_mut(&mut this.played_sentences);
                            played.extend(completed.iter().copied());
                            if played.len() > 300 {
                                let (chapter, sentence) = final_position.unwrap_or((this.chapter, this.sentence_index));
                                played.retain(|(c, s)| *c == chapter && s.abs_diff(sentence) <= 100);
                            }
                        }
                        if let Some(queue) = final_queue { this.queue_view = queue; this.observe_alignment_history(); }
                        if let Some((chapter, sentence)) = final_position {
                            if this.book.as_ref().and_then(|book| book.chapters.get(chapter))
                                .and_then(|chapter| chapter.sentences.get(sentence)).is_some() {
                                let chapter_changed = this.follow_presented_chapter(chapter);
                                this.sentence_index = sentence;
                                this.finished_at = Some((alive.clone(), chapter, sentence));
                                if chapter_changed { this.rebuild_blocks(cx); }
                                if let Some((frames, end, rate)) = final_clock {
                                    let prefix_ms = if this.chapter_clock.in_chapter(chapter) { Some(0) } else {
                                        this.chapter_prefix_ms(chapter, sentence)
                                    };
                                    if let Some(prefix_ms) = prefix_ms {
                                        this.chapter_clock.observe_stream(chapter, sentence, prefix_ms, (frames, end), rate, this.playback_speed);
                                    }
                                }
                            }
                        }
                        if let Some((chapter, sentence)) = failed_position {
                            if this.book.as_ref().and_then(|book| book.chapters.get(chapter))
                                .and_then(|chapter| chapter.sentences.get(sentence)).is_some() {
                                let chapter_changed = this.chapter != chapter;
                                this.chapter = chapter;
                                this.sentence_index = sentence;
                                this.finished_at = None;
                                if chapter_changed { this.rebuild_blocks(cx); }
                                if this.follow_reading {
                                    if let Some(row) = this.block_for_sentence(sentence) { this.reveal_reading_row(row); }
                                    this.request_sentence_reveal(crate::sentence_reveal::RevealIntent::Explicit);
                                }
                            }
                        }
                        if let (Some(played), Some(chapter)) =
                            (final_played.get(&this.chapter), history_book.chapters.get(this.chapter)) {
                            this.alignment_history.observe_played(this.chapter, chapter.sentences.len(), played);
                        }
                        #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        if let Some(retained) = final_retained {
                            this.observe_retained(retained, install_revision);
                            this.observe_alignment_history();
                        }
                        audio::finish_sleep_session(sleep_epoch);
                        this.alive.store(false, Ordering::Release);
                        this.playing = false;
                        this.cached_durations.discard_streamed_minimums();
                        this.active_word = None;
                            this.active_timing_source = None;
                            this.previous_timing_source = None;
                        this.spoken_progress.clear();
                        this.previous_word = None;
                        this.previous_until = None;
                        this.status = match result {
                            Ok(audio::PlaybackEnd::Finished) => "Playback finished.".into(),
                            Ok(audio::PlaybackEnd::Cancelled) => "Playback stopped.".into(),
                            Err(e) => crate::playback_status::playback_problem(&e),
                        };
                        if final_position.is_some() || failed_position.is_some() { let _ = this.persist_progress(cx); }
                        if this.status == crate::playback_status::NO_VOICE_INSTALLED && this.set_up_bundled_sky(!this.paused, cx) {
                            return;
                        }
                        // Give the user time to start another session before
                        // considering the idle Auto probe. Its model load is
                        // synchronous, so do not launch it during startup or
                        // while a newer playback session is active.
                        if this.voice == audio::Voice::Auto {
                            let completed = alive.clone();
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_secs(3)).await;
                                let still_idle = this.update(cx, |this, _| {
                                    crate::poll_gate::is_completed_idle(&this.alive, &completed, this.playing)
                                        && this.voice == audio::Voice::Auto
                                }).unwrap_or(false);
                                if still_idle {
                                    cx.background_executor().spawn(async move {
                                        if let Err(error) = audio::probe_phonon_idle() {
                                            log::warn!("Idle Phonon probe skipped: {error}");
                                        }
                                    }).await;
                                }
                            }).detach();
                        }
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        fn respond_to_library_notice(&mut self, epoch: u64, retry: bool, cx: &mut Context<Self>) {
            let Some((current, kind, _)) = self.library_notice.as_ref() else { return; };
            if *current != epoch || self.book.is_some() || self.loading || self.removing { return; }
            let kind = *kind;
            self.library_notice = None;
            if retry {
                match kind {
                    LibraryNotice::Epub => self.open(cx),
                    LibraryNotice::Backup => self.import_backup(cx),
                    LibraryNotice::Restored | LibraryNotice::Open | LibraryNotice::Remove | LibraryNotice::Recovered => cx.notify(),
                }
            } else {
                cx.notify();
            }
        }

        fn open(&mut self, cx: &mut Context<Self>) { self.open_from(BookSource::Picker, cx); }

        fn open_from(&mut self, source: BookSource, cx: &mut Context<Self>) {
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            self.cancel_pending_play();
            let shared = matches!(source, BookSource::Shared(_));
            if (self.loading && !shared) || self.removing {
                return;
            }
            self.cancel_loading();
            self.library_notice = None;
            self.cancel_library_work();
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            { self.cancel_chapter_preload(); }
            self.cancel_session_preserving_completion();
            let pending = self.persist_progress(cx);
            if shared {
                self.compact_tools_open = false;
                // Leave the open book as its back button does. The snapshot
                // above still covers it if this is the same book again.
                if self.book.is_some() { self.show_library(cx); }
            }
            let pending_revision = pending.as_ref().and_then(|(id, _)| {
                self.save_order.1.lock().ok().and_then(|revisions| revisions.get(id).copied())
            });
            audio::interrupt();
            self.playing = false;
            self.active_word = None;
            self.active_timing_source = None;
            self.previous_timing_source = None;
            self.spoken_progress.clear();
            self.previous_word = None;
            self.previous_until = None;
            let load_epoch = self.load_epoch.begin();
            self.loading = true;
            self.status = "Opening EPUB…".into();
            let library = self.library.clone();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let path = match source {
                            BookSource::Shared(copy) => copy?,
                            BookSource::Picker => {
                                let options = gpui_mobile::packages::file_selector::OpenFileOptions {
                                    accept_type_groups: vec![
                                        gpui_mobile::packages::file_selector::TypeGroup {
                                            label: "EPUB books".into(),
                                            mime_types: vec!["application/epub+zip".into()],
                                            ..Default::default()
                                        },
                                    ],
                                    ..Default::default()
                                };
                                let Some(file) = gpui_mobile::packages::file_selector::open_file(&options)?
                                else {
                                    return Ok::<_, String>(None);
                                };
                                std::path::PathBuf::from(file.path)
                            }
                        };
                        let bytes = std::fs::read(&path).map_err(|e| e.to_string());
                        let _ = std::fs::remove_file(&path);
                        let bytes = bytes?;
                        let (entry, mut book) = library.import_with_book(
                            &bytes,
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_millis() as u64,
                        )?;
                        crate::book_memory::release_chapter_markup(&mut book);
                        let speech_index = reader_epub::speech_cursor::SpeechIndex::with_text_sizes(&book);
                        Ok(Some((entry, book, speech_index, library.books()?)))
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if !this.load_epoch.is_current(load_epoch) { return; }
                    this.loading = false;
                    match result {
                        Ok(Some((mut entry, book, speech_index, mut entries))) => {
                            let left_out = book.unreadable_chapters;
                            let pending = pending.filter(|(id, _)| this.save_order.1.lock().ok()
                                .is_some_and(|revisions| crate::pending_progress::revision_is_current(&revisions, id, pending_revision)));
                            crate::pending_progress::overlay(std::slice::from_mut(&mut entry), pending.clone());
                            crate::pending_progress::overlay(&mut entries, pending);
                            let chapter = entry
                                .progress
                                .as_ref()
                                .and_then(|p| {
                                    book.chapters.iter().position(|c| c.id == p.chapter_id)
                                })
                                .unwrap_or_else(|| book.first_linear_chapter());
                            let sentence = entry
                                .progress
                                .as_ref()
                                .map(|p| reader_library::resolve_sentence_progress(&book.chapters[chapter], p))
                                .unwrap_or(0);
                            this.finished_at = entry.progress.as_ref()
                                .filter(|progress| progress.finished_at(&book.chapters[chapter], sentence))
                                .map(|_| (this.alive.clone(), chapter, sentence));
                            let completion_ms = entry.progress.as_ref().and_then(|progress|
                                progress.chapter_completion_ms(&book.chapters[chapter], sentence));
                            this.chapter = chapter;
                            this.sentence_index = sentence;
                            this.book_key = Some(entry.id);
                            this.entries = entries;
                            this.status = match left_out {
                                0 if this.entries.len() == 1 => "Tap any sentence to listen from there.".into(),
                                0 => String::new(),
                                1 => "1 damaged chapter was left out.".into(),
                                count => format!("{count} damaged chapters were left out."),
                            };
                            this.played_sentences = Arc::new(std::collections::BTreeSet::new());
                            this.cover_epoch.cancel();
                            this.cover_attempt = None;
                            this.alignment_history.clear();
                            this.queue_view = crate::queue_state::QueueState::default();
                            this.speech_index = Some(speech_index);
                            this.book = Some(Arc::new(book));
                            this.index_book(cx);
                            this.rebuild_blocks(cx);
                            this.chapter_clock.restore_completion(chapter, sentence, completion_ms);
                            this.request_sentence_reveal(crate::sentence_reveal::RevealIntent::OpenChapter);
                            this.persist_progress(cx);
                        }
                        Ok(None) => {
                            this.status = "Import cancelled.".into();
                            this.refresh_empty_library_after_picker(cx);
                        }
                        Err(e) => {
                            this.status.clear();
                            this.library_notice = Some((load_epoch, LibraryNotice::Epub, import_problem(&e)));
                            this.refresh_empty_library_after_picker(cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }

        fn import_backup(&mut self, cx: &mut Context<Self>) {
            if self.book.is_some() || self.loading || self.removing || self.backing_up { return; }
            self.compact_tools_open = false;
            self.library_notice = None;
            self.cancel_library_work();
            let load_epoch = self.load_epoch.begin();
            self.loading = true;
            self.status = "Choose a backup…".into();
            let library = self.library.clone();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move {
                    let Some(restored) = crate::library_backup::restore(&library)? else { return Ok::<_, String>(None); };
                    let preferences = library.web_preferences().ok().flatten();
                    let appearance = preferences.as_ref().and_then(reader_library::web_appearance::from_preferences);
                    let follow = preferences.as_ref().and_then(reader_library::web_appearance::follow_from_preferences);
                    let playback = preferences.as_ref().and_then(reader_library::web_appearance::playback_from_preferences);
                    let voice = preferences.as_ref().and_then(reader_library::web_appearance::voice_from_preferences);
                    Ok(Some((restored, library.books()?, appearance, follow, playback, voice)))
                }).await;
                let _ = this.update(cx, |this, cx| {
                    if let Ok(Some((restored, ..))) = &result {
                        if restored.settings { this.reload_settings(cx); }
                    }
                    if !this.load_epoch.is_current(load_epoch) { return; }
                    this.loading = false;
                    this.status.clear();
                    match result {
                        Ok(Some((restored, entries, appearance, follow, playback, voice))) => {
                            this.entries = entries;
                            this.refresh_recent_preview(cx);
                            this.imported_appearance = appearance;
                            this.imported_follow = follow;
                            this.imported_playback = playback;
                            this.imported_voice = voice;
                            this.imported_appearance_loaded = true;
                            let mut message = restored.report.message();
                            if restored.settings { message.push_str(" Your settings are restored."); }
                            else if appearance.is_some() || follow.is_some() || playback.is_some()
                                || (cfg!(feature = "experimental-sky") && voice.is_some()) {
                                message.push_str(" Settings from the web reader are under Settings, Imported.");
                            }
                            this.library_notice = Some((load_epoch, LibraryNotice::Restored, message));
                        }
                        Ok(None) => this.refresh_empty_library_after_picker(cx),
                        Err(e) => {
                            this.library_notice = Some((load_epoch, LibraryNotice::Backup, import_problem(&e)));
                            this.refresh_empty_library_after_picker(cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }
    impl Render for Reader {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (left, right) = side_insets();
            let background = self.reading_theme.palette().background;
            let page = self.render_page(window, cx);
            if left + right == px(0.) { return page; }
            div().size_full().pl(left).pr(right).bg(rgb(background)).child(page).into_any_element()
        }
    }
    impl Reader {
        fn render_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
            let follow_place = if self.follow_reading && self.playing { self.follow_place() } else { None };
            let follow_distance = self.follow_scroll.distance();
            if self.follow_scroll.schedule(follow_place.is_some()) {
                cx.on_next_frame(_window, |this, window, cx| this.follow_frame(window, cx));
            }
            let same_chapter_book = match (&self.chapter_control_book, &self.book) {
                (None, None) => true,
                (Some(old), Some(current)) => old.upgrade().is_some_and(|old| Arc::ptr_eq(&old, current)),
                _ => false,
            };
            let presented_chapter_handoff = self.presented_chapter_handoff.take() == Some(self.chapter);
            if !same_chapter_book || self.chapter_control_chapter != self.chapter {
                self.timeline_hover = None;
                self.chapter_control_revision = self.chapter_control_revision.wrapping_add(1);
                // A continuous playback session owns one slider, including
                // automatic chapter changes. A new accessibility node would
                // announce focus over the first spoken sentence.
                if !same_chapter_book || !presented_chapter_handoff {
                    self.chapter_timeline_revision = self.chapter_timeline_revision.wrapping_add(1);
                }
                self.chapter_control_book = self.book.as_ref().map(Arc::downgrade);
                self.chapter_control_chapter = self.chapter;
            }
            let chapter_control_revision = self.chapter_control_revision;
            let chapter_timeline_revision = self.chapter_timeline_revision;
            let font_scale = gpui_mobile::android::jni::system_font_scale();
            if self.system_font_scale != font_scale {
                self.system_font_scale = font_scale;
                self.list_state.remeasure();
                self.invalidate_library_layout();
            }
            // GPUI rems also size padding and controls. Limit chrome scaling
            // until those dimensions are separated from the text scale;
            // reading text still follows the full system scale below.
            _window.set_rem_size(px(16. * font_scale.min(1.25)));
            let window_size = _window.viewport_size();
            let seek_viewport = reader_visible_size(window_size);
            let viewport = gpui::size(seek_viewport.width, window_size.height);
            if self.timeline_drag.as_ref().is_some_and(|drag| drag.viewport != seek_viewport) {
                self.set_timeline_drag(None);
            }
            let wide_reading_layout = viewport.width > px(900.);
            let reading_page = self.search_index.as_ref()
                .and_then(|index| index.reading_page_for(self.chapter, self.sentence_index));
            let visible_height = seek_viewport.height;
            let keyboard_visible = visible_height < viewport.height;
            let compact = visible_height < px(600.) || viewport.width < px(340.);
            let wide_short_window = !keyboard_visible && viewport.width >= px(544.);
            let short_landscape = self.book.is_some() && wide_short_window && visible_height < px(480.);
            let compact_library = wide_short_window && visible_height < px(260.);
            let compact_chapter_heading = short_landscape && visible_height <= px(260.);
            let details_in_reading_pane = compact_chapter_heading && self.timeline_details_open && !self.search_open;
            let player_width = if short_landscape { (viewport.width * 0.55).clamp(px(320.), px(400.)) }
                else { viewport.width.min(px(672.)) };
            let player_left = if short_landscape { viewport.width - player_width }
                else { (viewport.width - player_width) / 2. };
            // Keep the original reader's compact footer on phone-width screens,
            // including taller phones with room for the regular reading header.
            let compact_player = compact || viewport.width < px(768.);
            let player_gutter = px(if short_landscape { 12. } else { 16. });
            let inline_chapter_stats = viewport.width >= px(768.) && !short_landscape && !keyboard_visible;
            let label_sentence_controls = player_width >= px(320.);
            let min_control_width = px(44.);
            let full_control_width = px(48.);
            let min_play_width = px(48.);
            let full_play_width = px(72.);
            let full_inset = px(16.);
            let wrap_transport = player_width < min_control_width * 6. + min_play_width;
            let compact_row = min_control_width * 6. + full_play_width;
            let full_row = full_control_width * 6. + full_play_width + full_inset * 2.;
            // After Play fits at full width, grow the other targets and both
            // side insets toward the web sizes. Distribute the remaining whole
            // pixels between buttons so rounding cannot accumulate across the row.
            let expansion = ((player_width - compact_row) / (full_row - compact_row)).clamp(0., 1.);
            let transport_control_width = (min_control_width + (full_control_width - min_control_width) * expansion).floor();
            let transport_inset = (full_inset * expansion).floor();
            let play_control_width = (player_width - transport_inset * 2. - transport_control_width * 6.)
                .clamp(min_play_width, full_play_width);
            let transport_control_height = px(52.);
            let reader_header_height = px(if short_landscape { 44. } else { 48. });
            let show_sentence_navigation = !compact_player || self.timeline_details_open;
            let follow_suspended = self.follow_enabled && !self.follow_reading && self.follow_manual_suspension.is_active();
            let follow_enabled = self.follow_enabled;
            let follow_reading = self.follow_reading;
            // The keyboard-adjusted viewport can be shorter than the combined header,
            // search form, and player controls when a landscape IME is open.
            let tight_ime = cfg!(feature = "reader-ime-viewport")
                && visible_height < viewport.height
                && viewport.width > viewport.height
                && visible_height < px(240.);
            #[cfg(feature = "benchmark")]
            if let Some(sha) = self.benchmark_rendered_sha.take() {
                cx.on_next_frame(_window, move |this, _, cx| {
                    crate::benchmark::emit(
                        "reader_ready",
                        serde_json::json!({"fixture_sha256":sha}),
                    );
                    this.toggle_play(cx);
                });
            }
            let (title, author) = self
                .book
                .as_ref()
                .map(|book| {
                    (
                        book.place_name(self.chapter, self.sentence_index),
                        book.author.clone(),
                    )
                })
                .unwrap_or_else(|| {
                    (
                        "Narrator".into(),
                        "Your books, spoken beautifully".into(),
                    )
                });
            let library_columns = crate::library_grid::columns_at(viewport.width.into());
            let entries = if self.book.is_none() {
                self.sync_library_rows(library_columns);
                sorted_library(&self.entries)
            } else {
                Vec::new()
            };
            let library_gutters = px(40. + 12. * (library_columns - 1) as f32);
            let library_cover_height = ((viewport.width - library_gutters) * (1.5 / library_columns as f32))
                .clamp(px(120.), px(360.));
            let palette = self.reading_theme.palette();
            let page_indicator = self.page_indicator.element(reading_page,
                wide_reading_layout && !short_landscape, cx.reduce_motion(), palette, Some(self.reading_font));
            let keyboard_outline = |style: gpui::StyleRefinement| style.border_2().border_color(rgb(palette.accent));
            let settings_outline = |style: gpui::StyleRefinement| style.border_2().border_color(rgb(palette.text));
            let settings_keyboard = self.leokani_consent.is_none();
            let settings_control = |control: gpui::Stateful<gpui::Div>| control.tab_index(0)
                .focus_visible(settings_outline).reveal_on_keyboard_focus(&self.settings_scroll);
            let settings_model_reader = cx.weak_entity();
            let settings_model_button = |index, (label, leokani, sky, aligner)| {
                let generation = self.sleep_display_generation;
                let revision = self.install_revision;
                let enabled = !self.installing;
                let reader = settings_model_reader.clone();
                let install = move |cx: &mut gpui::App| {
                    let _ = reader.update(cx, |this, cx| {
                        if enabled && crate::install_progress::settings_action_allowed(this.compact_tools_open,
                            this.sleep_display_generation, generation, this.installing, this.install_revision, revision) {
                            this.install_voice(leokani, sky, aligner, cx);
                        }
                    });
                };
                let install_accessibly = install.clone();
                div().id(format!("model-download-{generation}-{revision}-{enabled}-{index}"))
                    .min_h(px(48.)).px_3().rounded_md().flex().items_center()
                    .bg(rgb(palette.background)).text_color(rgb(if enabled { palette.text } else { palette.muted }))
                    .role(gpui::Role::Button).focusable().aria_label(label).aria_disabled(!enabled)
                    .when(settings_keyboard && enabled, settings_control)
                    .child(label)
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| install_accessibly(cx))
                    .on_click(move |_, _, cx| install(cx))
            };
            let system_navigation_padding = px(21.).max(navigation_buttons_height());
            let status_bar_height = status_bar_height();
            let can_previous_chapter = self.adjacent_chapter(false).is_some();
            let can_next_chapter = self.adjacent_chapter(true).is_some();
            let reader_controls_blocked = self.compact_tools_open || self.search_open || self.speed_selector_open
                || self.leokani_consent.is_some();
            let stats_keyboard = self.timeline_details_open && !reader_controls_blocked;
            let focus_statistics = |panel: gpui::Stateful<gpui::Div>| {
                panel.track_focus(&self.timeline_stats_focus).focus_visible(keyboard_outline)
            };
            let playback_failure = self.playback_recovery.as_ref().filter(|recovery|
                !self.playing && self.status == "A sentence could not be spoken."
                    && Arc::ptr_eq(&recovery.session, &self.alive)
                    && self.book.as_ref().is_some_and(|book| recovery.book.ptr_eq(&Arc::downgrade(book))));
            let failed_sentence = playback_failure
                .and_then(|recovery| (recovery.failed.0 == self.chapter).then_some(recovery.failed.1));
            let failure_message = playback_failure.and_then(|recovery| {
                let (chapter, sentence) = recovery.failed;
                let chapter_data = self.book.as_ref()?.chapters.get(chapter)?;
                let (before, _) = reader_epub::speech_cursor::chapter_speech_counts(chapter_data, sentence);
                let number = before + 1;
                Some(if chapter == self.chapter { format!("Sentence {number} could not be spoken.") }
                    else { format!("Chapter {}, sentence {number} could not be spoken.", chapter + 1) })
            });
            #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let pending_play = self.pending_play.is_some();
            #[cfg(not(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let pending_play = false;
            let (play_text, play_label) = crate::playback_status::transport_action(self.playing, self.paused, pending_play);
            let bundled_sky_loading = self.bundled_sky_loading();
            let cancel_install_label = if self.installing_bundled_sky { "Cancel setup" } else { "Cancel download" };
            let waiting_for_audio = self.playing && !self.paused && self.audio_waiting && self.playback_voice_loading.is_none();
            let startup_buffer = self.startup_buffer.filter(|_| self.playing && self.playback_speed == 200);
            let buffer_duration = startup_buffer.map(|progress| progress.duration_label());
            let voice_loading = self.playing.then_some(self.playback_voice_loading).flatten();
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let voice_loading = voice_loading.or_else(|| (!self.playing).then_some(self.preload_voice_loading).flatten());
            // The queue status or buffer meter explains the wait. Keep the
            // transport's Pause action visible while audio is preparing.
            let play_loading = !waiting_for_audio && startup_buffer.is_none()
                && crate::playback_status::transport_loading(
                    self.playing, self.paused, pending_play, voice_loading.is_some() || bundled_sky_loading, &self.status);
            // The extra 4 dp of button height comes from the bottom padding.
            let transport_bottom_padding = px(20. * font_scale.min(1.25) - 4.).max(navigation_buttons_height());
            // Keep transport targets anchored when voice setup starts, advances or finishes.
            let loading_row = voice_loading.filter(|_| !tight_ime && self.book.is_some()).map(|stage| {
                let percent = stage.percent();
                div().flex().flex_shrink_0().items_center().justify_center().gap_2().px_5().py_1().text_xs()
                    .when(short_landscape, |row| row.px(px(8.)))
                    .child(percent_progress("voice-loading", "Voice loading", percent, palette)
                        .aria_description(stage.label).w(px(56.)).flex_shrink_0())
                    .child(div().min_w(px(0.)).text_color(rgb(palette.muted))
                        .when(short_landscape, |label| label.truncate().child(stage.label))
                        .when(!short_landscape, |label| label.child(format!("{} {percent}%", stage.label))))
                    .when(short_landscape, |row| row.child(div().flex_shrink_0().text_color(rgb(palette.muted))
                        .child(format!("{percent}%"))))
            }).or_else(|| {
                let buffer = startup_buffer.filter(|_| !tight_ime && self.book.is_some())?;
                let duration = buffer_duration.as_ref()?;
                Some(div().flex().flex_shrink_0().items_center().justify_center().gap_2().px_5().py_1().text_xs()
                    .when(short_landscape, |row| row.px(px(8.)))
                    .child(percent_progress("playback-buffer", "Playback buffer", buffer.percent(), palette)
                        .aria_description("Buffered listening time at 2×").w(px(56.)).flex_shrink_0())
                    .child(div().min_w_0().text_color(rgb(palette.text)).child(format!("Buffered {duration}"))))
            });
            // Details can occupy the reading pane in short landscape. Include
            // the loading row there without reducing the live queue's height.
            let (portrait_voice_loading, landscape_voice_loading, details_voice_loading) = if details_in_reading_pane {
                (None, None, loading_row)
            } else if short_landscape {
                (None, loading_row, None)
            } else {
                (loading_row, None, None)
            };
            let (track_runs, current_audio) = self.chapter_track();
            let track_runs = Rc::new(track_runs);
            let reading_theme = self.reading_theme;
            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
            let stopped_unavailable_current = !self.playing
                && self.chapter_preload.as_ref().is_some_and(|handle| handle.running())
                && self.chapter_preload_unavailable.contains(&self.sentence_index);
            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
            let stopped_unavailable_current = false;
            let word_color = self.reading_theme.word_background();
            let reading = {
                let track_runs = track_runs.clone();
                let blocks = self.blocks.clone();
                let reading_fallbacks = self.reading_fallbacks.clone();
                let reading_font = self.reading_font;
                let text_size = self.reading_text_size as f32 * font_scale;
                let active = self.active_word.clone();
                let spoken = self.spoken_progress.range();
                let previous = self.previous_word.clone();
                let previous_until = self.previous_until;
                let active_until = self.active_until;
                let fade = self.highlight_fade_duration;
                let fade_duration = fade.unwrap_or(crate::highlight_transition::MAX_FADE);
                let motion = self.highlight_motion;
                let selected_sentence = (self.playing
                    && !self.played_sentences.contains(&(self.chapter, self.sentence_index)))
                    .then_some(self.sentence_index);
                let current_sentence = self.sentence_index;
                let reading_chapter = self.chapter;
                let played_sentences = self.played_sentences.clone();
                let revision = self.highlight_revision;
                let follow_reader = cx.weak_entity();
                let follow_list = self.list_state.clone();
                let follow_position = self.follow_position;
                let follow_chapter = self.chapter;
                let sentence_reveal = self.sentence_reveal.pending();
                let reveal_book = self.book.clone();
                #[cfg(feature = "reader-sentence-tap")]
                let tap_reader = cx.weak_entity();
                #[cfg(feature = "reader-sentence-tap")]
                let tap_book = self.book.clone();
                #[cfg(feature = "reader-sentence-tap")]
                let tap_chapter = self.chapter;
                #[cfg(feature = "reader-sentence-tap")]
                let tap_rows_revision = self.tap_rows_revision;
                let title_gap = gpui::rems(if compact { 0.25 } else { 0.5 });
                let title_bottom = gpui::rems(if compact { 0.5 } else { 2. });
                // A visible EPUB heading can also serve as the chapter title.
                // Keep its sentence layout and semantics, with the same type
                // and spacing as a title supplied by the chapter metadata.
                let chapter_title_style = move |title: gpui::Div| {
                    title.text_center().font_family(reading_font).text_size(px(20. * font_scale))
                        .line_height(px(28. * font_scale)).font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.heading))
                };
                let picture_reader = cx.weak_entity();
                list(self.list_state.clone(), move |index, _, _| {
                    if index == blocks.len() {
                        let Some(book) = reveal_book.clone() else { return div().into_any_element(); };
                        let chapter = follow_chapter;
                        let end = format!("End of {}", book.place_name(chapter, usize::MAX));
                        let mut footer = div().w_full().border_t_1().border_color(rgb(palette.border))
                            .pt_6().pb_8().flex().flex_col().items_center().gap_4()
                            .text_center().text_sm().text_color(rgb(palette.muted))
                            .child(div().id("reading-end-label").role(gpui::Role::Label).aria_label(end.clone()).child(end));
                        if chapter + 1 < book.chapters.len() {
                            let next = format!("Next: {}", book.place_name(chapter + 1, 0));
                            let reader = follow_reader.clone();
                            let book = Some(book);
                            let accessible_reader = reader.clone();
                            let accessible_book = book.clone();
                            footer = footer.child(div().id(format!("continue-next-chapter-{chapter_control_revision}"))
                                .min_h(px(48.)).px_5().flex().items_center().justify_center().rounded_md()
                                .max_w_full().role(gpui::Role::Button).aria_label(next.clone())
                                .when(!reader_controls_blocked, |button| button.focusable())
                                .aria_disabled(reader_controls_blocked)
                                .bg(rgb(palette.button)).text_color(rgb(palette.button_text))
                                .child(div().min_w_0().truncate().child(next)).child(div().flex_shrink_0().child("  ›"))
                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                    let _ = accessible_reader.update(cx, |this, cx| {
                                        this.open_place(&accessible_book, chapter, (chapter + 1, 0), cx);
                                    });
                                })
                                .on_click(move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        this.open_place(&book, chapter, (chapter + 1, 0), cx);
                                    });
                                }));
                        } else {
                            let finished = "You’ve reached the end of the book";
                            footer = footer.child(div().id("reading-book-end-label").role(gpui::Role::Label)
                                .aria_label(finished).child(finished));
                        }
                        return div().w_full().px_5().pt_12().child(footer).into_any_element();
                    }
                    match &blocks[index] {
                        ReadingBlock::ChapterHeader { title } => div()
                            .w_full().px_4().flex().flex_col().items_center().gap(title_gap)
                            .when(compact, |header| header.pt_1())
                            .when(!compact, |header| header.pt_4())
                            .when(compact_chapter_heading, |header| header.pt_0())
                            .pb(if title.is_none() || compact_chapter_heading { title_gap } else { title_bottom })
                            .when_some(title.as_ref().filter(|_| !compact_chapter_heading), |header, title| {
                                let mut heading = chapter_title_style(div().w_full());
                                heading.text_style().font_fallbacks = reading_fallbacks.clone();
                                header.child(heading.id("reading-chapter-heading").role(gpui::Role::Heading)
                                    .aria_level(2).aria_label(title.clone()).child(title.clone()))
                            })
                            .into_any_element(),
                        ReadingBlock::Text {
                            text,
                            global_start,
                            sentence_ranges,
                            #[cfg(feature = "reader-sentence-tap")]
                            taps,
                            formatting,
                            kind,
                            level,
                            indent,
                            chapter_heading,
                        } => {
                            let unavailable_background = reading_theme.unavailable_sentence_background();
                            let backgrounds: Vec<_> = sentence_ranges.iter().filter_map(|(range, sentence)| {
                                use crate::timeline_runs::State;
                                if played_sentences.contains(&(reading_chapter, *sentence)) { return None; }
                                let unavailable = failed_sentence == Some(*sentence)
                                    || (*sentence == current_sentence && stopped_unavailable_current)
                                    || matches!(crate::timeline_runs::state_at(&track_runs, *sentence),
                                        Some(State::Unavailable | State::Oversized));
                                unavailable.then(|| (range.clone(), unavailable_background))
                            }).collect();
                            let sentence_active = selected_sentence.and_then(|selected|
                                sentence_ranges.iter().find(|(_, sentence)| *sentence == selected).map(|(range, _)| range.clone()));
                            let played: Vec<_> = sentence_ranges.iter().filter_map(|(range, sentence)| {
                                (Some(*sentence) != selected_sentence && played_sentences.contains(&(reading_chapter, *sentence)))
                                    .then(|| range.clone())
                            }).collect();
                            let active = active.as_ref().and_then(|range| {
                                let start = range.start.max(*global_start);
                                let end = range.end.min(*global_start + text.len());
                                (start < end).then(|| start - global_start..end - global_start)
                            });
                            let spoken = spoken.as_ref().and_then(|range| {
                                let start = range.start.max(*global_start);
                                let end = range.end.min(*global_start + text.len());
                                (start < end).then(|| start - *global_start..end - *global_start)
                            });
                            let previous = previous
                                .as_ref()
                                .filter(|_| {
                                    previous_until.is_some_and(|until| Instant::now() < until)
                                })
                                .and_then(|range| {
                                    let start = range.start.max(*global_start);
                                    let end = range.end.min(*global_start + text.len());
                                    (start < end).then(|| start - global_start..end - global_start)
                                });
                            let animate = motion && fade.is_some() && (active.is_some() || previous.is_some());
                            let text_element = StyledText::new(text.clone()).with_highlights(paragraph_highlights(
                                formatting, active.clone(), spoken, sentence_active.clone(), &played, &backgrounds,
                                palette.text, palette.muted, palette.accent,
                            ));
                            let follow_layout = text_element.layout().clone();
                            let follow_local = follow_place.and_then(|(offset, word_known)| {
                                let local = offset.checked_sub(*global_start)
                                    .filter(|local| *local < text.len() && text.is_char_boundary(*local))?;
                                let end = (!word_known).then(||
                                    crate::sentence_reveal::sentence_end_offset(local, text, sentence_ranges)).flatten();
                                Some((local, end))
                            });
                            let sentence_local = sentence_reveal.and_then(|request|
                                crate::sentence_reveal::local_offset(request, *global_start, text)
                                    .map(|local| (request, local)));
                            let sentence_band = sentence_active.map(|range|
                                (range, gpui::Hsla::from(rgb(reading_theme.sentence_background()))));
                            let marks = move |progress| {
                                let (current_alpha, previous_alpha) = if animate {
                                    let now = Instant::now();
                                    let fraction_remaining = |deadline: Option<Instant>| deadline.map_or(0., |until| {
                                        until.saturating_duration_since(now).as_secs_f32() / fade_duration.as_secs_f32()
                                    });
                                    crate::highlight_transition::opacity_with_remaining(
                                        progress, fraction_remaining(previous_until), fraction_remaining(active_until),
                                    )
                                } else { (1., 0.) };
                                sentence_band.clone().into_iter().chain(
                                    word_backgrounds(active.clone(), previous.clone(), word_color, current_alpha, previous_alpha))
                            };
                            let animation = || Animation::new(fade_duration).with_max_fps(60.);
                            #[cfg(not(feature = "reader-sentence-tap"))]
                            let highlighted = if animate {
                                text_element.with_animation(
                                    gpui::ElementId::named_usize(format!("reading-word-{index}"), revision as usize),
                                    animation(),
                                    move |element, progress| element.with_rounded_backgrounds(marks(progress)),
                                ).into_any_element()
                            } else {
                                text_element.with_rounded_backgrounds(marks(1.)).into_any_element()
                            };
                            #[cfg(feature = "reader-sentence-tap")]
                            let highlighted = if let Some(book) = tap_book.as_ref() {
                                tappable_text(index, text_element, taps.clone(), tap_reader.clone(), book.clone(), tap_chapter)
                                    .with_animation(
                                        gpui::ElementId::named_usize(format!("reading-word-tap-{tap_rows_revision}"), index),
                                        animation(),
                                        move |element, progress| element.with_rounded_backgrounds(marks(progress)),
                                    )
                                    .with_tap_restart(revision, animate)
                                    .into_any_element()
                            } else {
                                text_element.with_rounded_backgrounds(marks(1.)).into_any_element()
                            };
                            let heading_level = (kind.as_deref() == Some("heading"))
                                .then(|| level.unwrap_or(2).clamp(1, 6));
                            let highlighted = if let Some(level) = heading_level {
                                div().id(("epub-heading", index)).role(gpui::Role::Heading)
                                    .aria_level(usize::from(level)).aria_label(text.clone())
                                    .child(highlighted).into_any_element()
                            } else {
                                highlighted
                            };
                            let mut row = div().w_full().relative();
                            row.text_style().font_fallbacks = reading_fallbacks.clone();
                            if kind.as_deref() == Some("blockquote") {
                                row.text_style().font_style = Some(FontStyle::Italic);
                            }
                            let row = row.px_5()
                                .pb_4()
                                .font_family(reading_font)
                                .text_size(px(text_size))
                                .line_height(px(text_size * if font_scale >= 1.75 { 1.55 } else { 1.9 }))
                                .when(kind.as_deref() == Some(crate::reading_layout::LINE), |view| view.pb_0())
                                .when(kind.as_deref() == Some("paragraph"), |view| {
                                    let gap = if font_scale >= 1.75 { 1.25 } else { 1.5 };
                                    view.pb(px(text_size * gap))
                                })
                                .when_some(heading_level.filter(|_| !*chapter_heading), |view, level| {
                                    let factor = match level {
                                        1 => 1.75, 2 => 1.5, 3 => 1.25, _ => 1.1,
                                    };
                                    view.text_size(px(text_size * factor))
                                        .line_height(px((text_size * factor * 1.35).max(text_size * 1.9)))
                                        .pb(px(text_size * factor * 0.75))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.heading))
                                })
                                .when(*chapter_heading, |view| chapter_title_style(view.px_4().pb(title_bottom)))
                                .when(kind.as_deref() == Some("blockquote"), |view| {
                                    view.pl_6().text_color(rgb(palette.quote))
                                })
                                .when(kind.as_deref() == Some("list-item"), |view| view.pl_6())
                                .when(*indent != 0, |view| view.pl(px(20. + crate::reading_layout::indent_width(*indent, text_size))))
                                .child(highlighted)
                                .when(kind.as_deref() == Some("blockquote"), |view| view.child(
                                    div().absolute().left(px(14.)).top_0().bottom(px(16.))
                                        .w(px(2.)).bg(rgb(palette.muted))));
                            let row = if let Some((request, local_start)) = sentence_local {
                                let weak = follow_reader.clone();
                                let book = reveal_book.clone();
                                let list = follow_list.clone();
                                row.child(gpui::canvas(
                                    |_, _, _| (),
                                    move |_, (), window, _| {
                                        let Some(position) = follow_layout.position_for_index(local_start) else { return; };
                                        let viewport = list.viewport_bounds();
                                        let offset = list.logical_scroll_top();
                                        let y: f32 = position.y.into();
                                        let line_height: f32 = follow_layout.line_height().into();
                                        let top: f32 = viewport.top().into();
                                        let bottom: f32 = viewport.bottom().into();
                                        if ![y, line_height, top, bottom].iter().all(|value| value.is_finite())
                                            || line_height <= 0. || bottom <= top { return; }
                                        let delta = crate::reading_follow::reveal_delta(y, line_height, top, bottom).unwrap_or(0.);
                                        window.on_next_frame(move |_, app| {
                                            let _ = weak.update(app, |reader, cx| {
                                                let current = reader.list_state.logical_scroll_top();
                                                let same_book = reader.book.as_ref().zip(book.as_ref())
                                                    .is_some_and(|(a, b)| Arc::ptr_eq(a, b));
                                                let unchanged = reader.list_state.viewport_bounds() == viewport
                                                    && current.item_ix == offset.item_ix
                                                    && current.offset_in_item == offset.offset_in_item
                                                    && reader.reading_text_size as f32 * reader.system_font_scale == text_size;
                                                if reader.sentence_reveal.complete_if_current(request, same_book,
                                                    reader.chapter, reader.sentence_index, unchanged) {
                                                    if delta != 0. { reader.list_state.scroll_by(px(delta)); }
                                                    cx.notify();
                                                }
                                            });
                                        });
                                    },
                                ).absolute().inset_0())
                            } else if let Some((start, end)) = follow_local {
                                let list = follow_list.clone();
                                let distance = follow_distance.clone();
                                let text_end = text.len();
                                // An item may be constructed only to measure it; observe
                                // the canvas paint instead, after actual text prepaint.
                                row.child(gpui::canvas(
                                    |_, _, _| (),
                                    move |bounds, (), _, _| {
                                        let Some(position) = follow_layout.position_for_index(start) else { return; };
                                        let viewport = list.viewport_bounds();
                                        let line_height = f32::from(follow_layout.line_height());
                                        let sentence_height = end.and_then(|end| follow_layout.position_for_index(end))
                                            .map(|end| f32::from(end.y - position.y) + line_height);
                                        let place = |at: gpui::Point<gpui::Pixels>| (f32::from(at.x), f32::from(at.y));
                                        let drift = if motion {
                                            follow_layout.position_for_index(0).zip(follow_layout.position_for_index(text_end))
                                                .map_or(0., |(first, last)| crate::reading_follow::drift(place(position),
                                                    start as f32 / text_end.max(1) as f32, line_height,
                                                    place(first), place(last), [bounds.left().into(), bounds.top().into(),
                                                        bounds.right().into(), bounds.bottom().into()]))
                                        } else { 0. };
                                        distance.set(crate::reading_follow::line_delta(
                                            position.y.into(), line_height, sentence_height,
                                            viewport.top().into(), viewport.bottom().into(), follow_position,
                                        ).map(|delta| (delta + drift, line_height)));
                                    },
                                ).absolute().inset_0())
                            } else { row };
                            row.into_any_element()
                        }
                        ReadingBlock::Image { image, alt } => {
                            #[cfg(feature = "reader-background-images")]
                            let (image, pending) = {
                                let image = image.borrow();
                                (image.image.clone(), image.pending)
                            };
                            #[cfg(not(feature = "reader-background-images"))]
                            let (image, pending) = (image.clone(), false);
                            match image {
                            // A fixed parent keeps the loaded row the same
                            // height as its pending placeholder. Positioning
                            // the image within it avoids late intrinsic aspect
                            // ratio layout shifting the reading position.
                            Some(image) => { let shown = (image.clone(), gpui::SharedString::from(alt.clone())); div()
                                .id(("reading-illustration", index))
                                .aria_description("Opens the picture")
                                .on_click({
                                    let reader = picture_reader.clone();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| { this.open_picture = Some(shown.clone()); cx.notify(); }); }
                                })
                                .when(!alt.trim().is_empty(), |frame| frame.role(gpui::Role::Image).aria_label(alt.clone()))
                                .w_full()
                                .px_5()
                                .pb_4()
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(240.))
                                        .relative()
                                        .child(img(image)
                                            .absolute()
                                            .inset_0()
                                            .w_full()
                                            .h_full()
                                            .object_fit(gpui::ObjectFit::Contain)),
                                )
                                .into_any_element() },
                            None if pending => div()
                                .w_full()
                                .px_5()
                                .pb_4()
                                .child(div().h(px(240.)).text_sm().child("Loading image…"))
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
                        }},
                    }
                })
                .size_full()
                .py_4()
                .into_any_element()
            };
            let timing_warning_shown = self.book.is_some()
                && crate::playback_status::offers_word_timing_download(&self.status);
            let timing_restart_needed = crate::playback_status::timing_install_needs_restart(
                self.playing, &self.alive, self.timing_installed_during.as_ref());
            let show_timing_recovery = timing_warning_shown && !self.installing && !reader_controls_blocked;
            let show_install_notice = !self.compact_tools_open && !self.install_status.is_empty() && !(self.install_status == crate::install_progress::TIMING_READY_RESTART
                && timing_warning_shown && timing_restart_needed);
            let landscape_install_notice = (short_landscape && show_install_notice).then(|| {
                if self.installing {
                    let bundled_sky = self.installing_bundled_sky;
                    let label = match self.install_percent {
                        Some(percent) if bundled_sky => format!("{percent}% copied"),
                        Some(percent) => format!("{percent}% of file"),
                        None => self.install_status.clone(),
                    };
                    return div().id("landscape-model-install").min_h(px(48.)).flex_shrink_0()
                        .flex().items_center().gap_2().px_3()
                        .role(gpui::Role::Group).aria_label(if bundled_sky { "Sky setup controls" } else { "Model download controls" })
                        .child(div().flex_1().min_w_0()
                            .child(div().id("landscape-model-install-message").text_xs().truncate().text_color(rgb(palette.text))
                                .role(gpui::Role::Label).aria_label(self.install_status.clone()).child(label))
                            .when_some(self.install_percent.filter(|_| !self.install_cancelling), |progress, percent| {
                                progress.child(install_progress_bar("landscape-model-install-progress", bundled_sky, percent, palette))
                            }))
                        .when(!self.install_cancelling, |strip| {
                            strip.child(self.reader_cancel_install_button(cancel_install_label, cx).flex_shrink_0().text_sm())
                        }).into_any_element();
                }
                let revision = self.install_revision;
                let dismiss = self.install_notice_dismissal(cx);
                let accessible_dismiss = dismiss.clone();
                let message = crate::install_progress::display_message(&self.install_status, timing_restart_needed);
                let summary = crate::install_progress::landscape_result_summary(message).to_owned();
                div().id(format!("landscape-model-install-result-{revision}")).min_h(px(48.)).flex_shrink_0()
                    .flex().items_center().justify_between().gap_2().px_3().text_xs()
                    .role(gpui::Role::Button).focusable()
                    .aria_label(format!("{}. Dismiss", message.trim_end_matches('.')))
                    .child(div().min_w_0().truncate().text_color(rgb(palette.text)).child(summary))
                    .child(div().flex_shrink_0().text_color(rgb(palette.accent)).child("Dismiss"))
                    .on_click(move |_, _, cx| dismiss(cx))
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| accessible_dismiss(cx))
                    .into_any_element()
            });
            let show_install_in_notices = show_install_notice && landscape_install_notice.is_none();
            let (reader_install_notice, details_install_notice) = if details_in_reading_pane {
                (None, landscape_install_notice)
            } else {
                (landscape_install_notice, None)
            };
            let progress_save_warning = self.book_key.as_ref()
                .and_then(|id| self.progress_save_errors.get(id).map(|title| (id.clone(), title.clone())))
                .or_else(|| self.book.is_none().then(|| self.progress_save_errors.iter().next()
                    .map(|(id, title)| (id.clone(), title.clone()))).flatten());
            let compact_playing = compact && !tight_ime && self.playing && self.status == "Playing.";
            let transport_status = if startup_buffer.is_some() {
                Some(crate::playback_status::BUFFERING_AUDIO)
            } else if waiting_for_audio {
                Some(crate::playback_status::WAITING_FOR_AUDIO)
            } else if bundled_sky_loading {
                Some("Setting up bundled Sky…")
            } else if play_loading {
                Some(voice_loading.map_or("Loading voice…", |stage| stage.label))
            } else if compact_player && !short_landscape {
                // Phones leave these labels out of the page; screen readers still hear them.
                crate::playback_status::shown_by_transport(&self.status)
            } else { compact_playing.then_some("Playing.") };
            let compact_speed_confirmation = compact_chapter_heading && self.status == crate::playback_status::PLAYBACK_SPEED_SAVED;
            let show_voice_install = self.book.is_some() && !self.installing && !reader_controls_blocked && self.missing_auto_voice();
            let recovery_button = playback_failure.filter(|recovery| recovery.target.is_some()).map(|recovery| {
                let revision = recovery.revision;
                let reader = cx.weak_entity();
                div().id(format!("skip-unpronounceable-{revision}"))
                    .min_h(px(48.)).flex().items_center().text_color(rgb(palette.accent))
                    .role(gpui::Role::Button).aria_label("Skip sentence and continue")
                    .aria_disabled(reader_controls_blocked).when(!reader_controls_blocked, |button| button.focusable())
                    .child("Skip sentence and continue")
                    .on_click(cx.listener(move |this, _, _, cx| this.skip_unpronounceable(revision, cx)))
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                        let _ = reader.update(cx, |this, cx| this.skip_unpronounceable(revision, cx));
                    })
            });
            let (landscape_recovery, recovery_button) = if short_landscape {
                // The general notices scroller can be shorter than the action.
                let notice = failure_message.as_ref().map(|message| {
                    div().id("landscape-playback-recovery").flex_shrink_0().px_3().pt_1().text_sm()
                        .border_t_1().border_color(rgb(palette.border)).bg(rgb(palette.bar))
                        .child(div().id("landscape-playback-failure").text_xs().role(gpui::Role::Label)
                            .aria_label(message.clone()).child(message.clone()))
                        .children(recovery_button)
                });
                (notice, None)
            } else {
                (None, recovery_button)
            };
            let (reader_playback_recovery, details_playback_recovery) = if details_in_reading_pane {
                (None, landscape_recovery)
            } else {
                (landscape_recovery, None)
            };
            let reader_status_text = if short_landscape && failure_message.is_some() {
                String::new()
            } else if self.book.is_some() && compact_player && !short_landscape
                && crate::playback_status::shown_by_transport(&self.status).is_some()
                && failure_message.is_none() && !timing_warning_shown {
                // Keep the line for reading on phones.
                String::new()
            } else if show_voice_install && self.status != crate::playback_status::NO_VOICE_INSTALLED {
                "Install a voice to start listening.".to_owned()
            } else if self.book.is_some() && !compact_playing && !compact_speed_confirmation
                && !(voice_loading.is_some() && self.status == "Loading voice…")
                && !((waiting_for_audio || startup_buffer.is_some()) && matches!(self.status.as_str(), "Playing." | "Loading voice…")) {
                if timing_warning_shown && timing_restart_needed {
                    "Word-timing model ready. Restart playback to enable highlighting.".to_string()
                } else { failure_message.clone().unwrap_or_else(|| self.status.clone()) }
            } else { String::new() };
            let timing_status_for_details = (show_timing_recovery && details_in_reading_pane)
                .then(|| reader_status_text.clone());
            let notice_count = usize::from(progress_save_warning.is_some())
                + usize::from(!reader_status_text.is_empty())
                + usize::from(self.book.is_some() && self.sleep_warning.is_some())
                + usize::from(show_install_in_notices);
            // Screen readers must not reach the page behind a panel that covers it.
            let covered = self.compact_tools_open || self.search_open || self.leokani_consent.is_some() || self.open_picture.is_some();
            let reader = div().id("reader-page").role(gpui::Role::Group).aria_hidden(covered)
                .flex().flex_col().flex_1().min_h_0()
                .when(short_landscape, |reader| reader.absolute().top_0().left_0().right(player_width).bottom(system_navigation_padding))
                .when(!tight_ime, |root| root.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_5()
                        // GPUI Mobile's Android platform does not expose
                        // system-bar insets through Window::insets.
                        .when(compact, |header| header.pt(status_bar_height - px(4.)).pb_1())
                        .when(!compact, |header| header.pt(status_bar_height).pb_3())
                        .when(compact_library && self.book.is_none(), |header| header.pt(status_bar_height).pb_0())
                        .when(short_landscape, |header| header.pt(status_bar_height).pb_0().px_3())
                        .when(self.book.is_some() && !short_landscape, |header|
                            header.px_4().border_b_1().border_color(rgb(palette.border)))
                        .child(
                            div().flex().flex_row().justify_between().items_center()
                                .when(self.book.is_some(), |row| row.child(
                                    div().id("header-library").w(px(48.)).h(reader_header_height).flex_shrink_0()
                                        .flex().items_center().justify_center()
                                        .child(reader_header_icon(ReaderHeaderIcon::Back, palette.text))
                                        .role(gpui::Role::Button).focusable().aria_label("Back to books")
                                        .when(!reader_controls_blocked, |button| button.tab_index(0).focus_visible(keyboard_outline))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if this.search_open { this.close_search(window, cx); }
                                            this.show_library(cx)
                                        }))
                                ))
                                .when(self.book.is_none(), |row| row.child(div().id("reader-chapter-title").flex_1().min_w_0().truncate()
                                    .when(compact, |t| t.text_base()).when(!compact, |t| t.text_xl()).child(title.clone())))
                                .when_some(self.book.as_ref(), |row, book| {
                                    // The title opens the contents, so chapters are one tap away.
                                    let reader = cx.weak_entity();
                                    row.child(div().id("reader-chapter-title").flex_1().min_w_0().h(reader_header_height)
                                        .flex().items_center().justify_center().gap_1().text_sm().font_weight(gpui::FontWeight::MEDIUM)
                                        .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                                        .aria_label(format!("{title}. Chapter {} of {}", self.chapter + 1, book.chapters.len()))
                                        .aria_description("Opens the contents")
                                        .when(!reader_controls_blocked, |button| button.tab_index(0).focus_visible(keyboard_outline))
                                        .child(div().min_w_0().truncate().child(title))
                                        .child(div().flex_shrink_0().child(reader_header_icon(ReaderHeaderIcon::Contents, palette.muted)))
                                        .on_click(cx.listener(|this, _, _, cx| this.open_contents(cx)))
                                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                            let _ = reader.update(cx, |this, cx| this.open_contents(cx));
                                        }))
                                })
                                .when(self.book.is_some(), |row| row.child(
                                    div().id("header-search").w(px(48.)).h(reader_header_height).flex_shrink_0()
                                        .flex().items_center().justify_center()
                                        .role(gpui::Role::Button).focusable().aria_label(if self.search_open { "Close search" } else { "Search in book" })
                                        .when(!reader_controls_blocked, |button| button.track_focus(&self.search_button_focus).focus_visible(keyboard_outline))
                                        .child(reader_header_icon(if self.search_open { ReaderHeaderIcon::Close } else { ReaderHeaderIcon::Search }, palette.text))
                                        .on_click(cx.listener(|this, event, window, cx| {
                                            this.search_opened_by_keyboard = matches!(event, gpui::ClickEvent::Keyboard(_));
                                            this.speed_selector_open = false;
                                            if this.search_open { this.close_search(window, cx); }
                                            else {
                                                this.search_open = true;
                                                this.compact_tools_open = false;
                                                this.set_timeline_drag(None);
                                                window.focus(&this.search_input.read(cx).focus_handle(cx), cx);
                                            }
                                            cx.notify();
                                        }))
                                ))
                                .when(self.book.is_none() && !self.search_open, |row| row.child(
                                    div().id("compact-tools").ml_2().px_4().min_h(px(48.)).flex().items_center().rounded_md().bg(rgb(palette.bar)).text_sm()
                                        .role(gpui::Role::Button).focusable().aria_label(if self.compact_tools_open { "Close settings" } else { "Settings" })
                                        .when(!reader_controls_blocked, |button| button.track_focus(&self.settings_button_focus).focus_visible(keyboard_outline))
                                        .child(if self.compact_tools_open { "Close settings" } else { "Settings" })
                                        .on_click(cx.listener(|this, event, window, cx| this.click_settings_toggle(event, window, cx)))
                                )),
                        )
                        .when(!compact && self.book.is_none(), |header| header.child(div().text_sm().text_color(rgb(palette.muted)).child(author))),
                ))
                .when(self.book.is_none() && self.loading && !self.status.is_empty(), |root| root.child(
                    div().px_5().py_2().text_sm().child(timeline_stat("library-opening", self.status.clone(), palette.muted))))
                .when_some(self.library_notice.as_ref().filter(|_| self.book.is_none() && !self.compact_tools_open),
                    |root, (epoch, kind, error)| {
                        let epoch = *epoch;
                        let (title, retry_label, dismiss_label) = match kind {
                            LibraryNotice::Epub => ("Could not add this book", "Choose another EPUB", "Dismiss import error"),
                            LibraryNotice::Backup => ("Could not restore this backup", "Choose another backup", "Dismiss backup error"),
                            LibraryNotice::Restored => ("Backup restored", "", "Dismiss"),
                            LibraryNotice::Open => ("Could not open this book", "", "Dismiss"),
                            LibraryNotice::Remove => ("Could not remove this book", "", "Dismiss"),
                            LibraryNotice::Recovered => ("Your library was repaired", "", "Dismiss"),
                        };
                        let can_retry = !retry_label.is_empty();
                        root.child(div().id("library-import-error").mx_5().p_3().rounded_md().bg(rgb(palette.sheet))
                            .child(timeline_stat("library-import-error-title", title, palette.text))
                            .child(div().text_sm().child(timeline_stat("library-import-error-reason", error.clone(), palette.muted)))
                            .child(div().flex().flex_wrap().gap_x_3().pt_1().children(
                                [(true, "Try again", retry_label), (false, "Dismiss", dismiss_label)]
                                    .into_iter().filter(|(retry, _, _)| can_retry || !retry).map(|(retry, label, accessible_label)| {
                                        let reader = cx.weak_entity();
                                        div().id(format!("library-import-{retry}-{epoch}")).min_h(px(48.)).px_2().rounded_md()
                                            .flex().items_center().text_sm()
                                            .when(retry, |button| button.bg(rgb(palette.button)).text_color(rgb(palette.button_text)))
                                            .role(gpui::Role::Button).focusable().aria_label(accessible_label).child(label)
                                            .on_click(cx.listener(move |this, _, _, cx| this.respond_to_library_notice(epoch, retry, cx)))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| this.respond_to_library_notice(epoch, retry, cx));
                                            })
                                    }))))
                    })
                .child(
                    div()
                        .id("reading-scroll")
                        .flex_1()
                        .min_h_0()
                        .when(self.book.is_some() && !details_in_reading_pane, |view| view
                            .when(wide_reading_layout, |view| view.relative().flex().justify_center())
                            .role(gpui::Role::ScrollView).aria_label("Book text")
                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_reading_accessibly(true, cx)); }
                            })
                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_reading_accessibly(false, cx)); }
                            })
                            .child(if wide_reading_layout {
                                div().size_full().max_w(px(704.)).child(reading).into_any_element()
                            } else { reading.into_any_element() })
                            .when_some(page_indicator, |view, marker| view.child(marker)))
                        .when(self.book.is_none(), |view| {
                            let library_reader = cx.weak_entity();
                            let library_entries = Rc::new(entries.clone());
                            let library_width = viewport.width;
                            view.role(gpui::Role::ScrollView).aria_label("Library")
                                .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_library_accessibly(true, cx)); }
                                })
                                .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_library_accessibly(false, cx)); }
                                })
                                .child(list(self.library_list.clone(), move |index, _, cx| {
                                library_reader.update(cx, |reader, cx|
                                    reader.library_list_item(index, &library_entries, library_width, library_cover_height, compact_library, cx))
                                    .unwrap_or_else(|_| div().into_any_element())
                            }).size_full())
                        }),
                )
                // Share one height budget across notices so simultaneous
                // warnings cannot consume most of a compact reading viewport.
                .when(!details_in_reading_pane, |root| root.child(div().id("reader-notices").flex_shrink_0().max_h(visible_height * 0.25).flex().flex_col()
                    .child(div().id("reader-notices-scroll").min_h_0().overflow_y_scroll().track_scroll(&self.notices_scroll).flex().flex_col()
                        .when(notice_count > 0, |scroll| scroll.role(gpui::Role::ScrollView).aria_label("Reader notices")
                        .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                            let reader = cx.weak_entity();
                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_notices_accessibly(true, cx)); }
                        })
                        .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                            let reader = cx.weak_entity();
                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_notices_accessibly(false, cx)); }
                        }))
                .when_some(progress_save_warning, |notices, (id, title)| {
                    let can_retry = self.book_key.as_deref() == Some(id.as_str());
                    notices.child(div().id("progress-save-warning").px_5().py_2().text_sm()
                        .text_color(rgb(palette.text))
                        .child(format!("Could not save your place in {title}. Check device storage."))
                        .when(can_retry, |warning| warning.child(
                            div().id("retry-progress-save").min_h(px(48.)).flex().items_center()
                                .text_color(rgb(palette.accent)).role(gpui::Role::Button).focusable()
                                .aria_label("Retry saving reading position").child("Try saving again")
                                .on_click(cx.listener(|this, _, _, cx| { this.persist_progress(cx); }))
                        ))
                        .when(!can_retry, |warning| warning.child(" Open the book to try again.")))
                })
                .child(div().id("reader-status")
                    .flex_shrink_0().text_sm().text_color(rgb(palette.muted))
                    // Above the player, status shares the footer's left edge.
                    .when(self.book.is_some() && !short_landscape, |status| status.mx(player_left).px(player_gutter))
                    .when(self.book.is_none() || short_landscape, |status| status.px_5())
                    .when(cfg!(feature = "reader-sentence-tap") && (!compact || !reader_status_text.is_empty()),
                        |status| status.min_h(px(24.)))
                    .when(!reader_status_text.is_empty(), |status| status.child(
                        div().id("reader-status-label").role(gpui::Role::Label)
                            .aria_label(reader_status_text.clone()).child(reader_status_text)))
                .children(recovery_button)
                .when(show_timing_recovery, |status|
                    status.child(self.word_timing_recovery_button(timing_restart_needed, cx)))
                    .when(show_voice_install, |status| status.child(self.missing_voice_actions(cx)))
                )
                .when_some(self.sleep_warning.filter(|_| self.book.is_some()), |notices, warning| notices.child(
                    div().id("sleep-warning").flex_shrink_0().min_h(px(48.))
                        .px_5().text_sm().text_color(rgb(palette.text))
                        .role(gpui::Role::Button).focusable().aria_label(format!("{warning}. Dismiss"))
                        .child(format!("{warning} · tap to dismiss"))
                        .on_a11y_action(gpui::AccessibleAction::Click, {
                            let reader = cx.weak_entity();
                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                if this.sleep_warning == Some(warning) {
                                    this.sleep_warning = None;
                                    this.sleep_warning_dismissed = true;
                                    cx.notify();
                                }
                            }); }
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sleep_warning = None;
                            this.sleep_warning_dismissed = true;
                            cx.notify();
                        }))
                ))
                .when(show_install_in_notices, |notices| notices.child(
                    div().id("install-status").flex_shrink_0()
                        .px_5().text_sm().text_color(rgb(palette.muted))
                        .when(self.installing, |notice| notice.child(
                            timeline_stat("reader-install-message", self.install_status.clone(), palette.muted)))
                        .when(self.installing && !self.install_cancelling, |notice| notice
                            .when_some(self.install_percent, |notice, percent| notice.child(
                                install_progress_bar("install-file-progress", self.installing_bundled_sky, percent, palette)))
                            .child(self.reader_cancel_install_button(cancel_install_label, cx)))
                        .when(!self.installing, |notice| {
                            let status = self.install_status.clone();
                            let message = crate::install_progress::reader_display_message(&status,
                                timing_restart_needed, timing_warning_shown);
                            let dismiss = self.install_notice_dismissal(cx);
                            let accessible_dismiss = dismiss.clone();
                            notice.min_h(px(48.)).role(gpui::Role::Button).focusable()
                                .aria_label(format!("{}. Dismiss", message.trim_end_matches('.')))
                                .child(format!("{message} · tap to dismiss"))
                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| accessible_dismiss(cx))
                                .on_click(move |_, _, cx| dismiss(cx))
                        })
                )))
                    .when(notice_count > 1, |notices| notices.child(
                        div().px_5().text_xs().text_color(rgb(palette.muted)).child("Notices · swipe to view")))
                ))
                .children(landscape_voice_loading)
                .children(reader_playback_recovery)
                .children(reader_install_notice)
                .children(if tight_ime || self.search_open || details_in_reading_pane { None }
                    else { self.note_card(visible_height * if short_landscape { 0.5 } else { 0.38 }, font_scale, cx) });
            let mut landscape_status = None;
            let mut landscape_navigation = None;
            let mut compact_follow_prompt = None;
            let mut landscape_seek_preview = None;
            let mut chapter_activity = None;
            let mut chapter_status_above_track = None;
            let held_seek = self.timeline_drag.as_ref().filter(|drag| {
                drag.chapter == self.chapter && self.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &drag.book))
            });
            let pinned_footer_height = held_seek.filter(|drag| !short_landscape && drag.viewport == seek_viewport)
                .and_then(|drag| drag.footer_height);
            let pin_footer = pinned_footer_height.is_some();
            let player_height = Rc::new(std::cell::Cell::new(None::<gpui::Pixels>));
            let chapter_player = div().id("chapter-player-panel").flex().flex_col().min_h_0()
                .when(pin_footer, |panel| panel.flex_1())
                .when(short_landscape, |panel| panel.flex_1().overflow_hidden()
                    .role(gpui::Role::Group).aria_label("Chapter player"))
                .when(!tight_ime && (!compact_player || !self.search_open || !keyboard_visible), |root| {
                    let Some(total) = self.book.as_ref()
                        .and_then(|book| book.chapters.get(self.chapter))
                        .map(|chapter| chapter.sentences.len()).filter(|total| *total > 0)
                    else { return root; };
                    // Phones in portrait show time and share left, position and
                    // preloaded speech. Queue counters are in the details panel.
                    let portrait_readout = compact_player && !inline_chapter_stats;
                    let chapter = self.chapter;
                    let current = self.sentence_index.min(total - 1);
                    let drag_preview = held_seek.map(|drag| drag.sentence);
                    let completed = self.finished_at.as_ref().is_some_and(|(session, c, s)|
                        Arc::ptr_eq(session, &self.alive) && *c == chapter && *s == current);
                    let before = current + usize::from(completed);
                    let speech = self.speech_index.as_ref().and_then(|index| index.counts(chapter, before));
                    let book_position = self.speech_index.as_ref()
                        .and_then(|index| index.book_position(chapter, before));
                    let book_percent = book_position
                        .and_then(|(before, total)| crate::reading_progress::position_percent_tenths(before, total));
                    let remaining_scope = crate::reading_progress::remaining_scope_label(
                        book_position, speech.map(|counts| counts.book_remaining));
                    let elapsed_ms = (self.playing && !completed)
                        .then(|| self.chapter_clock.elapsed_ms_at_speed(chapter, current, self.playback_speed)).flatten();
                    let duplicate_heading = self.book.as_ref().is_some_and(|book|
                        reader_epub::speech_cursor::first_title_is_duplicate(&book.chapters[chapter]));
                    let speakable_start = usize::from(duplicate_heading).min(total);
                    let track_span = crate::chapter_seek::TimelineSpan::spoken(total, speakable_start,
                        self.speech_index.as_ref().and_then(|index| index.spoken_before(chapter)));
                    let speakable_total = track_span.len();
                    // A hidden duplicate title shares its position with the first shown sentence.
                    let ahead_start = current.max(speakable_start) + 1;
                    let preloaded_ahead = crate::timeline_runs::ready_from(&track_runs, ahead_start,
                        |range| track_span.display_range(range).map_or(0, |range| range.len()));
                    let sentences_ahead = speakable_total - track_span.passed(ahead_start);
                    let remaining = before.max(speakable_start)..total;
                    let durations = self.chapter_durations(chapter, remaining.clone());
                    let book_durations = self.book_durations(chapter, durations);
                    let time_left = speech.and_then(|counts| {
                        let pace = self.remaining_pace(chapter, remaining.clone(), counts.book_remaining, book_durations, true);
                        book_durations.remaining_at_elapsed_ms(counts.book_remaining, pace, self.playback_speed, elapsed_ms)
                    });
                    let completion = crate::reading_progress::completion_message(completed, time_left, book_position);
                    let chapter_completion = (completed && completion.is_none()).then_some("Chapter complete");
                    let chapter_left = speech.map(|counts| counts.chapter_total.saturating_sub(counts.chapter_before));
                    let chapter_pace = chapter_left.and_then(|left|
                        self.remaining_pace(chapter, remaining.clone(), left, durations, false));
                    let chapter_time_left = chapter_left.and_then(|left|
                        durations.remaining_at_elapsed_ms(left, chapter_pace, self.playback_speed, elapsed_ms));
                    let maximum_trim = reader_audio::sentence_pause::MAX_TRIM_MS;
                    let chapter_minimum = durations.minimum_remaining_with_trim(self.playback_speed, elapsed_ms, maximum_trim);
                    let remaining_minimum = book_durations.minimum_remaining_with_trim(self.playback_speed, elapsed_ms, maximum_trim);
                    let oversized_count = self.cached_durations.cache_limit_locations(chapter)
                        .filter(|&sentence| sentence >= speakable_start).count();
                    let oversized_label = (oversized_count > 0).then(|| format!("{oversized_count} too large to cache"));
                    let (pace, chapter_time) = if self.timeline_details_open || inline_chapter_stats {
                        let pace = self.timeline_details_open.then(||
                            crate::pace_estimate::sentences_per_minute_tenths(self.estimated_sentence_ms, self.playback_speed)).flatten();
                        let presented = (self.playing || completed).then(|| self.chapter_clock.at_ms(chapter, current)).flatten();
                        let position = presented.or_else(|| self.chapter_prefix_ms(chapter, before));
                        let chapter_time = position.zip(chapter_left).and_then(|(position, left)| {
                            let remaining = durations.remaining_ms(left, chapter_pace, self.playback_speed, elapsed_ms)?;
                            let (position, total_time) = crate::pace_estimate::chapter_clock_seconds(position, remaining, completed);
                            let minimum = if completed { None }
                            else if let Some(presented) = presented {
                                durations.minimum_total_with_trim(presented, self.playback_speed, elapsed_ms, maximum_trim)
                            } else {
                                self.cached_durations.in_range(chapter, speakable_start..total)
                                    .minimum_remaining_with_trim(self.playback_speed, None, maximum_trim)
                            };
                            let total_label = match minimum {
                                Some(minimum) if minimum >= position =>
                                    format!("≥{}", crate::pace_estimate::format_clock(minimum)),
                                Some(_) => "unknown".into(),
                                None => format!("~{}", crate::pace_estimate::format_clock(total_time)),
                            };
                            Some(format!("~{} / {total_label}", crate::pace_estimate::format_clock(position)))
                        });
                        (pace, chapter_time)
                    } else { (None, None) };
                    let display_current = track_span.display_index(current).unwrap_or(0);
                    let display_before = track_span.passed(before);
                    let display_preview = drag_preview.and_then(|source| track_span.display_index(source));
                    let (_, word_timed, _) = self.queue_view.prepared_counts_in_range(chapter, speakable_start, total);
                    let (chapter_prepared, chapter_aligned) = self.alignment_history.counts_in_range(chapter, speakable_start, total);
                    let timeline_colors = self.reading_theme.timeline_colors();
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let preload_active = !self.playing && self.chapter_preload.as_ref().is_some_and(|handle| handle.running());
                    #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let preload_active = false;
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let (failed_before, failed_ahead) = if preload_active {
                        crate::timeline_runs::failure_counts(&self.chapter_preload_unavailable, speakable_start, current, total)
                    } else { (0, 0) };
                    #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let (failed_before, failed_ahead) = (0, 0);
                    let failed = failed_before + failed_ahead;
                    let compact_failure = (compact_player && failed > 0)
                        .then(|| format!("{failed} could not prepare"));
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let missing_pronunciation_hint = preload_active && self.chapter_preload_status
                        .is_some_and(|(_, _, unavailable, _, _, missing)| unavailable > 0 && missing);
                    #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let missing_pronunciation_hint = false;
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let retained_count = self.retained_sentences.range((chapter, speakable_start)..(chapter, total)).count();
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let retained_untimed = self.retained_untimed.range((chapter, speakable_start)..(chapter, total)).count();
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let (waiting_retained, waiting_aligned) = (&self.retained_sentences, &self.retained_aligned);
                    #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let (waiting_retained, waiting_aligned) = (&std::collections::BTreeSet::new(),
                        &std::collections::BTreeSet::<(usize, usize)>::new());
                    let empty_saved = std::collections::BTreeSet::new();
                    let show_saved = self.playing || preload_active || completed;
                    let saved = if show_saved { &self.saved_sentences } else { &empty_saved };
                    let saved_aligned = if show_saved { &self.saved_aligned } else { &empty_saved };
                    let saved_range = (chapter, speakable_start)..(chapter, total);
                    let chapter_aligned = chapter_aligned + saved_aligned.range(saved_range.clone())
                        .filter(|(_, sentence)| !self.alignment_history.is_aligned(chapter, *sentence)).count();
                    let still_waiting = |key| crate::timeline_runs::unrepresented_waiting_key(
                        self.queue_view.waiting, key, speakable_start, total,
                        waiting_retained, &self.queue_view.queued, &self.output_ahead);
                    let waiting = crate::timeline_runs::count_unprepared_waiting(
                        self.queue_view.waiting, chapter, speakable_start, total,
                        waiting_retained, &self.queue_view.queued, &self.output_ahead)
                        .saturating_sub(saved.range(saved_range.clone()).filter(|&&key| still_waiting(key)).count());
                    #[cfg(narrator_fast_cached_start)]
                    let retiring_preparation = self.retiring_preparing.filter(|(c, _)| self.playing && *c == chapter);
                    #[cfg(narrator_fast_cached_start)]
                    let waiting = waiting.saturating_sub(usize::from(retiring_preparation.is_some_and(|key|
                        !saved.contains(&key) && still_waiting(key))));
                    let ahead_start = current.max(speakable_start).saturating_add(1).min(total);
                    let (queued, ahead) = self.queue_view.buffered_counts(
                        chapter, ahead_start..total, &self.output_ahead, &self.output_ready);
                    let preparation = self.queue_view.preparing.filter(|p| p.key.0 == chapter);
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let checking_retained = self.playing && !self.retained_inventory_scope.covers(chapter);
                    #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let checking_retained = false;
                    let preparation_label = preparation.filter(|_| self.playing && !checking_retained)
                        .map(|p| crate::timeline_runs::preparation_label(track_span.display_index(p.key.1), p.phase));
                    let next_chapter_preparation = self.queue_view.preparing
                        .filter(|p| completed && waiting_for_audio && p.key.0 > chapter)
                        .map(|p| crate::timeline_runs::chapter_preparation_label(p.key.0, p.phase));
                    let (loading_status, visual_loading_status) = if let Some(duration) = &buffer_duration {
                        (Some(format!("{} · {duration}", crate::playback_status::BUFFERING_AUDIO)), None)
                    } else if waiting_for_audio {
                        (Some(crate::playback_status::WAITING_FOR_AUDIO.to_owned()), None)
                    } else if self.playing {
                        (None, None)
                    } else {
                        #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                        { if preload_active {
                            match self.chapter_preload_status {
                                Some((_, preparing, _, cache_full, alignment_busy, _)) => {
                                    let waiting = crate::timeline_runs::count_waiting_in_range(
                                        &self.chapter_preload_waiting, speakable_start, total);
                                    let preparing = preparing.and_then(|sentence| track_span.display_index(sentence));
                                    let status = crate::timeline_runs::preload_waiting_status(
                                        waiting, preparing, failed_before, failed_ahead, cache_full, alignment_busy);
                                    let visual = if compact_player {
                                        // The compact activity row carries the waiting count and cache guidance.
                                        crate::timeline_runs::preload_waiting_status(0, preparing.filter(|_| !portrait_readout),
                                            0, 0, false, alignment_busy)
                                    } else { status.clone() };
                                    (status, visual)
                                },
                                None => (Some("Preparing chapter…".into()), Some("Preparing chapter…".into())),
                            }
                        } else if self.pending_preload.is_some() {
                            (Some("Preparing chapter…".into()), Some("Preparing chapter…".into()))
                        } else {
                            let status = self.chapter_preload_error.map(str::to_owned);
                            (status.clone(), status)
                        } }
                        #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                        { (None::<String>, None::<String>) }
                    };
                    #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let cached_now = {
                        #[cfg(feature = "reader-chapter-preload")]
                        let preload_inventory_observed = preload_active && self.chapter_preload_status.is_some();
                        #[cfg(not(feature = "reader-chapter-preload"))]
                        let preload_inventory_observed = false;
                        (!checking_retained && (self.playing || preload_inventory_observed)).then_some(retained_count)
                    };
                    #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                    let cached_now: Option<usize> = None;
                    let ready_now = if self.playing && !checking_retained {
                        Some(self.queue_view.ready_in_range(chapter, ahead_start, total, waiting_retained, &self.output_ready))
                    } else {
                        cached_now.map(|_| crate::timeline_runs::count_keys_in_range(waiting_retained, chapter, before.max(speakable_start), total))
                    };
                    let compact_sentence_prefix = if short_landscape || player_width < px(340.) || font_scale >= 1.75 {
                        ""
                    } else {
                        "Sentence "
                    };
                    let compact_chapter_activity = compact_player && !short_landscape;
                    let audio_readout_gap = px(8.);
                    let readiness_in_activity = compact_chapter_activity && !inline_chapter_stats && !portrait_readout && {
                        // Reserve room for the chapter's widest counts so queue updates
                        // cannot move the track or take a line from short chapters.
                        let digits = "0".repeat(speakable_total.to_string().len());
                        let sample = format!(
                            "{compact_sentence_prefix}{digits}/{speakable_total}TTS {digits}/{speakable_total} · {digits} ready ahead"
                        );
                        let run = gpui::TextRun {
                            len: sample.len(),
                            font: gpui::font(self.interface_font),
                            ..Default::default()
                        };
                        let width = _window.text_system().layout_line(&sample, _window.rem_size() * 0.875, &[run], None).width;
                        width + audio_readout_gap > player_width - player_gutter * 2.
                    };
                    let ready_on_queue_row = compact_player && self.playing && waiting == 0 && ahead == 0;
                    let tts_coverage = (!checking_retained).then(|| {
                        let no_retained = std::collections::BTreeSet::new();
                        let retained = if cached_now.is_some() || completed { waiting_retained } else { &no_retained };
                        let heard = elapsed_ms.map(|_| current);
                        let playback = self.playing.then_some((&self.queue_view, &self.output_ready));
                        self.alignment_history.tts_count(chapter, speakable_start..total, heard, retained, saved, playback)
                    });
                    let compact_ready = ready_now.filter(|_| compact_player && !ready_on_queue_row);
                    let inline_ready_status = compact_ready.filter(|_| inline_chapter_stats || readiness_in_activity)
                        .map(|ready| {
                            let scope = if self.playing { "ready ahead" } else { "ready" };
                            format!("{ready} {scope}")
                        });
                    let audio_status = if inline_chapter_stats { None } else {
                        tts_coverage.map(|covered| crate::timeline_runs::compact_audio_status(
                            covered, speakable_total, compact_ready.filter(|_| !readiness_in_activity), self.playing))
                            .or_else(|| compact_chapter_activity.then(|| "TTS —".into()))
                            .or_else(|| (!short_landscape).then(|| "Checking saved audio…".into()))
                    };
                    let prepared_earlier = if cached_now.is_some() {
                        let tail = track_runs.iter().filter(|run| run.state == crate::timeline_runs::State::PreparedEarlier)
                            .map(|run| run.range.len()).sum::<usize>();
                        let prefix = if !self.playing && !completed && before > speakable_start {
                            let (prepared, _) = self.alignment_history.counts_in_range(chapter, speakable_start, before);
                            let retained = waiting_retained.range((chapter, speakable_start)..(chapter, before)).count();
                            let saved_before = saved.range((chapter, speakable_start)..(chapter, before)).count();
                            prepared.saturating_sub(retained + saved_before)
                        } else { 0 };
                        prefix + tail
                    } else { 0 };
                    let prepared_earlier_label = (prepared_earlier > 0).then(|| format!("{prepared_earlier} prepared earlier"));
                    let saved_audio_count = saved.range(saved_range).filter(|key| !self.playing
                        || (!self.queue_view.fully_buffered(key, &self.output_ready) && !self.output_ahead.contains(key))).count();
                    let saved_audio_label = (saved_audio_count > 0).then(|| format!("{saved_audio_count} saved"));
                    let mut prepared_status = format!("Prepared so far {chapter_prepared}/{speakable_total}");
                    use std::fmt::Write as _;
                    if let Some(count) = cached_now {
                        let _ = write!(prepared_status, " · retained {count}");
                    }
                    if let Some(count) = ready_now {
                        let ready_scope = if self.playing { "ready ahead" } else { "ready from here" };
                        let _ = write!(prepared_status, " · {count} {ready_scope}");
                    }
                    if let Some(label) = &prepared_earlier_label {
                        let _ = write!(prepared_status, " · {label}");
                    }
                    if let Some(label) = &saved_audio_label {
                        let _ = write!(prepared_status, " · {label}");
                    }
                    let remaining_duration = time_left.filter(|&seconds| seconds > 0 || remaining_minimum.is_some())
                        .map(|seconds| crate::pace_estimate::format_remaining(seconds, remaining_minimum));
                    let compact_completion = completion.filter(|_| compact_player && remaining_duration.is_none())
                        .map(|message| message.split_once(" · ").map_or(message, |(summary, _)| summary));
                    let chapter_left_label = chapter_time_left.map(|seconds|
                        crate::pace_estimate::format_remaining(seconds, chapter_minimum));
                    let book_left_label = time_left.map(|seconds|
                        crate::pace_estimate::format_remaining(seconds, remaining_minimum));
                    let preview_remaining = drag_preview.and_then(|target| {
                        let index = self.speech_index.as_ref()?;
                        let counts = index.counts(chapter, target)?;
                        let range = target.max(speakable_start)..total;
                        let durations = self.chapter_durations(chapter, range.clone());
                        let durations = self.book_durations(chapter, durations);
                        let pace = self.remaining_pace(chapter, range, counts.book_remaining, durations, true);
                        let seconds = durations.remaining(counts.book_remaining, pace, self.playback_speed, None)?;
                        let scope = crate::reading_progress::remaining_scope_label(
                            index.book_position(chapter, target), Some(counts.book_remaining));
                        let minimum = durations.minimum_remaining_with_trim(self.playback_speed, None, maximum_trim);
                        let duration = crate::pace_estimate::format_remaining(seconds, minimum);
                        Some(format!("After seek · {scope} {duration}"))
                    });
                    let visual_prepared_status = (!compact_player).then(|| prepared_status.clone());
                    let bounds = Rc::new(std::cell::Cell::new(None::<gpui::Bounds<gpui::Pixels>>));
                    let measured_bounds = bounds.clone();
                    let drag_reader = cx.entity().downgrade();
                    let drag_book = self.book.as_ref().unwrap().clone();
                    let increment_reader = cx.entity().downgrade();
                    let decrement_reader = cx.entity().downgrade();
                    let value_reader = cx.entity().downgrade();
                    let key_reader = cx.entity().downgrade();
                    let increment_book = drag_book.clone();
                    let decrement_book = drag_book.clone();
                    let value_book = drag_book.clone();
                    let key_book = drag_book.clone();
                    let click_book = drag_book.clone();
                    let hover_book = drag_book.clone();
                    let hover_bounds = bounds.clone();
                    let details_book = drag_book.clone();
                    let details_accessible_book = drag_book.clone();
                    let increment = Rc::new(move |cx: &mut gpui::App| {
                        let _ = increment_reader.update(cx, |this, cx| {
                            if this.compact_tools_open || this.search_open || this.speed_selector_open || this.leokani_consent.is_some() || this.chapter != chapter
                                || !this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &increment_book)) { return; }
                            let current = this.sentence_index.max(speakable_start).min(total - 1);
                            let target = current.saturating_add(1).min(total - 1);
                            if target != current { this.seek_and_play(chapter, target, true, cx); }
                        });
                    });
                    let decrement = Rc::new(move |cx: &mut gpui::App| {
                        let _ = decrement_reader.update(cx, |this, cx| {
                            if this.compact_tools_open || this.search_open || this.speed_selector_open || this.leokani_consent.is_some() || this.chapter != chapter
                                || !this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &decrement_book)) { return; }
                            let current = this.sentence_index.max(speakable_start).min(total - 1);
                            let target = current.saturating_sub(1).max(speakable_start);
                            if target != current { this.seek_and_play(chapter, target, true, cx); }
                        });
                    });
                    let increment_scroll = increment.clone();
                    let decrement_scroll = decrement.clone();
                    let increment_horizontal = increment.clone();
                    let decrement_horizontal = decrement.clone();
                    let (key_span, value_span, drag_span, hover_span, click_span) = (track_span.clone(), track_span.clone(),
                        track_span.clone(), track_span.clone(), track_span.clone());
                    let settings_open = self.compact_tools_open || self.search_open || self.speed_selector_open
                        || self.leokani_consent.is_some();
                    use crate::timeline_runs::State;
                    let preview_failed = drag_preview.is_some_and(|index| failed_sentence == Some(index));
                    let seek_state_at = |index| {
                        crate::timeline_runs::state_at(&track_runs, index).map(|state| {
                            if state == State::Current && (!self.playing || self.paused || self.audio_waiting
                                || play_loading || elapsed_ms.is_none()) {
                                return current_audio.unwrap_or(state);
                            }
                            if state == State::Played {
                                let key = (chapter, index);
                                if (cached_now.is_some() || completed) && waiting_retained.contains(&key) {
                                    return if waiting_aligned.contains(&key) { State::Aligned } else { State::Retained };
                                }
                                if saved.contains(&key) { return State::Saved; }
                            }
                            state
                        })
                    };
                    let seek_label_at = |index, state: State| {
                        if state == State::Aligned && index >= current && self.playing
                            && self.queue_view.fully_buffered(&(chapter, index), &self.output_ready) {
                            "Queued, ASR Ready"
                        } else if state == State::Saved && saved_aligned.contains(&(chapter, index)) {
                            "Saved audio, ASR Ready"
                        } else {
                            state.seek_label()
                        }
                    };
                    let preview_state = drag_preview.and_then(seek_state_at).unwrap_or(State::Pending);
                    let stt_coverage = (chapter_aligned > 0).then(||
                        crate::reading_progress::percent(chapter_aligned, speakable_total).unwrap_or(0));
                    let preview_summary = display_preview.zip(drag_preview).map(|(target, index)| {
                        let status = if preview_failed { "Could not speak" } else { seek_label_at(index, preview_state) };
                        format!("Seek {} of {} · {status}", target + 1, speakable_total)
                    });
                    let timeline_summary = if self.playing && !checking_retained {
                        format!("Sentence {}/{}", display_current + 1, speakable_total)
                    } else { crate::timeline_runs::summary(display_current + 1, speakable_total, self.playing,
                        checking_retained, preload_active, queued, chapter_prepared) };
                    let chapter_percent = crate::reading_progress::position_percent(display_before, speakable_total).unwrap_or(0);
                    let timeline_summary = format!("Position {chapter_percent}% in chapter · {timeline_summary}");
                    let compact_sentence = compact_player.then(||
                        format!("{compact_sentence_prefix}{}/{speakable_total}", display_current + 1));
                    let audio_readout = || div().flex().flex_wrap().gap_x(audio_readout_gap).text_color(rgb(palette.muted))
                        .when_some(compact_sentence.as_ref(), |row, sentence| row.child(div().child(sentence.clone())));
                    let timeline_visual_summary = if compact_player {
                        book_position.and_then(|(before, total)|
                            crate::reading_progress::position_percent(before, total))
                            .map_or_else(|| "Book progress —".into(), |value| format!("Book progress {value}%"))
                    } else { timeline_summary.clone() };
                    let pinned_queue = crate::timeline_runs::pinned_queue_status(
                        self.playing, checking_retained, waiting, queued, ahead);
                    let compact_live_queue = (compact_player && !checking_retained && waiting > 0 && pinned_queue.is_some())
                        .then(|| crate::timeline_runs::compact_queue_labels(waiting, queued, ahead));
                    let short_live_queue = compact_chapter_heading && self.playing && !checking_retained;
                    let pinned_queue_visual = pinned_queue.as_ref().filter(|_| compact_live_queue.is_none()).map(|status| {
                        if checking_retained { (status.clone(), None) }
                        else { crate::timeline_runs::queue_visual_lines(waiting, queued, ahead, ready_now.filter(|_| ready_on_queue_row)) }
                    });
                    #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                    let pinned_queue_visual = pinned_queue_visual.or_else(|| {
                        // The full preparation status already shows this count
                        // and the cache note outside the compact layout.
                        if !preload_active || !compact_player { return None; }
                        let (_, _, _, cache_full, _, _) = self.chapter_preload_status?;
                        crate::timeline_runs::stopped_preload_visual(
                            crate::timeline_runs::count_waiting_in_range(&self.chapter_preload_waiting, speakable_start, total),
                            cache_full)
                    });
                    let visual_loading_status = visual_loading_status.filter(|status| status != &self.status
                        && !(show_voice_install && status == crate::playback_status::NO_VOICE_INSTALLED));
                    let (pinned_queue_visual, compact_live_queue, visual_loading_status) =
                        if !short_landscape {
                            // Queue and preparation rows can appear just before a tap.
                            // Keep their changing height outside the measured player.
                            let queue = pinned_queue_visual.filter(|_| !checking_retained || inline_chapter_stats || compact_chapter_activity);
                            // Phones show the counts on the bar; keep only the note that needs action.
                            let queue = if portrait_readout {
                                queue.filter(|_| preloaded_ahead < sentences_ahead).and_then(|(summary, extra)| [Some(summary), extra].into_iter().flatten()
                                    .find(|line| line == crate::timeline_runs::CACHE_FULL)).map(|line| (line, None))
                            } else { queue };
                            let compact_live_queue = compact_live_queue.filter(|_| !portrait_readout);
                            let activity = div().id("reader-chapter-activity")
                                .mx(player_left)
                                .flex_shrink_0().px(player_gutter)
                                .text_sm().text_color(rgb(palette.muted))
                                .flex().flex_wrap().gap_x(px(8.))
                                .when_some(queue, |notice, (summary, extra)| notice
                                    .child(div().child(summary))
                                    .when_some(extra, |notice, extra| notice.child(div().child(extra))))
                                .when_some(compact_live_queue, |notice, counts| notice
                                    .children(counts.into_iter().map(|count| div().child(count))))
                                .when_some(inline_ready_status, |notice, label| notice.child(div().child(label)))
                                .when_some(visual_loading_status, |notice, status| notice.child(div().child(status)))
                                .when_some(compact_completion, |notice, message| notice.child(div().child(message)))
                                .when_some(chapter_completion, |notice, message| notice.child(div().child(message)))
                                .when_some(next_chapter_preparation.as_ref(), |notice, label| notice.child(div().child(label.clone())))
                                .when_some(prepared_earlier_label.as_ref().filter(|_| compact_player && !portrait_readout), |notice, label| notice.child(div().child(label.clone())))
                                .when_some(saved_audio_label.as_ref().filter(|_| compact_player && !portrait_readout), |notice, label| notice.child(div().child(label.clone())))
                                .when_some(compact_failure.as_ref(), |notice, label| notice.child(div().text_color(rgb(palette.text)).child(label.clone())))
                                .when_some(oversized_label.as_ref(), |notice, label| notice.child(div().text_color(rgb(palette.text)).child(label.clone())))
                                .when(waiting_for_audio && startup_buffer.is_none(), |notice| notice.child(
                                    div().text_color(rgb(palette.text)).child(crate::playback_status::WAITING_FOR_AUDIO)));
                            chapter_activity = Some(activity);
                            (None, None, None)
                        } else {
                            (pinned_queue_visual, compact_live_queue, visual_loading_status)
                        };
                    // The full summary already announces the inventory check;
                    // avoid repeating it in accessibility descriptions.
                    let known_queue = (!checking_retained).then_some(pinned_queue.as_deref()).flatten();
                    let mut slider_description = crate::timeline_runs::slider_description(&timeline_summary,
                        known_queue, Some(&prepared_status), loading_status.as_deref(),
                        preparation_label.as_deref().or(next_chapter_preparation.as_deref()));
                    if let Some(value) = book_percent {
                        let _ = write!(slider_description, ". Book progress {}.{}%", value / 10, value % 10);
                    }
                    if let Some(duration) = &chapter_left_label {
                        let _ = write!(slider_description, ". Chapter left {duration}");
                    }
                    if let Some(duration) = &book_left_label {
                        let _ = write!(slider_description, ". {remaining_scope} {duration}");
                    }
                    if let Some(covered) = tts_coverage {
                        let _ = write!(slider_description, ". TTS {covered}/{speakable_total}");
                    }
                    if let Some(message) = completion.or(chapter_completion) {
                        let _ = write!(slider_description, ". {message}");
                    }
                    if let Some(label) = oversized_label.as_deref() {
                        slider_description.push_str(". ");
                        slider_description.push_str(label);
                    }
                    if let Some(preview) = preview_summary.as_ref() {
                        let projected = preview_remaining.as_deref().unwrap_or("Remaining time unavailable");
                        slider_description = format!("{preview}. {projected}. {slider_description}");
                    }
                    if let Some(message) = failure_message.as_ref() {
                        slider_description.push_str(". ");
                        slider_description.push_str(message.trim_end_matches('.'));
                    }
                    if let Some(percent) = stt_coverage {
                        slider_description.push_str(&format!(
                            ". {chapter_aligned} of {speakable_total} sentences aligned ({percent}%)"));
                    }
                    let details_label = format!("{slider_description}. {} chapter statistics{}",
                        if self.timeline_details_open { "Collapse" } else { "Expand" },
                        if compact_player { " and sentence controls" } else { "" });
                    let track_color = |state, timeline_colors: crate::reader_theme::TimelineColors| {
                        match state {
                            State::Played => timeline_colors.played,
                            State::Current if failed_sentence == Some(current) => timeline_colors.unavailable,
                            State::Current => timeline_colors.current,
                            State::Aligned => timeline_colors.timed, State::Retained | State::Saved => timeline_colors.retained,
                            State::Queued => timeline_colors.queued, State::PartlySent => timeline_colors.partly_sent,
                            State::Preparing => timeline_colors.preparing,
                            State::Waiting => timeline_colors.waiting, State::Unavailable | State::Oversized => timeline_colors.unavailable, State::Checking => timeline_colors.checking,
                            State::PreparedEarlier => timeline_colors.prepared_earlier, State::Pending => timeline_colors.pending,
                        }
                    };
                    let fill_colors = self.reading_theme.timeline_fill_colors();
                    // Join neighbors of one color so no seam shows between them.
                    let mut track_colors: Vec<(std::ops::Range<usize>, u32)> = Vec::new();
                    for run in track_runs.iter() {
                        let Some(range) = track_span.display_range(run.range.clone()) else { continue; };
                        let fill = track_color(run.state, fill_colors);
                        match track_colors.last_mut() {
                            Some((last, color)) if *color == fill && last.end == range.start => last.end = range.end,
                            _ => track_colors.push((range, fill)),
                        }
                    }
                    let hover_preview = self.timeline_hover.filter(|&(revision, _)| {
                        revision == chapter_control_revision && !settings_open && held_seek.is_none()
                    }).and_then(|(_, index)| {
                        let target = track_span.display_index(index)?;
                        let (state, label) = if !completed && failed_sentence == Some(index) {
                            (State::Unavailable, "Could not speak")
                        } else {
                            // Past segments describe progress on hover. A held
                            // seek reports the audio available for replay.
                            let state = if index < before {
                                crate::timeline_runs::state_at(&track_runs, index)?
                            } else {
                                seek_state_at(index)?
                            };
                            (state, seek_label_at(index, state))
                        };
                        let label = format!("{label} · {}/{speakable_total}", target + 1);
                        let card = timeline_preview_card(label.clone(), track_color(state, timeline_colors), None, palette)
                            .id("chapter-hover-preview").role(gpui::Role::Tooltip).aria_label(label);
                        Some((target, card))
                    });
                    let seek_preview = preview_summary.map(|summary| timeline_preview_card(summary,
                        track_color(if preview_failed { State::Unavailable } else { preview_state }, timeline_colors),
                        Some(preview_remaining.unwrap_or_else(|| "Remaining time unavailable".into())), palette)
                        .id("chapter-seek-preview"));
                    let (track_seek_preview, track_hover_preview) = if short_landscape {
                        // Give the preview space beside the committed position and live queue.
                        landscape_seek_preview = seek_preview.or_else(|| hover_preview.map(|(_, card)| card))
                            .map(|card| card.absolute().left(px(12.)).right(player_width + px(12.)).bottom(px(27.)).text_sm());
                        (None, None)
                    } else {
                        (seek_preview, hover_preview)
                    };
                    let progress = div().id("chapter-progress").flex_shrink_0().px(player_gutter).text_sm()
                        .when(pin_footer, |panel| panel.flex().flex_col().flex_1().min_h_0())
                        .child(div().id(format!("chapter-timeline-{chapter_timeline_revision}")).relative().flex().flex_row()
                            .items_center().w_full().h(px(44.)).flex_shrink_0()
                            .role(gpui::Role::Slider).accessibility_id("focus-preserve:range-on-action:chapter-timeline")
                            .focusable().aria_label("Chapter progress")
                            .when(!settings_open, |slider| slider.tab_index(0).focus_visible(keyboard_outline))
                            .aria_disabled(settings_open)
                            .aria_description(slider_description)
                            .aria_orientation(gpui::Orientation::Horizontal)
                            .aria_min_numeric_value(1.0).aria_max_numeric_value(speakable_total as f64)
                            .aria_numeric_value(crate::chapter_seek::committed_accessible_value(
                                display_current, speakable_total).unwrap_or(1.0)).aria_numeric_value_step(1.0)
                            .on_key_down(move |event, _, cx| {
                                let modifiers = event.keystroke.modifiers;
                                if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function || modifiers.shift { return; }
                                let handled = key_reader.update(cx, |this, cx| {
                                    let current = this.sentence_index.clamp(speakable_start, total - 1);
                                    let Some(target) = crate::chapter_seek::keyboard_seek_target(
                                        event.keystroke.key.as_str(), current, &key_span) else { return false; };
                                    if !this.compact_tools_open && !this.search_open && !this.speed_selector_open
                                        && this.leokani_consent.is_none() && this.timeline_drag.is_none() && this.chapter == chapter
                                        && target != current
                                        && this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &key_book)) {
                                        this.seek_and_play(chapter, target, true, cx);
                                    }
                                    true
                                }).unwrap_or(false);
                                if handled { cx.stop_propagation(); }
                            })
                            .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _, cx| increment(cx))
                            .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _, cx| decrement(cx))
                            // The experimental Android adapter maps its scroll
                            // actions to ScrollUp/Down rather than Increment/Decrement.
                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| increment_scroll(cx))
                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| decrement_scroll(cx))
                            .on_a11y_action(gpui::AccessibleAction::ScrollRight, move |_, _, cx| increment_horizontal(cx))
                            .on_a11y_action(gpui::AccessibleAction::ScrollLeft, move |_, _, cx| decrement_horizontal(cx))
                            .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                                let Some(gpui::accesskit::ActionData::NumericValue(value)) = data else { return; };
                                let Some(target) = crate::chapter_seek::sentence_at_accessible_value(*value, speakable_total)
                                    .and_then(|index| value_span.source_index(index)) else { return; };
                                let _ = value_reader.update(cx, |this, cx| {
                                    if this.compact_tools_open || this.search_open || this.speed_selector_open || this.leokani_consent.is_some() || this.chapter != chapter
                                        || !this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &value_book)) { return; }
                                    if target != this.sentence_index { this.seek_and_play(chapter, target, true, cx); }
                                });
                            })
                            .child(gpui::canvas(move |bounds, _, _| measured_bounds.set(Some(bounds)), {
                                let player_height = player_height.clone();
                                move |bounds, _, window, _| {
                                    let center_y = bounds.origin.y + bounds.size.height * 0.5;
                                    let (rail_height, radius) = (px(14.), px(5.));
                                    let rail = gpui::Bounds::new(
                                        gpui::point(bounds.origin.x, center_y - rail_height * 0.5),
                                        gpui::size(bounds.size.width, rail_height),
                                    );
                                    window.paint_quad(gpui::fill(rail, rgb(fill_colors.pending)).corner_radii(radius));
                                    // One solid strip: segments meet on whole device pixels.
                                    let scale = window.scale_factor();
                                    let edge = |sentence: usize| {
                                        let x = f32::from(bounds.size.width) * (sentence as f32 / speakable_total as f32);
                                        px((x * scale).round() / scale)
                                    };
                                    for (range, fill) in track_colors {
                                        if fill == fill_colors.pending { continue; }
                                        let (left, right) = (edge(range.start), edge(range.end));
                                        if right <= left { continue; }
                                        // Follow the rounded ends, also for a first or last run narrower than the curve.
                                        let from_end = |x: gpui::Pixels| f32::from(x.min(bounds.size.width - x).max(px(0.)));
                                        let curve = f32::from(radius);
                                        let nearest = from_end((left + right) * 0.5);
                                        let narrow = right - left < radius && nearest < curve;
                                        let inset = if narrow {
                                            px(curve - (curve * curve - (curve - nearest).powi(2)).max(0.).sqrt())
                                        } else { px(0.) };
                                        let round = |at_end: bool| if at_end && !narrow { radius } else { px(0.) };
                                        let (first, last) = (round(range.start == 0), round(range.end == speakable_total));
                                        let segment = gpui::Bounds::new(
                                            gpui::point(bounds.origin.x + left, center_y - rail_height * 0.5 + inset),
                                            gpui::size(right - left, rail_height - inset * 2.),
                                        );
                                        window.paint_quad(gpui::fill(segment, rgb(fill)).corner_radii(gpui::Corners {
                                            top_left: first, bottom_left: first, top_right: last, bottom_right: last,
                                        }));
                                    }
                                    let marker_fraction = crate::chapter_seek::marker_fraction(
                                        display_current, speakable_total, completed).unwrap_or(0.);
                                    let marker_bounds = |fraction: f32, width: gpui::Pixels, height: gpui::Pixels| {
                                        let width = width.min(bounds.size.width);
                                        let left = (bounds.size.width * fraction - width * 0.5)
                                            .clamp(px(0.), bounds.size.width - width);
                                        gpui::Bounds::new(gpui::point(bounds.origin.x + left, center_y - height * 0.5),
                                            gpui::size(width, height))
                                    };
                                    // A gap in the bar keeps the thumb readable over every color.
                                    let gap = marker_bounds(marker_fraction, px(9.), rail_height);
                                    window.paint_quad(gpui::fill(gap, rgb(palette.bar)));
                                    let thumb = marker_bounds(marker_fraction, px(4.), px(26.));
                                    window.paint_quad(gpui::fill(thumb, rgb(palette.text)).corner_radii(px(2.)));
                                    if let Some(fraction) = display_preview.and_then(|target|
                                        crate::chapter_seek::marker_fraction(target, speakable_total, false))
                                    {
                                        let preview = marker_bounds(fraction, px(3.), px(26.));
                                        window.paint_quad(gpui::fill(preview, rgb(palette.accent)).corner_radii(px(1.5)));
                                    }
                                    let reader = drag_reader.clone();
                                    let book = drag_book.clone();
                                    let player_height = player_height.clone();
                                    window.on_mouse_event(move |event: &gpui::TouchDragEvent, phase, window, cx| {
                                        if settings_open { return; }
                                        if phase != gpui::DispatchPhase::Bubble { return; }
                                        let current_viewport = reader_visible_size(window.viewport_size());
                                        if event.phase == gpui::TouchPhase::Started {
                                            if !window.is_window_active() || current_viewport != seek_viewport
                                                || !bounds.contains(&event.start_position) || bounds.size.width <= px(0.) { return; }
                                            window.prevent_default();
                                        }
                                        let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                                        let target = crate::chapter_seek::sentence_at_fraction(fraction, speakable_total)
                                            .and_then(|index| drag_span.source_index(index));
                                        #[cfg(feature = "diagnostic-timeline-touch")]
                                        log::info!("timeline_touch phase={:?} start={:?} position={:?} bounds={:?} fraction={fraction} target={target:?}",
                                            event.phase, event.start_position, event.position, bounds);
                                        let _ = reader.update(cx, |this, cx| {
                                            if this.compact_tools_open || this.search_open || this.speed_selector_open || this.leokani_consent.is_some() { return; }
                                            if !this.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, &book)) || this.chapter != chapter { return; }
                                            if this.timeline_drag.as_ref().is_some_and(|drag| drag.viewport != current_viewport) {
                                                this.set_timeline_drag(None);
                                                cx.notify();
                                                return;
                                            }
                                            match event.phase {
                                                gpui::TouchPhase::Started => {
                                                    if let Some(sentence) = target {
                                                        this.set_timeline_drag(Some(TimelineDrag {
                                                            book: book.clone(), chapter, sentence, viewport: seek_viewport,
                                                            footer_height: player_height.get(),
                                                        }));
                                                        cx.notify();
                                                    }
                                                }
                                                gpui::TouchPhase::Moved => {
                                                    if let Some(drag) = this.timeline_drag.as_mut()
                                                        .filter(|drag| Arc::ptr_eq(&drag.book, &book) && drag.chapter == chapter) {
                                                        if let Some(target) = target.filter(|target| *target != drag.sentence) {
                                                            drag.sentence = target;
                                                            cx.notify();
                                                        }
                                                    }
                                                }
                                                gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled => {
                                                    let owned = this.timeline_drag.as_ref().is_some_and(|drag|
                                                        Arc::ptr_eq(&drag.book, &book) && drag.chapter == chapter);
                                                    if owned {
                                                        this.set_timeline_drag(None);
                                                        if event.phase == gpui::TouchPhase::Ended && window.is_window_active() {
                                                            if let Some(target) = target { this.seek_and_play(chapter, target, true, cx); }
                                                        }
                                                        cx.notify();
                                                    }
                                                }
                                            }
                                        });
                                    });
                                }
                            }).absolute().inset_0())
                            .when_some(track_seek_preview, |track, card| {
                                track.child(card.absolute().left_0().right_0().bottom(px(42.)))
                            })
                            .when_some(track_hover_preview, |track, (index, card)| {
                                let offset = gpui::relative((index as f32 + 0.5) / speakable_total as f32);
                                track.child(div().absolute().top_0().left(offset).size(px(0.))
                                    .child(gpui::anchored().anchor(gpui::Anchor::BottomCenter)
                                        .snap_to_window_with_margin(px(8.))
                                        .child(card.text_xs().whitespace_nowrap())))
                            })
                            .when(!settings_open, |track| track
                                .on_mouse_move(cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                                    let Some(bounds) = hover_bounds.get() else { return; };
                                    if event.pressed_button.is_some() || this.timeline_drag.is_some()
                                        || this.search_open || this.compact_tools_open || this.speed_selector_open
                                        || this.leokani_consent.is_some() || this.chapter != chapter
                                        || !this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &hover_book))
                                        || bounds.size.width <= px(0.) { return; }
                                    let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                                    let target = crate::chapter_seek::sentence_at_fraction(fraction, speakable_total)
                                        .and_then(|index| hover_span.source_index(index))
                                        .map(|source| (chapter_control_revision, source));
                                    if target != this.timeline_hover {
                                        this.timeline_hover = target;
                                        cx.notify();
                                    }
                                }))
                                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                    if !*hovered && this.timeline_hover.is_some_and(|(revision, _)| revision == chapter_control_revision) {
                                        this.timeline_hover = None;
                                        cx.notify();
                                    }
                                })))
                            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                let Some(bounds) = bounds.get() else { return; };
                                if this.compact_tools_open || this.search_open || this.speed_selector_open || this.leokani_consent.is_some() || this.chapter != chapter
                                    || !this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &click_book))
                                    || bounds.size.width <= px(0.) { return; }
                                let fraction = (event.position.x - bounds.origin.x) / bounds.size.width;
                                if let Some(sentence) = crate::chapter_seek::sentence_at_fraction(fraction, speakable_total)
                                    .and_then(|index| click_span.source_index(index)) {
                                    this.seek_and_play(chapter, sentence, true, cx);
                                }
                            })));
                    let details = div().id(format!("timeline-details-{chapter_control_revision}")).min_h(px(48.)).flex().flex_col().justify_center()
                            .when(compact_chapter_heading, |button| button.line_height(px(20.)))
                            .role(gpui::Role::Button).accessibility_id("focus-preserve:timeline-details").focusable()
                            .when(!settings_open, |button| button.track_focus(&self.timeline_details_focus).focus_visible(keyboard_outline))
                            .aria_label(details_label)
                            .aria_disabled(settings_open)
                            .aria_expanded(self.timeline_details_open)
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        if this.chapter == chapter && this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &details_accessible_book))
                                            && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.toggle_timeline_details(cx);
                                        }
                                    });
                                }
                            })
                            .when(portrait_readout, |button| button.pb_1().gap(px(2.))
                                .child(div().flex().items_center().gap_2()
                                    .child(div().flex_1().min_w_0().flex().flex_wrap().justify_between().gap_x_3()
                                        .child(progress_left("compact-chapter-left", "Chapter", chapter_left_label.as_deref(),
                                            crate::reading_progress::percent_left(display_before, speakable_total), palette))
                                        .child(progress_left("compact-book-left", "Book", book_left_label.as_deref(),
                                            book_position.and_then(|(before, total)|
                                                crate::reading_progress::percent_left(before, total)), palette)))
                                    .child(div().flex_shrink_0()
                                        .child(player_icon(PlayerIcon::Details { expanded: self.timeline_details_open }, palette.muted))))
                                .child(div().flex().flex_wrap().items_center().justify_between().gap_x_3()
                                    .text_color(rgb(palette.muted))
                                    .child(div().child(format!("Sentence {} of {speakable_total}", display_current + 1)))
                                    .when(checking_retained, |row| row.child(div().child("Checking audio…")))
                                    .when(!checking_retained && sentences_ahead > 0, |row| row.child(
                                        div().id("compact-preloaded").flex().items_center().gap(px(6.)).role(gpui::Role::Label)
                                            .aria_label(format!("{preloaded_ahead} of the next {sentences_ahead} sentences preloaded"))
                                            .child(div().size(px(8.)).flex_shrink_0().rounded_full().bg(rgb(fill_colors.retained)))
                                            .child(div().text_color(rgb(palette.text)).child(format!("{preloaded_ahead}/{sentences_ahead}")))
                                            .child("preloaded")))))
                            .when(!portrait_readout, |button| button.child(div().flex().flex_row().items_center().justify_between()
                                .child(div().min_w_0().flex_1().flex().flex_col().text_color(rgb(palette.text))
                                    .child(div().truncate().font_weight(FontWeight::MEDIUM).child(timeline_visual_summary)))
                                .child(if compact_player {
                                    div().pl_2().flex_shrink_0().flex().items_center().gap_1().text_color(rgb(palette.text))
                                        .child("Details")
                                        .child(player_icon(PlayerIcon::Details { expanded: self.timeline_details_open }, palette.text))
                                } else {
                                    div().px_2().flex().items_center().text_color(rgb(palette.accent))
                                        .child(if self.timeline_details_open { "Hide details" } else { "Details" })
                                })))
                            .when(compact_player && !inline_chapter_stats && !portrait_readout, |button| {
                                let estimate = |id, label, value: Option<&str>| {
                                    let value = value.unwrap_or("—");
                                    let value = value.strip_prefix("at least ")
                                        .map_or_else(|| value.to_owned(), |duration| format!("≥{duration}"));
                                    inline_timeline_stat(id, label, &value, palette.muted, palette.accent)
                                        .flex_shrink_0().whitespace_nowrap()
                                };
                                button.child(div().id("timeline-time-summary").flex().flex_wrap()
                                    .gap_x(px(12.)).text_xs()
                                    .child(estimate("compact-chapter-left", "Chapter left", chapter_left_label.as_deref()))
                                    .child(estimate("compact-book-left", remaining_scope, book_left_label.as_deref())))
                            })
                            .when_some(compact_completion.filter(|_| short_landscape), |button, message|
                                button.child(div().text_xs().text_color(rgb(palette.muted)).child(message)))
                            .when(short_live_queue && !portrait_readout, |button| button
                                .child(audio_readout()
                                    .when_some(tts_coverage, |row, covered| row.child(div().child(format!("TTS {covered}/{speakable_total}"))))
                                    .child(div().child(format!("{queued} queued")))
                                    .when_some(ready_now, |row, ready| row.child(div().child(format!("{ready} ready ahead"))))
                                    .when(waiting > 0, |row| row.child(div().child(format!("{waiting} to prepare"))))
                                    .when(ahead > 0, |row| row.child(div().child(format!("{ahead} sent ahead"))))))
                            .when(short_landscape && !short_live_queue && !portrait_readout, |button| button.child(audio_readout()
                                .when_some(audio_status.as_ref(), |row, label| row.child(div().child(label.clone())))
                                .when_some(pinned_queue_visual.as_ref(), |row, (queue, sent)| row.child(div().child(queue.clone()))
                                    .when_some(sent.as_ref(), |row, sent| row.child(div().child(sent.clone()))))
                                .when_some(compact_live_queue.as_ref(), |row, counts| row.children(counts.iter().cloned().map(|count| div().child(count))))))
                            .when(!short_landscape && !portrait_readout && (compact_sentence.is_some() || audio_status.is_some()), |button|
                                button.child(audio_readout().when_some(audio_status.filter(|_| !compact_player || !self.timeline_details_open), |row, counts|
                                    row.child(div().min_w_0().child(counts)))))
                            .when_some(prepared_earlier_label.filter(|_| short_landscape), |button, label| button.child(
                                div().text_color(rgb(palette.muted)).child(label)))
                            .when_some(saved_audio_label.as_ref().filter(|_| short_landscape), |button, label| button.child(
                                div().text_color(rgb(palette.muted)).child(label.clone())))
                            .when_some(compact_failure.filter(|_| short_landscape), |button, failure| button.child(
                                div().text_color(rgb(palette.text)).child(failure)))
                            .when_some(oversized_label.filter(|_| short_landscape), |button, label| button.child(
                                div().text_color(rgb(palette.text)).child(label)))
                            .when_some(chapter_completion.filter(|_| short_landscape), |button, message| button.child(
                                div().text_color(rgb(palette.text)).child(message)))
                            .when_some(next_chapter_preparation.filter(|_| short_landscape), |button, label| button.child(
                                div().text_color(rgb(palette.muted)).child(label)))
                            .when(waiting_for_audio && startup_buffer.is_none() && short_landscape, |button| button.child(
                                div().text_color(rgb(palette.text)).child(crate::playback_status::WAITING_FOR_AUDIO)))
                            .on_click(cx.listener(move |this, event, window, cx| {
                                if this.chapter == chapter && this.book.as_ref().is_some_and(|book| Arc::ptr_eq(book, &details_book))
                                    && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                    this.toggle_timeline_details(cx);
                                    if this.timeline_details_open && matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                        window.focus(&this.timeline_stats_focus, cx);
                                    }
                                }
                            }));
                    let tts_status = || tts_coverage.map_or_else(|| "Checking saved audio…".into(), |covered| {
                        let percent = crate::reading_progress::percent(covered, speakable_total).unwrap_or(0);
                        format!("{covered}/{speakable_total} ({percent}%)")
                    });
                    let chapter_left_status = || chapter_left_label.clone();
                    let book_left_status = || book_left_label.clone();
                    let stt_status = || stt_coverage.map(|percent| format!("{chapter_aligned}/{speakable_total} ({percent}%)"));
                    let passed_status = || format!("{display_before}/{speakable_total} ({chapter_percent}%)");
                    let book_status = || book_percent.map(|value| format!("{}.{}%", value / 10, value % 10));
                    let stat_colors = reading_theme.timeline_stat_colors();
                    let tts_color = if tts_coverage.is_some() { stat_colors.tts } else { palette.muted };
                    let detail_stat = |id, label, value| timeline_grid_stat(id, label, value, palette);
                    let detail_heading = |label: &'static str| div().text_xs().font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.text)).child(label);
                    let detail_row = |left: Option<gpui::AnyElement>, right: Option<gpui::AnyElement>| {
                        (left.is_some() || right.is_some()).then(|| div().flex().items_start().gap_x(px(12.))
                            .children(left).children(right))
                    };
                    // Keep seeking and the details toggle visible while the
                    // status and statistics scroll independently.
                    let details_reader = cx.entity().downgrade();
                    let with_details = |panel: gpui::Stateful<gpui::Div>| {
                        panel.when(self.timeline_details_open, |panel| {
                            // Label and value share one left edge in both columns; the
                            // lower fade on the viewport shows that more follows.
                            let stats = div().id("timeline-overview").flex().flex_col().gap_y(px(10.))
                                .rounded_md().bg(rgb(palette.sheet)).px(px(12.)).py(px(10.))
                                .when(compact_player && !short_landscape, |card| card.mt(px(6.)))
                                // The same estimates stay visible just above on phones.
                                .children((!portrait_readout).then(|| detail_row(
                                    Some(detail_stat("timeline-stat-chapter-left", "Chapter left", chapter_left_status().unwrap_or_else(|| "—".into()))),
                                    Some(detail_stat("timeline-stat-book-left", remaining_scope, book_left_status().unwrap_or_else(|| "—".into()))),
                                )).flatten())
                                .children(detail_row(
                                    Some(detail_stat("timeline-stat-tts", "Audio prepared", tts_status())),
                                    Some(detail_stat("timeline-stat-stt", "Word timing", stt_status()
                                        .or_else(|| (word_timed > 0).then(|| format!("{word_timed}/{speakable_total}")))
                                        .unwrap_or_else(|| "—".into()))),
                                ))
                                .children(detail_row(
                                    Some(detail_stat("timeline-stat-sentence", "Current sentence", format!("{}/{speakable_total}", display_current + 1))),
                                    book_status().map(|value| detail_stat("timeline-stat-book", "Book progress", value)),
                                ))
                                .children(detail_row(
                                    Some(detail_stat("timeline-stat-passed", "Chapter played", passed_status())),
                                    reading_page.map(|(current, total)| detail_stat("timeline-stat-page", "Page", format!("{current}/{total}"))),
                                ));
                            let finish = self.finish_estimate.as_ref().filter(|estimate|
                                Arc::ptr_eq(&estimate.session, &self.alive) && self.finish_estimate_key()
                                    .is_some_and(|current| crate::pace_estimate::compatible_finish_keys(current, estimate.key)));
                            let estimates = (chapter_time.is_some() || finish.is_some() || pace.is_some()).then(|| {
                                div().flex().flex_col().gap_y(px(8.)).px(px(12.)).pt(px(12.))
                                    .child(detail_heading("Listening estimates"))
                                    .children(detail_row(
                                        chapter_time.as_deref().map(|value| detail_stat("timeline-stat-chapter-time", "Chapter time", value.to_owned())),
                                        finish.map(|estimate| detail_stat("timeline-stat-finish", "Estimated finish", format!("~{}", estimate.text))),
                                    ))
                                    .children(detail_row(
                                        pace.map(|tenths| detail_stat("timeline-stat-pace", "Estimated pace",
                                            format!("{}.{} sentences/min", tenths / 10, tenths % 10))),
                                        None,
                                    ))
                            });
                            panel.child(div()
                                .id("timeline-details-content")
                                // A definite height makes the statistics panel
                                // a scroll viewport; max-height alone allowed
                                // its contents to push the player off-screen.
                                .when(!compact_player, |panel| panel.h(visible_height * 0.20).overflow_y_scroll().track_scroll(&self.timeline_scroll)
                                    .when(stats_keyboard, focus_statistics)
                                    .role(gpui::Role::ScrollView).aria_label("Chapter statistics")
                                    .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                        let reader = details_reader.clone();
                                        move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_timeline_accessibly(true, cx)); }
                                    })
                                    .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                        let reader = details_reader.clone();
                                        move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_timeline_accessibly(false, cx)); }
                                    }))
                                .child(stats)
                                .children(estimates)
                                .child(div().flex().flex_col().px(px(12.)).pt(px(12.)).gap_y(px(2.))
                                    .child(detail_heading("Audio preparation"))
                                    .when_some(preparation_label.clone().filter(|_| compact_player), |panel, label|
                                        panel.child(timeline_stat("timeline-stat-current-preparation", label, palette.muted)))
                                    .child(timeline_stat("timeline-stat-prepared-total", format!("Prepared so far: {chapter_prepared}/{speakable_total} ({}%)",
                                        crate::reading_progress::percent(chapter_prepared, speakable_total).unwrap_or(0)), palette.text))
                                    .when(saved_audio_count > 0, |panel| panel.child(timeline_stat("timeline-stat-saved-audio",
                                        format!("Kept for next time: {saved_audio_count}/{speakable_total}"), palette.text)))
                                    .child(timeline_stat("timeline-stat-timed-session", format!("With word timing: {word_timed}/{speakable_total}"), palette.text))
                                    .when(duplicate_heading, |panel| panel.child(timeline_stat("timeline-stat-duplicate-heading", "Duplicate heading skipped", palette.muted))))
                                .child(div().flex().flex_col().px(px(12.)).pt(px(12.)).pb(px(20.)).gap_y(px(2.))
                                    .child(detail_heading("Timeline key").id("timeline-stat-key").role(gpui::Role::Label).aria_label("Timeline key"))
                                    .children([
                                        [(fill_colors.played, "Played"), (fill_colors.current, "Current")],
                                        [(fill_colors.retained, "Preloaded"), (fill_colors.timed, "Preloaded, words aligned")],
                                        [(fill_colors.preparing, "Preparing"), (fill_colors.waiting, "Waiting")],
                                        [(fill_colors.pending, "Not prepared"), (fill_colors.prepared_earlier, "Prepared earlier")],
                                        [(fill_colors.unavailable, "Could not prepare"), (0, "")],
                                    ].into_iter().map(|pair| {
                                        div().flex().flex_row().gap_2().children(pair.into_iter().filter(|(_, label)| !label.is_empty()).map(|(color, label)| {
                                            div().flex_1().min_w_0().flex().items_center().gap_2()
                                                .child(div().flex_shrink_0().w(px(10.)).h(px(10.)).rounded_full().bg(rgb(color)))
                                                .child(div().text_color(rgb(palette.text)).child(label))
                                        }))
                                    }))
                                    .when(checking_retained, |panel| panel.child(div().flex().items_center().gap_2()
                                        .child(div().flex_shrink_0().w(px(10.)).h(px(10.)).rounded_full().bg(rgb(fill_colors.checking)))
                                        .child(div().text_color(rgb(palette.text)).child("Checking audio"))))
                                    .child(div().text_color(rgb(palette.muted))
                                        .child("Time estimates follow playback speed. Prepared audio may be removed from the cache."))))
                        })
                    };
                    let status = div().id("timeline-status-scroll")
                        .when(compact_player && !short_landscape, |panel| panel.max_h(if self.timeline_details_open {
                            (visible_height * 0.19).min(px(118.))
                        } else if font_scale >= 1.75 {
                            px(24.)
                        } else if font_scale > 1.2 { px(72.) } else {
                            (visible_height * 0.48 - px(88.)).max(px(44.))
                        }).overflow_y_scroll().track_scroll(&self.timeline_scroll)
                            .when(stats_keyboard, focus_statistics)
                            .when(self.timeline_details_open || font_scale > 1.2, |panel| panel.role(gpui::Role::ScrollView)
                                .aria_label(if self.timeline_details_open { "Chapter statistics" } else { "Chapter status" })
                                .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_timeline_accessibly(true, cx)); }
                                })
                                .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_timeline_accessibly(false, cx)); }
                                })));
                    // With Details open on a phone, the overview leads the scroll
                    // area; notices and recovery actions follow it.
                    let details_lead = compact_player && self.timeline_details_open;
                    let mut with_details = Some(with_details);
                    let status = if details_lead { (with_details.take().unwrap())(status) } else { status };
                    let mut with_details = move |panel: gpui::Stateful<gpui::Div>| match with_details.take() {
                        Some(add_details) => add_details(panel),
                        None => panel,
                    };
                    let status = status
                        .when({
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { (!compact_player || self.timeline_details_open) && !self.installing && failed > 0 }
                            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { false }
                        }, |panel| {
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            {
                                let book = self.book.as_ref().unwrap().clone();
                                let accessible_book = book.clone();
                                let focus = self.sentence_index;
                                let reader = cx.entity().downgrade();
                                panel.child(div().id(format!("retry-failed-preparation-{chapter_control_revision}-{focus}")).min_h(px(48.))
                                    .flex().items_center().text_color(rgb(palette.accent))
                                    .role(gpui::Role::Button).aria_label("Retry failed chapter preparation")
                                    .aria_disabled(settings_open).when(!settings_open, |button| button.focusable())
                                    .child("Retry preparation")
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = reader.update(cx, |this, cx| this.retry_failed_preparation(&accessible_book, chapter, focus, cx));
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| this.retry_failed_preparation(&book, chapter, focus, cx))))
                            }
                            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { panel }
                        })
                        .when_some(visual_prepared_status, |panel, status| panel.child(div().text_color(rgb(palette.muted))
                            .child(status)))
                        .when({
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { !checking_retained && (self.playing || preload_active) && retained_untimed > 0 }
                            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { false }
                        }, |panel| {
                            #[cfg(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { panel.child(div().text_color(rgb(palette.text)).child(format!(
                                "Retained without word timing: {retained_untimed}"))) }
                            #[cfg(not(all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { panel }
                        })
                        .when_some(visual_loading_status,
                            |panel, status| panel.child(div().text_color(rgb(palette.muted)).child(status)))
                        .when_some(preparation_label.as_ref().filter(|_| !portrait_readout && !(compact_player && self.timeline_details_open)), |panel, label| {
                            panel.child(div().text_color(rgb(palette.muted)).child(label.clone()))
                        })
                        .when({
                            #[cfg(narrator_fast_cached_start)]
                            { retiring_preparation.is_some() && preparation.is_none() && !checking_retained }
                            #[cfg(not(narrator_fast_cached_start))]
                            { false }
                        }, |panel| {
                            #[cfg(narrator_fast_cached_start)]
                            { let sentence = retiring_preparation.and_then(|(_, sentence)| track_span.display_index(sentence));
                              panel.child(div().text_color(rgb(palette.muted)).child(sentence
                                  .map(|sentence| format!("Finishing prepared sentence {}…", sentence + 1))
                                  .unwrap_or_else(|| "Finishing prepared speech…".into()))) }
                            #[cfg(not(narrator_fast_cached_start))]
                            { panel }
                        })
                        .when(show_voice_install && details_in_reading_pane, |panel| panel
                            .child(div().text_color(rgb(palette.muted)).child("Install a voice to start listening."))
                            .child(self.missing_voice_actions(cx)))
                        .when({
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { crate::playback_status::can_retry_preload(self.chapter_preload_error, self.playing, self.installing) }
                            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { false }
                        }, |panel| {
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            {
                                let book = self.book.as_ref().unwrap().clone();
                                let accessible_book = book.clone();
                                let reader = cx.entity().downgrade();
                                panel.child(div().id("retry-chapter-preparation").min_h(px(48.))
                                    .flex().items_center().text_color(rgb(palette.accent))
                                    .role(gpui::Role::Button).focusable().aria_label("Retry chapter preparation")
                                    .child("Retry chapter preparation")
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = reader.update(cx, |this, cx| this.retry_chapter_preload(&accessible_book, chapter, cx));
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| this.retry_chapter_preload(&book, chapter, cx))))
                            }
                            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { panel }
                        })
                        .when(preload_active && {
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { self.chapter_preload_error == Some(crate::playback_status::PRELOAD_NEEDS_WORD_TIMING) }
                            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { false }
                        }, |panel| panel.child(div().text_color(rgb(palette.muted))
                            .child("Preparing audio without word timing.")))
                        .when(preload_active && {
                            #[cfg(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                            { self.chapter_preload_error == Some(crate::playback_status::PRELOAD_WORD_TIMING_LOAD_FAILED) }
                            #[cfg(not(all(feature = "reader-chapter-preload", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                            { false }
                        }, |panel| panel.child(div().text_color(rgb(palette.text))
                            .child(crate::playback_status::PRELOAD_WORD_TIMING_LOAD_FAILED)))
                        .when(!self.installing && !reader_controls_blocked
                            && !timing_warning_shown && self.preload_offers_word_timing_download(),
                            |panel| panel.child(self.word_timing_recovery_button(false, cx)))
                        .when_some(timing_status_for_details, |panel, status| panel
                            .child(timeline_stat("landscape-word-timing-warning", status, palette.muted))
                            .child(self.word_timing_recovery_button(timing_restart_needed, cx)))
                        .when(missing_pronunciation_hint, |panel| panel.child(
                            div().text_color(rgb(palette.text)).child("Pronunciation files are missing. Reinstall Leokani in Settings.")))
                        .when_some(completion.filter(|message| !compact_player ||
                            (self.timeline_details_open && message.contains(" · "))), |panel, message| panel.child(
                            div().text_color(rgb(palette.muted)).child(message)));
                    if short_landscape {
                        landscape_status = Some(with_details(status));
                        root.child(progress.child(details))
                    } else {
                        let status = if !self.timeline_details_open || !compact_player {
                            chapter_status_above_track = Some(status.flex_shrink_0().mx(player_left).px(player_gutter).text_sm());
                            self.timeline_details_open.then(|| with_details(div().id("chapter-details")).flex_shrink_0())
                        } else {
                            // A soft lower edge instead of a hard clip through the card.
                            Some(div().id("chapter-details-frame").relative().flex_shrink_0()
                                .child(with_details(status))
                                .child(div().absolute().left_0().right_0().bottom_0().h(px(20.))
                                    .bg(gpui::linear_gradient(180.,
                                        gpui::linear_color_stop(gpui::rgba(palette.bar << 8), 0.),
                                        gpui::linear_color_stop(rgb(palette.bar), 1.)))))
                        };
                        // Keep the track at the original touch target when cache
                        // updates change the number of status rows during a seek.
                        root.child(progress.child(div().id("chapter-progress-readout").flex().flex_col()
                            .when(pin_footer, |content| content.flex_1().min_h_0().overflow_y_scroll())
                            .child(details.flex_shrink_0())
                            .when(inline_chapter_stats, |content| {
                                // Optional alignment and changing times must not add a row below the slider.
                                let stat = |id, label, value: &str, color| inline_timeline_stat(id, label, value, palette.text, color)
                                    .min_w_0().truncate();
                                let row = || div().flex().items_center().justify_between().gap_x_3();
                                content.child(div().id("inline-chapter-stats").flex_shrink_0().flex().flex_col().gap_y_1()
                                    .role(gpui::Role::Group).aria_label("Chapter statistics")
                                    .child(row().child(stat("timeline-stat-tts", "TTS", &tts_status(), tts_color))
                                        .when_some(stt_status(), |row, value| row.child(stat("timeline-stat-stt", "STT", &value, stat_colors.stt)))
                                        .when_some(chapter_time.as_deref(), |row, value| row.child(stat("timeline-stat-chapter-time", "Time", value, palette.text))))
                                    .child(row().child(stat("timeline-stat-passed", "Passed", &passed_status(), palette.accent))
                                        .when_some(book_status(), |row, value| row.child(stat("timeline-stat-book", "Book", &value, stat_colors.book)))
                                        .when_some(chapter_left_status(), |row, value| row.child(stat("timeline-stat-chapter-left", "Chapter left", &value, palette.accent)))
                                        .when_some(book_left_status(), |row, value| row.child(stat("timeline-stat-book-left", remaining_scope, &value, palette.accent)))))
                            })
                            .children(status)))
                    }
                })
                .when_some(self.jump_origin.as_ref().filter(|(book, chapter, sentence)| !self.search_open && !self.compact_tools_open
                    && (*chapter, *sentence) != (self.chapter, self.sentence_index)
                    && self.book.as_ref().is_some_and(|current| Arc::ptr_eq(current, book))), |root, (book, chapter, sentence)| {
                    let label = format!("Back to {}", book.place_name(*chapter, *sentence));
                    let reader = cx.weak_entity();
                    root.child(div().flex().flex_shrink_0().justify_center().px(player_gutter).pt_1()
                        .child(div().id("return-from-jump").min_h(px(48.)).max_w_full().px_4().flex().items_center().gap_2().rounded_full()
                            .bg(rgb(palette.sheet)).text_sm().text_color(rgb(palette.accent))
                            .role(gpui::Role::Button).focusable().aria_label(label.clone())
                            .child(div().flex_shrink_0().child("‹")).child(div().min_w_0().truncate().child(label))
                            .on_click(cx.listener(|this, _, _, cx| this.return_from_jump(cx)))
                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                let _ = reader.update(cx, |this, cx| this.return_from_jump(cx));
                            })))
                })
                .when(self.book.is_some() && (show_sentence_navigation || follow_suspended)
                    && (!compact_player || !self.search_open || !keyboard_visible), |root| {
                    let navigation = div()
                        .flex()
                        .flex_row()
                        .when(pin_footer, |row| row.flex_shrink_0())
                        .when(show_sentence_navigation, |row| row.justify_between())
                        .when(!show_sentence_navigation, |row| row.justify_center())
                        .when(compact_player && show_sentence_navigation, |row| row.px(player_gutter).pt_1().gap_2())
                        .when(compact_player && !show_sentence_navigation, |row| row.px(player_gutter).pt_1())
                        .when(!compact_player, |row| row.px_5().py_1())
                        .text_sm()
                        .when(show_sentence_navigation, |row| row.child(
                            div()
                                .id("previous-sentence")
                                .min_w(px(48.)).min_h(px(48.)).flex().items_center()
                                .when(compact_player && show_sentence_navigation, |button| button.flex_1().min_w_0().justify_center()
                                    .rounded_md().bg(rgb(palette.sheet)))
                                .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                                .when(!reader_controls_blocked, |button| button.focusable())
                                .aria_label("Previous sentence")
                                .on_a11y_action(gpui::AccessibleAction::Click, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                        if this.book.is_some() && (!compact_player || this.timeline_details_open)
                                            && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.select_adjacent_sentence(false, cx);
                                        }
                                    }); }
                                })
                                .child(if label_sentence_controls { "‹ Sentence" } else { "‹" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if (!compact_player || this.timeline_details_open)
                                        && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                        this.select_adjacent_sentence(false, cx);
                                    }
                                })),
                        ))
                        .child(
                            div()
                                .id("follow")
                                .min_w(px(48.)).min_h(px(48.)).flex().items_center()
                                .when(compact_player && show_sentence_navigation, |button| button.flex_1().min_w_0().justify_center()
                                    .rounded_md().bg(rgb(palette.sheet)))
                                .when(compact_player && !show_sentence_navigation, |button| button.px_4().rounded_full()
                                    .bg(rgb(palette.sheet)).text_color(rgb(palette.accent)))
                                .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                                .when(!reader_controls_blocked, |button| button.focusable())
                                .aria_label(if self.follow_reading { "Follow on" }
                                    else if self.follow_enabled { "Resume follow" }
                                    else { "Follow off" })
                                .on_a11y_action(gpui::AccessibleAction::Click, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                        if this.book.is_some() && (!compact_player || this.timeline_details_open || this.follow_manual_suspension.is_active())
                                            && this.follow_enabled == follow_enabled && this.follow_reading == follow_reading
                                            && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.toggle_follow_reading(cx);
                                        }
                                    }); }
                                })
                                .child(if self.follow_reading { "Follow on" }
                                    else if self.follow_enabled && compact_player && !show_sentence_navigation { "Back to current sentence" }
                                    else if self.follow_enabled { "Resume follow" }
                                    else { "Follow off" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if (!compact_player || this.timeline_details_open || this.follow_manual_suspension.is_active())
                                        && this.follow_enabled == follow_enabled && this.follow_reading == follow_reading
                                        && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                        this.toggle_follow_reading(cx);
                                    }
                                })),
                        )
                        .when(show_sentence_navigation, |row| row.child(
                            div()
                                .id("next-sentence")
                                .min_w(px(48.)).min_h(px(48.)).flex().items_center()
                                .when(compact_player && show_sentence_navigation, |button| button.flex_1().min_w_0().justify_center()
                                    .rounded_md().bg(rgb(palette.sheet)))
                                .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                                .when(!reader_controls_blocked, |button| button.focusable())
                                .aria_label("Next sentence")
                                .on_a11y_action(gpui::AccessibleAction::Click, {
                                    let reader = cx.entity().downgrade();
                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                        if this.book.is_some() && (!compact_player || this.timeline_details_open)
                                            && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.select_adjacent_sentence(true, cx);
                                        }
                                    }); }
                                })
                                .child(if label_sentence_controls { "Sentence ›" } else { "›" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if (!compact_player || this.timeline_details_open)
                                        && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                        this.select_adjacent_sentence(true, cx);
                                    }
                                })),
                        ));
                    if short_landscape {
                        landscape_navigation = Some(navigation);
                        root
                    } else if !show_sentence_navigation {
                        // A temporary follow control must fit above the chapter track.
                        compact_follow_prompt = Some(navigation.flex_shrink_0());
                        root
                    } else {
                        root.child(navigation)
                    }
                });
            let landscape_scroll = short_landscape.then(|| {
                div().id("landscape-chapter-details").flex_1().min_h_0().flex().flex_col()
                    .px(px(12.)).text_sm().overflow_y_scroll().track_scroll(&self.timeline_scroll)
                    .when(stats_keyboard, focus_statistics)
                    .role(gpui::Role::ScrollView).aria_label(if self.timeline_details_open { "Chapter statistics" } else { "Chapter status" })
                    .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                        let reader = cx.weak_entity();
                        move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_timeline_accessibly(true, cx)); }
                    })
                    .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                        let reader = cx.weak_entity();
                        move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_timeline_accessibly(false, cx)); }
                    })
                    .children(details_voice_loading)
                    .children(landscape_status.map(|status| status.flex_shrink_0()))
                    .children(landscape_navigation.map(|navigation| navigation.flex_shrink_0()))
            });
            let (landscape_overlay, landscape_inline) = if details_in_reading_pane {
                (landscape_scroll.map(|panel| div().absolute().top(status_bar_height + reader_header_height).bottom(system_navigation_padding)
                    .left_0().right(player_width).flex().flex_col().bg(rgb(palette.bar)).occlude()
                    .child(panel).children(details_playback_recovery).children(details_install_notice)), None)
            } else {
                (None, landscape_scroll)
            };
            let chapter_player = chapter_player.children(landscape_inline);
            let player = div().id("reader-player").role(gpui::Role::Group).aria_hidden(covered)
                .flex().flex_col().flex_shrink_0()
                .when_some(pinned_footer_height, |player, height| player.h(height))
                .when(short_landscape, |player| player.absolute().right_0().top(status_bar_height).bottom_0()
                    .w(player_width).bg(rgb(palette.bar)))
                .when(!short_landscape && self.book.is_some() && !tight_ime, |player| {
                    player.relative().px(player_left).bg(gpui::linear_gradient(180.,
                        gpui::linear_color_stop(rgb(palette.background), 0.),
                        gpui::linear_color_stop(rgb(palette.bar), 1.)))
                        .child(gpui::canvas(move |bounds, _, _| player_height.set(Some(bounds.size.height)),
                            move |bounds, _, window, _| window.paint_quad(gpui::fill(gpui::Bounds::new(
                                bounds.origin, gpui::size(bounds.size.width, px(1.))), rgb(palette.border))))
                            .absolute().inset_0())
                })
                .child(chapter_player)
                .when(!tight_ime && self.book.is_some(), |root| root.child(
                    div().flex().flex_col().when(pin_footer, |transport| transport.flex_shrink_0())
                        .child(div().flex().flex_row().items_center().justify_between().pt_1()
                        .pb(transport_bottom_padding).px(transport_inset)
                        .when(wrap_transport, |row| row.flex_wrap())
                        .text_sm()
                        .child(div().id("footer-speed").w(transport_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center()
                            .role(gpui::Role::Button).aria_disabled(self.compact_tools_open || self.search_open || self.speed_changing || self.leokani_consent.is_some())
                            .when(!self.compact_tools_open && !self.search_open && self.leokani_consent.is_none(), |button| {
                                button.track_focus(&self.speed_button_focus.clone().tab_stop(!self.speed_changing))
                                    .focus_visible(keyboard_outline)
                            })
                            .aria_label(format!("Playback speed {}×", self.playback_speed as f32 / 100.0))
                            .aria_expanded(self.speed_selector_open)
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| this.toggle_footer_speed(cx));
                                }
                            })
                            .child(div().font_weight(FontWeight::MEDIUM).text_color(rgb(palette.muted))
                                .child(if self.speed_changing { "…".into() } else { format!("{}×", self.playback_speed as f32 / 100.0) }))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_footer_speed(cx))))
                        .child(div().id(format!("footer-previous-chapter-{chapter_control_revision}")).w(transport_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center()
                            .role(gpui::Role::Button).accessibility_id("focus-preserve:footer-previous-chapter").aria_label("Previous chapter")
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                let book = self.book.clone();
                                let chapter = self.chapter;
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        this.navigate_footer_chapter(&book, chapter, false, cx);
                                    });
                                }
                            })
                            .when(can_previous_chapter && !reader_controls_blocked, |button| button.tab_index(0).focus_visible(keyboard_outline))
                            .aria_disabled(!can_previous_chapter || reader_controls_blocked)
                            .text_color(rgb(if can_previous_chapter { palette.text } else { palette.muted }))
                            .when(!can_previous_chapter, |button| button.aria_description("No previous chapter"))
                            .child(player_icon(PlayerIcon::Previous, if can_previous_chapter { palette.text } else { palette.muted }))
                            .when(can_previous_chapter, |button| {
                                let book = self.book.clone();
                                let chapter = self.chapter;
                                button.on_click(cx.listener(move |this, _, _, cx| this.navigate_footer_chapter(&book, chapter, false, cx)))
                            }))
                        .child(div().id("skip-back-approx").w(transport_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center()
                            .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                            .when(!reader_controls_blocked, |button| button.tab_index(0).focus_visible(keyboard_outline))
                            .aria_label("Skip back approximately 15 seconds").child(div().size(px(36.)).rounded_full().bg(rgb(palette.sheet))
                                .flex().items_center().justify_center().child("−15"))
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        if this.book.is_some() && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.skip_approximately_fifteen_seconds(false, cx);
                                        }
                                    });
                                }
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                    this.skip_approximately_fifteen_seconds(false, cx);
                                }
                            })))
                        // A retained accessibility node must not change its
                        // meaning from Pause to Resume (or Play) after a state
                        // transition. Separate node identities fence old actions.
                        .child(div().id(if bundled_sky_loading { "footer-bundled-sky-setup" } else { play_label }).w(play_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center().rounded(px(17.))
                            .role(gpui::Role::Button).accessibility_id("focus-preserve:reader-transport")
                            .aria_disabled(reader_controls_blocked || bundled_sky_loading)
                            .when(!reader_controls_blocked && !bundled_sky_loading, |button| button.track_focus(&self.transport_focus).focus_visible(keyboard_outline))
                            .aria_label(play_label)
                            .when_some(transport_status, |button, status| button.aria_description(status))
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        #[cfg(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache")))]
                                        let pending = this.pending_play.is_some();
                                        #[cfg(not(all(feature = "reader-preload-alignment-handoff", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
                                        let pending = false;
                                        if !bundled_sky_loading && !this.bundled_sky_loading()
                                            && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none()
                                            && crate::playback_status::transport_action(this.playing, this.paused, pending).1 == play_label {
                                            this.toggle_play(cx);
                                        }
                                    });
                                }
                            })
                            .bg(rgb(palette.sheet)).border_1().border_color(rgb(palette.border)).text_color(rgb(palette.text))
                            .child(if play_loading && self.highlight_motion {
                                div().with_animation("transport-loading", Animation::new(Duration::from_millis(1000)).repeat_synced().with_max_fps(15.),
                                    move |element, progress| element.child(player_loading_icon(palette.text, progress))).into_any_element()
                            } else if play_loading { player_loading_icon(palette.text, 0.).into_any_element() }
                            else if play_text == "Cancel" { div().text_size(px(14.)).child(play_text).into_any_element() } else {
                                player_icon(if play_text == "Pause" { PlayerIcon::Pause } else { PlayerIcon::Play }, palette.text).into_any_element()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !bundled_sky_loading && !this.bundled_sky_loading()
                                    && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() { this.toggle_play(cx); }
                            })))
                        .child(div().id("skip-forward-approx").w(transport_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center()
                            .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                            .when(!reader_controls_blocked, |button| button.tab_index(0).focus_visible(keyboard_outline))
                            .aria_label("Skip forward approximately 15 seconds").child(div().size(px(36.)).rounded_full().bg(rgb(palette.sheet))
                                .flex().items_center().justify_center().child("+15"))
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        if this.book.is_some() && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.skip_approximately_fifteen_seconds(true, cx);
                                        }
                                    });
                                }
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                    this.skip_approximately_fifteen_seconds(true, cx);
                                }
                            })))
                        .child(div().id(format!("footer-next-chapter-{chapter_control_revision}")).w(transport_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center()
                            .role(gpui::Role::Button).accessibility_id("focus-preserve:footer-next-chapter").aria_label("Next chapter")
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                let book = self.book.clone();
                                let chapter = self.chapter;
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        this.navigate_footer_chapter(&book, chapter, true, cx);
                                    });
                                }
                            })
                            .when(can_next_chapter && !reader_controls_blocked, |button| button.tab_index(0).focus_visible(keyboard_outline))
                            .aria_disabled(!can_next_chapter || reader_controls_blocked)
                            .text_color(rgb(if can_next_chapter { palette.text } else { palette.muted }))
                            .when(!can_next_chapter, |button| button.aria_description("No next chapter"))
                            .child(player_icon(PlayerIcon::Next, if can_next_chapter { palette.text } else { palette.muted }))
                            .when(can_next_chapter, |button| {
                                let book = self.book.clone();
                                let chapter = self.chapter;
                                button.on_click(cx.listener(move |this, _, _, cx| this.navigate_footer_chapter(&book, chapter, true, cx)))
                            }))
                        .child(div().id("footer-settings").w(transport_control_width).h(transport_control_height).flex_shrink_0().flex().items_center().justify_center()
                            .role(gpui::Role::Button).aria_disabled(reader_controls_blocked)
                            .when(!reader_controls_blocked, |button| button.track_focus(&self.settings_button_focus).focus_visible(keyboard_outline))
                            .aria_label("Settings").child(player_icon(PlayerIcon::Settings, palette.text))
                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| {
                                        if this.book.is_some() && !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                            this.toggle_settings(cx);
                                        }
                                    });
                                }
                            })
                            .on_click(cx.listener(|this, event, window, cx| {
                                if !this.compact_tools_open && !this.search_open && !this.speed_selector_open && this.leokani_consent.is_none() {
                                    this.click_settings_toggle(event, window, cx);
                                }
                            }))))
                ));
            div().flex().flex_col().size_full().relative().font_family(self.interface_font)
                .when(cfg!(feature = "reader-ime-viewport"), |root| root.h(visible_height))
                .bg(rgb(palette.background)).text_color(rgb(palette.text))
                .child(reader).children(portrait_voice_loading)
                .children(chapter_activity).children(chapter_status_above_track).children(compact_follow_prompt).child(player)
                .children(landscape_overlay).children(landscape_seek_preview)
                .when(!tight_ime && self.book.is_some() && self.speed_selector_open, |root| {
                    let bottom = px(if wrap_transport { 128. } else { 80. });
                    let max_height = (visible_height - bottom - px(16.)).max(px(0.));
                    let choice_width = px(72.);
                    let choice_height = px(44.);
                    let columns = if max_height < choice_height * 3. && player_width >= choice_width * 3. + px(8.) { 3 }
                        else if max_height < choice_height * FOOTER_SPEEDS.len() as f32
                            && player_width >= choice_width * 2. + px(8.) { 2 } else { 1 };
                    let choices_height = choice_height * FOOTER_SPEEDS.len().div_ceil(columns) as f32;
                    root.child(div().id("footer-speed-dismiss").absolute().inset_0().occlude()
                        .on_click(cx.listener(|this, _, _, cx| { this.speed_selector_open = false; cx.notify(); })))
                    .child(div().id("footer-speed-choices").absolute().left(player_left + px(4.)).bottom(bottom)
                        .w(choice_width * columns as f32).h(choices_height.min(max_height))
                        .rounded_md().bg(rgb(palette.sheet)).occlude().text_sm()
                        .when(choices_height > max_height, |panel| panel.overflow_y_scroll().track_scroll(&self.speed_scroll)
                            .role(gpui::Role::ScrollView).aria_label("Playback speed options")
                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                let reader = cx.weak_entity();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_speed_accessibly(true, cx)); }
                            })
                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                let reader = cx.weak_entity();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_speed_accessibly(false, cx)); }
                            }))
                        .child(div().flex().flex_wrap().children(FOOTER_SPEEDS.into_iter().enumerate().map(|(index, (speed, label))| {
                            let selected = self.playback_speed == speed;
                            let outline = if selected { palette.selected_text } else { palette.accent };
                            let reader = cx.weak_entity();
                            div().id(format!("footer-speed-{speed}")).w(choice_width).h(choice_height)
                                .flex_shrink_0().flex().items_center().justify_center().rounded_md()
                                .role(gpui::Role::RadioButton).track_focus(&self.speed_choice_focus[index])
                                .focus_visible(move |style| style.border_2().border_color(rgb(outline)))
                                .when(choices_height > max_height, |choice| choice.reveal_on_keyboard_focus(&self.speed_scroll))
                                .aria_label(format!("Playback speed {label}"))
                                .aria_toggled(if selected { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                .text_color(rgb(palette.text))
                                .when(selected, |choice| choice.bg(rgb(palette.accent)).text_color(rgb(palette.selected_text)))
                                .child(label).on_click(cx.listener(move |this, event, window, cx| {
                                    if this.select_footer_speed(speed, cx) && matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                        window.focus(&this.speed_button_focus, cx);
                                    }
                                }))
                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                    let _ = reader.update(cx, |this, cx| this.select_footer_speed(speed, cx));
                                })
                        }))))
                })
                .when(self.search_open, |root| {
                    let search_fills_screen = compact_player && !tight_ime;
                    root.child(
                        div()
                            .id("search-panel").absolute().top_0().left_0().w_full()
                            // Results use the whole phone screen, down to the keyboard.
                            .when(search_fills_screen, |view| view.h(visible_height))
                            .bg(rgb(palette.background)).occlude()
                            .px_5().pt(status_bar_height - px(4.))
                            .when(compact, |view| view.pb_1())
                            .when(!compact, |view| view.pb_2())
                            .flex()
                            .flex_col()
                            .when(compact, |view| view.gap_1())
                            .when(!compact, |view| view.gap_2())
                            .child(
                                div().flex().flex_row().items_center().gap_2()
                                    .child(div().flex_1().min_w_0()
                                        .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, window, cx| {
                                            if this.search_input.read(cx).focus_handle(cx).is_focused(window) {
                                                reopen_focused_keyboard();
                                            }
                                        }))
                                        .child(Input::new(&self.search_input)
                                            .bg(rgb(palette.bar)).text_color(rgb(palette.text))))
                                    .when(!self.search_input.read(cx).value().is_empty(), |row| row.child(
                                        div().id("clear-search-query").min_w(px(48.)).min_h(px(48.))
                                            .role(gpui::Role::Button).tab_index(0).focus_visible(keyboard_outline).aria_label("Clear search")
                                            .flex().items_center().justify_center().text_sm().text_color(rgb(palette.muted)).child("Clear")
                                            .on_click(cx.listener(|this, _, window, cx| this.clear_search_query(window, cx)))
                                    ))
                                    .child(
                                        div().id("close-search").min_w(px(48.)).min_h(px(48.))
                                        .role(gpui::Role::Button).tab_index(0).focus_visible(keyboard_outline).aria_label("Close search")
                                        .flex().items_center().justify_center().text_sm().text_color(rgb(palette.muted))
                                        .child("Close").on_click(
                                            cx.listener(|this, event, window, cx| {
                                                this.close_search(window, cx);
                                                if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                                    window.focus(&this.search_button_focus, cx);
                                                }
                                            }),
                                        ),
                                    ),
                            )
                            .child({
                                let query = self.search_input.read(cx).value().trim().to_string();
                                let status = if self.search_pending { Some("Searching…".to_string()) }
                                    else if !query.is_empty() && !reader_search::is_searchable(&query) { Some("Type at least 2 characters".to_string()) }
                                    else if self.search_done && self.search_total == 0 { Some("No matches found".to_string()) }
                                    else if self.search_done { Some(format!("{} {}", self.search_total,
                                        if self.search_total == 1 { "match" } else { "matches" })) }
                                    else { None };
                                let pager = ((self.search_done && self.search_total > 50) || self.search_pager_pending.is_some()).then(|| {
                                    let pending = self.search_pager_pending.is_some();
                                    let (page_epoch, total, offset, count) = self.search_pager_pending.unwrap_or(
                                        (self.search_epoch.current(), self.search_total, self.search_offset, self.search_results.len()));
                                    let previous = offset.checked_sub(50);
                                    let next = offset.checked_add(count).filter(|next| *next < total);
                                    let step = |id: String, label: &'static str, symbol: &'static str, focus: &'static str, target: Option<usize>| {
                                        div().id(id)
                                            .when(target.is_some(), |button| button.accessibility_id(focus))
                                            .min_w(px(48.)).min_h(px(48.)).flex().items_center().justify_center().text_2xl()
                                            .role(gpui::Role::Button).aria_label(label)
                                            .when(target.is_some(), |button| button.focusable())
                                            .when(!pending && target.is_some(), |button| button.tab_index(0).focus_visible(keyboard_outline))
                                            .aria_disabled(pending || target.is_none())
                                            .text_color(rgb(if !pending && target.is_some() { palette.accent } else { palette.border }))
                                            .child(symbol)
                                            .when_some(target, |button, offset| button.on_click(cx.listener(move |this, _, _, cx| {
                                                this.change_search_page(offset, page_epoch, cx);
                                            })))
                                    };
                                    div().flex().flex_shrink_0().items_center()
                                        .child(step(format!("search-previous-page-{page_epoch}"), "Previous search results", "‹",
                                            "focus-preserve:search-previous-page", previous))
                                        .child(div().text_sm().text_color(rgb(palette.muted)).child(format!("{}–{}", offset + 1, offset + count)))
                                        .child(step(format!("search-next-page-{page_epoch}"), "Next search results", "›",
                                            "focus-preserve:search-next-page", next))
                                });
                                div().flex().flex_shrink_0().items_center().justify_between().gap_2()
                                    .when_some(status.filter(|_| !tight_ime), |row, status| row.child(
                                        div().text_sm().text_color(rgb(palette.muted)).child(status)))
                                    .children(pager)
                            })
                            .when(!self.search_results.is_empty(), |view| {
                                let result_epoch = self.search_epoch.current();
                                // A pager action that becomes disabled has no
                                // focusable successor. Move focus to the first
                                // result instead of dropping it at the boundary.
                                let focus_fallback = if self.search_done && self.search_total > 50 && self.search_offset == 0 {
                                    Some("focus-successor:search-previous-page")
                                } else if self.search_done && self.search_total > 50
                                    && self.search_offset.saturating_add(self.search_results.len()) >= self.search_total {
                                    Some("focus-successor:search-next-page")
                                } else { None };
                                view.child(
                                    div()
                                        .id(("search-results-scroll", self.search_offset))
                                        // Keep a scrollable result visible even when a landscape
                                        // keyboard leaves very little space above the IME.
                                        .when(search_fills_screen, |results| results.flex_1().min_h_0()
                                            .when(!keyboard_visible, |results| results.pb(system_navigation_padding)))
                                        .when(!search_fills_screen, |results| results.max_h(visible_height * if tight_ime { 0.30 } else { 0.60 }))
                                        // Browsing results needs the space more than the keyboard does.
                                        .on_scroll_wheel({
                                            let input = self.search_input.read(cx).focus_handle(cx);
                                            move |_, window, cx| if input.is_focused(window) {
                                                window.blur(cx);
                                                gpui_mobile::hide_keyboard();
                                            }
                                        })
                                        .overflow_y_scroll()
                                        .track_scroll(&self.search_scroll)
                                        .role(gpui::Role::ScrollView).aria_label("Search results")
                                        .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                            let reader = cx.entity().downgrade();
                                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_search_accessibly(true, cx)); }
                                        })
                                        .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                            let reader = cx.entity().downgrade();
                                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_search_accessibly(false, cx)); }
                                        })
                                        .children(
                                            self.search_results
                                                .iter()
                                                .cloned()
                                                .enumerate()
                                                .map(|(index, result)| {
                                                    let chapter = self
                                                        .book
                                                        .as_ref()
                                                        .and_then(|book| book.chapters.get(result.chapter_index));
                                                    let title = self.book.as_ref().map(|book| book.place_name(result.chapter_index, result.sentence_index)).unwrap_or_default();
                                                    let sentence = chapter.and_then(|chapter| chapter.sentences.get(result.sentence_index))
                                                        .map(|sentence| sentence.text.clone()).unwrap_or_default();
                                                    let (label, match_range) = crate::search_context::excerpt(&sentence, &result.bytes, 30, 46)
                                                        .map(|(text, range)| (text, Some(range)))
                                                        .unwrap_or((sentence, None));
                                                    let match_background = match_range.clone().map(|range|
                                                        (range, gpui::Hsla::from(rgb(self.reading_theme.search_match_background()))));
                                                    let match_style = match_range.map(|range| (range, HighlightStyle {
                                                            color: Some(rgb(palette.text).into()),
                                                            ..Default::default()
                                                        }));
                                                    let percent = self.speech_index.as_ref()
                                                        .and_then(|index| index.book_position(result.chapter_index, result.sentence_index))
                                                        .and_then(|(before, total)| crate::reading_progress::position_percent(before, total));
                                                    let accessible_label = if result.page_number > 0 {
                                                        format!("{title}, chapter {}, page {}{}. {label}", result.chapter_index + 1, result.page_number,
                                                            percent.map(|percent| format!(", {percent}% through the book")).unwrap_or_default())
                                                    } else { format!("{title}. {label}") };
                                                    // Name each chapter once, above its first match on this page.
                                                    let starts_chapter = index.checked_sub(1).and_then(|previous| self.search_results.get(previous))
                                                        .is_none_or(|previous| previous.chapter_index != result.chapter_index
                                                            || self.book.as_ref().is_some_and(|book|
                                                                book.navigation.current(previous.chapter_index, previous.sentence_index)
                                                                    != book.navigation.current(result.chapter_index, result.sentence_index)));
                                                    let accessible_result = result.clone();
                                                    let accessible_reader = cx.entity().downgrade();
                                                    div()
                                                        .id(format!("search-result-{result_epoch}-{index}"))
                                                        .when(index == 0, |row| row.when_some(focus_fallback, |row, id| row.accessibility_id(id)))
                                                        .min_h(px(48.)).py_2().flex().flex_col().flex_shrink_0().gap_1()
                                                        .when(starts_chapter && index > 0, |row| row.mt_1().pt_3().border_t_1().border_color(rgb(palette.border)))
                                                        .role(gpui::Role::Button).track_focus(&self.search_result_focus[index])
                                                        .focus_visible(keyboard_outline).aria_label(accessible_label)
                                                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
                                                            let _ = accessible_reader.update(cx, |this, cx| this.open_result(accessible_result.clone(), result_epoch, window, cx));
                                                        })
                                                        .when(starts_chapter, |row| row.child(div().min_w_0().truncate().text_sm()
                                                            .font_weight(FontWeight::SEMIBOLD).text_color(rgb(palette.accent)).child(title)))
                                                        .child(div().flex().items_start().gap_4()
                                                            .child(div().flex_1().min_w_0().text_sm().text_color(rgb(palette.muted)).child(
                                                                StyledText::new(label).with_highlights(match_style.into_iter())
                                                                    .with_rounded_backgrounds(match_background)))
                                                            .child(div().flex_shrink_0().min_w(gpui::rems(4.5)).flex().justify_end().gap(px(6.))
                                                                .whitespace_nowrap().text_sm()
                                                                .when(result.page_number > 0, |place| place.child(div().text_color(rgb(palette.text))
                                                                    .child(format!("p. {}", result.page_number))))
                                                                .when_some(percent, |place, percent| place.child(div().text_color(rgb(palette.muted))
                                                                    .child(format!("{percent}%"))))))
                                                        .on_click(cx.listener(move |this, event, window, cx| {
                                                            this.open_result(result.clone(), result_epoch, window, cx);
                                                            if !this.search_open && matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                                                window.focus(&this.search_button_focus, cx);
                                                            }
                                                        }))
                                                }),
                                        ),
                                )
                            }),
                    )
                })
                .when(!tight_ime && !self.search_open && self.compact_tools_open, |root| {
                    let section = self.settings_section;
                    let settings_width = viewport.width.min(px(560.));
                    let contents = section == SettingsSection::Contents;
                    let has_book_options = self.imported_appearance.is_some()
                        || self.imported_follow.is_some() || self.imported_playback.is_some()
                        || (cfg!(feature = "experimental-sky") && self.imported_voice.is_some());
                    let section_heading = |label: &'static str| div().px_5().pt_3().pb_1().text_sm()
                        .font_weight(FontWeight::SEMIBOLD).text_color(rgb(palette.text)).child(label);
                    // Group labels inside a padded settings block match the tab's first heading.
                    let group_label = |label: &'static str| div().pb_2().font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.text)).child(label);
                    let tabs = div().id("settings-sections").flex().flex_shrink_0().px(px(12.))
                        .border_b_1().border_color(rgb(palette.border))
                        .role(gpui::Role::TabList).aria_label("Settings sections")
                        .children(SettingsSection::ALL.into_iter()
                            .filter(|tab| *tab != SettingsSection::Book || has_book_options)
                            .map(|tab| {
                                let selected = section == tab || (tab == SettingsSection::About && section == SettingsSection::Notices);
                                let reader = cx.weak_entity();
                                div().id(("settings-section", tab as usize)).relative().min_w_0().flex_1()
                                    .min_h(px(48.)).flex().items_center().justify_center()
                                    .text_size(_window.rem_size() * 0.78)
                                    .text_color(rgb(if selected { palette.text } else { palette.muted }))
                                    .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                    .role(gpui::Role::Tab).focusable().aria_label(tab.label()).aria_selected(selected)
                                    .when(settings_keyboard, |button| button.tab_index(0).focus_visible(settings_outline))
                                    .child(tab.label())
                                    .when(selected, |button| button.child(div().absolute().bottom_0().left(px(12.))
                                        .right(px(12.)).h(px(2.)).rounded_full().bg(rgb(palette.accent))))
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = reader.update(cx, |reader, cx| reader.select_settings_section(tab, cx));
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| this.select_settings_section(tab, cx)))
                            }));
                    root.child(div().id("settings-scrim").absolute().inset_0().bg(gpui::rgba(0x00000080)).occlude()
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_settings(cx))))
                        .child(div().id("secondary-controls").absolute().bottom_0()
                            .left((viewport.width - settings_width) * 0.5).w(settings_width)
                            .h((visible_height - status_bar_height).max(px(0.))).flex().flex_col()
                            .rounded_t_lg().occlude().pb(system_navigation_padding).bg(rgb(palette.sheet))
                            .role(gpui::Role::Dialog).aria_label(if contents { "Contents" } else { "Reader settings" })
                            .child(div().flex().flex_shrink_0().min_h(px(52.)).items_center().justify_between()
                                .pl_5().pr_3()
                                .child(div().text_size(px(23.)).font_weight(FontWeight::SEMIBOLD).child(if contents { "Contents" } else { "Settings" }))
                                .child(div().id("close-settings").min_w(px(48.)).min_h(px(48.)).rounded_full()
                                    .flex().items_center().justify_center()
                                    .role(gpui::Role::Button).focusable().aria_label(if contents { "Close contents" } else { "Close settings" })
                                    .when(settings_keyboard, |button| button.track_focus(&self.settings_close_focus).focus_visible(settings_outline))
                                    .child(reader_header_icon(ReaderHeaderIcon::Close, palette.text))
                                    .on_click(cx.listener(|this, event, window, cx| this.click_settings_toggle(event, window, cx)))))
                            .when(!contents, |panel| panel.child(tabs))
                            .when(contents, |panel| panel.child(div().flex_shrink_0().border_b_1().border_color(rgb(palette.border))))
                            .child(div().id("settings-content").flex_1().min_h_0().overflow_y_scroll().pb_4()
                            .track_scroll(&self.settings_scroll)
                            .role(gpui::Role::ScrollView).aria_label(if contents { "Chapters" } else { "Settings options" })
                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_settings_accessibly(true, cx)); }
                            })
                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, {
                                let reader = cx.entity().downgrade();
                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| this.scroll_settings_accessibly(false, cx)); }
                            })
                                .when(section == SettingsSection::Reading, |panel| panel
                                    .child(section_heading("Appearance"))
                                    .child(div().id("reading-theme").px_5().py_2().text_sm()
                                        .role(gpui::Role::RadioGroup).aria_label("Reading theme")
                                        .child(div().flex().gap_2().children([
                                            Some(crate::reader_theme::Theme::Dark), Some(crate::reader_theme::Theme::Sepia), Some(crate::reader_theme::Theme::Light), None,
                                        ].into_iter().map(|theme| {
                                            let selected = theme.map_or(self.theme_follows_system, |theme| !self.theme_follows_system && self.reading_theme == theme);
                                            let (name, label) = theme.map_or(("system", "System"), |theme| (theme.name(), theme.label()));
                                            let choose = move |reader: &mut Self, cx: &mut Context<Self>| match theme {
                                                Some(theme) => reader.set_reading_theme(theme, cx),
                                                None => reader.follow_system_theme(cx),
                                            };
                                            let reader = cx.weak_entity();
                                            div().id(format!("theme-{name}")).min_h(px(48.)).flex_1().min_w_0()
                                                .rounded_md().flex().items_center().justify_center()
                                                .bg(rgb(if selected { palette.highlight } else { palette.background }))
                                                .text_color(rgb(palette.text)).role(gpui::Role::RadioButton).focusable()
                                                .aria_label(format!("Theme: {label}"))
                                                .aria_toggled(if selected { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                                .when(settings_keyboard, settings_control).child(label)
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = reader.update(cx, |reader, cx| {
                                                        if reader.compact_tools_open && reader.settings_section == SettingsSection::Reading {
                                                            choose(reader, cx);
                                                        }
                                                    });
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| choose(this, cx)))
                                        }))))
                                    .child(
                                        div().flex().flex_row().items_center().gap_2().px_5().py_2().text_sm()
                                            .child(div().id("text-size-label").flex_1().role(gpui::Role::Label)
                                                .aria_label(format!("Text size: {}", self.reading_text_size))
                                                .child(format!("Text size · {}", self.reading_text_size)))
                                            .child(div().id("text-size-down").min_w(px(48.)).min_h(px(48.)).flex().items_center().justify_center()
                                                .rounded_md().bg(rgb(palette.background)).child("A−")
                                                .role(gpui::Role::Button).focusable().aria_label("Decrease text size")
                                                .when(settings_keyboard, settings_control)
                                                .on_click(cx.listener(|this, _, _, cx| this.adjust_text_size(false, cx)))
                                                .on_a11y_action(gpui::AccessibleAction::Click, {
                                                    let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                        if this.compact_tools_open && this.sleep_display_generation == generation { this.adjust_text_size(false, cx); }
                                                    }); }
                                                }))
                                            .child(div().id("text-size-up").min_w(px(48.)).min_h(px(48.)).flex().items_center().justify_center()
                                                .rounded_md().bg(rgb(palette.background)).child("A+")
                                                .role(gpui::Role::Button).focusable().aria_label("Increase text size")
                                                .when(settings_keyboard, settings_control)
                                                .on_click(cx.listener(|this, _, _, cx| this.adjust_text_size(true, cx)))
                                                .on_a11y_action(gpui::AccessibleAction::Click, {
                                                    let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                                    move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                        if this.compact_tools_open && this.sleep_display_generation == generation { this.adjust_text_size(true, cx); }
                                                    }); }
                                                }))
                                    )
                                    .child(div().id("auto-scroll-preference").px_5().min_h(px(48.)).text_sm()
                                        .role(gpui::Role::Switch).focusable().aria_label("Follow current sentence")
                                        .when(settings_keyboard, settings_control)
                                        .aria_toggled(if self.follow_enabled { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                        .flex().flex_row().items_center().justify_between().gap_3()
                                        .child(div().flex_1().min_w_0()
                                            .child("Follow current sentence"))
                                        .child(settings_switch(self.follow_enabled, palette))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.set_follow_preference(!this.follow_enabled, cx);
                                        }))
                                        .on_a11y_action(gpui::AccessibleAction::Click, {
                                            let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                            let enabled = self.follow_enabled;
                                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                if this.compact_tools_open && this.sleep_display_generation == generation && this.follow_enabled == enabled {
                                                    this.set_follow_preference(!enabled, cx);
                                                }
                                            }); }
                                        }))
                                    .child(div().id("follow-position").px_5().py_2().text_sm()
                                        .child(group_label("Auto-scroll position"))
                                        .child(div().flex().flex_row().gap_2().children(
                                            [crate::reading_follow::FollowPosition::Top, crate::reading_follow::FollowPosition::Center]
                                                .into_iter().map(|position| {
                                                    let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                                    div().id(format!("follow-position-{}", position.label()))
                                                    .role(gpui::Role::RadioButton).focusable().aria_label(format!("Auto-scroll position: {}", position.label()))
                                                    .when(settings_keyboard, settings_control)
                                                    .aria_toggled(if self.follow_position == position { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                                    .flex_1().min_w_0().min_h(px(48.)).flex().items_center().justify_center().rounded_md()
                                                    .bg(rgb(palette.background)).text_color(rgb(palette.text))
                                                    .when(self.follow_position == position, |button| button.bg(rgb(palette.highlight)).text_color(rgb(palette.text)))
                                                    .child(position.label()).on_click(cx.listener(move |this, _, _, cx| this.set_follow_position(position, cx)))
                                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                        let _ = reader.update(cx, |this, cx| {
                                                            if this.compact_tools_open && this.sleep_display_generation == generation {
                                                                this.set_follow_position(position, cx);
                                                            }
                                                        });
                                                    })
                                                }))))
                                    .child(div().id("precise-word-timing").px_5().min_h(px(48.)).text_sm()
                                        .role(gpui::Role::Switch).focusable().aria_label("Precise word timing")
                                        .when(settings_keyboard, settings_control)
                                        .aria_toggled(if self.precise_word_timing { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                        .flex().flex_row().items_center().justify_between().gap_3()
                                        .child(div().flex_1().min_w_0()
                                            .child("Precise word timing"))
                                        .child(settings_switch(self.precise_word_timing, palette))
                                        .on_click(cx.listener(|this, _, _, cx| this.toggle_precise_word_timing(cx)))
                                        .on_a11y_action(gpui::AccessibleAction::Click, {
                                            let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                            let enabled = self.precise_word_timing;
                                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                if this.compact_tools_open && this.sleep_display_generation == generation && this.precise_word_timing == enabled {
                                                    this.toggle_precise_word_timing(cx);
                                                }
                                            }); }
                                        }))
                                )
                                .when(section == SettingsSection::About, |panel| panel.child(self.about_panel(palette, cx)))
                                .when(section == SettingsSection::Notices, |panel| panel.child(self.notices_panel(palette, cx)))
                                .when(section == SettingsSection::Playback, |panel| panel
                                    .child(div().id("playback-speed").px_5().pt_3().pb_2().text_sm()
                                        .child(group_label("Playback speed"))
                                        .when(self.speed_changing, |section| section.child(div().pb_2().text_color(rgb(palette.muted)).child("Changing playback speed…")))
                                        .child(div().flex().flex_col().gap_2().children(
                                            [(50, "0.5×"), (75, "0.75×"), (100, "1×"), (125, "1.25×"), (150, "1.5×"), (200, "2×")]
                                                .chunks(if compact || font_scale > 1.0 { 3 } else { 6 }).map(|row|
                                                div().flex().flex_row().gap_2().children(row.iter().copied().map(|(speed, label)| {
                                                    let reader = cx.weak_entity();
                                                    let generation = self.sleep_display_generation;
                                                    div().id(format!("playback-speed-{speed}"))
                                                    .role(gpui::Role::RadioButton).focusable().aria_label(format!("Playback speed: {label}"))
                                                    .when(settings_keyboard && !self.speed_changing, settings_control)
                                                    .aria_toggled(if self.playback_speed == speed { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                                    .flex_1().min_w(px(48.)).min_h(px(48.)).flex().items_center().justify_center().rounded_md()
                                                    .bg(rgb(palette.background)).text_color(rgb(palette.text))
                                                    .when(self.playback_speed == speed, |button| button.bg(rgb(palette.highlight)).text_color(rgb(palette.text)))
                                                    .child(label).on_click(cx.listener(move |this, _, _, cx| this.set_playback_speed(speed, cx)))
                                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                        let _ = reader.update(cx, |this, cx| {
                                                            if this.compact_tools_open && this.sleep_display_generation == generation { this.set_playback_speed(speed, cx); }
                                                        });
                                                    })
                                                }))))))
                                    .child(div().flex().flex_row().items_center().gap_2().px_5().pt_3().text_sm()
                                        .child(div().flex_1().min_w_0().flex().flex_wrap().gap_x(px(6.))
                                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Volume"))
                                            .child(div().text_color(rgb(palette.muted)).child(format!("{}%",
                                                self.volume_drag.or(self.volume_requests.desired()).unwrap_or(self.playback_volume)))))
                                        .child(div().id("volume-mute").min_w(px(48.)).min_h(px(48.)).px_3().flex().items_center().justify_center().rounded_md().bg(rgb(palette.background))
                                            .role(gpui::Role::Button).focusable().aria_label(if self.volume_requests.desired().unwrap_or(self.playback_volume) == 0 { "Unmute" } else { "Mute" })
                                            .when(settings_keyboard, settings_control)
                                            .child(if self.volume_requests.desired().unwrap_or(self.playback_volume) == 0 { "Unmute" } else { "Mute" })
                                            .on_click(cx.listener(|this, _, _, cx| this.toggle_mute(cx)))
                                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                                let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                                let muted = self.volume_requests.desired().unwrap_or(self.playback_volume) == 0;
                                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation
                                                        && (this.volume_requests.desired().unwrap_or(this.playback_volume) == 0) == muted {
                                                        this.toggle_mute(cx);
                                                    }
                                                }); }
                                            }))
                                        .child(div().id("volume-down").min_w(px(48.)).min_h(px(48.)).px_3().flex().items_center().justify_center().rounded_md().bg(rgb(palette.background)).child("−")
                                            .role(gpui::Role::Button).focusable().aria_label("Decrease volume")
                                            .when(settings_keyboard, settings_control)
                                            .on_click(cx.listener(|this, _, _, cx| this.adjust_playback_volume(false, cx)))
                                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                                let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation { this.adjust_playback_volume(false, cx); }
                                                }); }
                                            }))
                                        .child(div().id("volume-up").min_w(px(48.)).min_h(px(48.)).px_3().flex().items_center().justify_center().rounded_md().bg(rgb(palette.background)).child("+")
                                            .role(gpui::Role::Button).focusable().aria_label("Increase volume")
                                            .when(settings_keyboard, settings_control)
                                            .on_click(cx.listener(|this, _, _, cx| this.adjust_playback_volume(true, cx)))
                                            .on_a11y_action(gpui::AccessibleAction::Click, {
                                                let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                                move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation { this.adjust_playback_volume(true, cx); }
                                                }); }
                                            })))
                                    .child({
                                        let bounds = Rc::new(std::cell::Cell::new(None::<gpui::Bounds<gpui::Pixels>>));
                                        let measured_bounds = bounds.clone();
                                        let reader = cx.entity().downgrade();
                                        let increment_reader = reader.clone();
                                        let decrement_reader = reader.clone();
                                        let scroll_up_reader = reader.clone();
                                        let scroll_down_reader = reader.clone();
                                        let scroll_left_reader = reader.clone();
                                        let scroll_right_reader = reader.clone();
                                        let value_reader = reader.clone();
                                        let volume = self.volume_drag.or(self.volume_requests.desired()).unwrap_or(self.playback_volume);
                                        div().px_5().child(div().id("volume-slider").relative().w_full().h(px(44.)).rounded_sm()
                                            .role(gpui::Role::Slider).accessibility_id("focus-preserve:volume-slider")
                                            .focusable().aria_label("Volume")
                                            .when(settings_keyboard, settings_control)
                                            .aria_orientation(gpui::Orientation::Horizontal)
                                            .aria_min_numeric_value(0.).aria_max_numeric_value(100.)
                                            .aria_numeric_value(volume as f64).aria_numeric_value_step(5.)
                                            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                                                let modifiers = event.keystroke.modifiers;
                                                if !this.compact_tools_open || this.volume_drag.is_some() || modifiers.modified() || modifiers.shift { return; }
                                                let volume = this.volume_requests.desired().unwrap_or(this.playback_volume);
                                                if let Some(target) = crate::volume_slider::keyboard_target(
                                                    &event.keystroke.key,
                                                    volume,
                                                ) {
                                                    this.set_playback_volume(target, cx);
                                                    cx.notify();
                                                    cx.stop_propagation();
                                                }
                                            }))
                                            .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _, cx| {
                                                let _ = increment_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.adjust_volume_slider(true, cx); }
                                                });
                                            })
                                            .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _, cx| {
                                                let _ = decrement_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.adjust_volume_slider(false, cx); }
                                                });
                                            })
                                            .on_a11y_action(gpui::AccessibleAction::ScrollUp, move |_, _, cx| {
                                                let _ = scroll_up_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.adjust_volume_slider(false, cx); }
                                                });
                                            })
                                            .on_a11y_action(gpui::AccessibleAction::ScrollDown, move |_, _, cx| {
                                                let _ = scroll_down_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.adjust_volume_slider(true, cx); }
                                                });
                                            })
                                            .on_a11y_action(gpui::AccessibleAction::ScrollLeft, move |_, _, cx| {
                                                let _ = scroll_left_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.adjust_volume_slider(false, cx); }
                                                });
                                            })
                                            .on_a11y_action(gpui::AccessibleAction::ScrollRight, move |_, _, cx| {
                                                let _ = scroll_right_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.adjust_volume_slider(true, cx); }
                                                });
                                            })
                                            .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                                                let Some(gpui::accesskit::ActionData::NumericValue(value)) = data else { return; };
                                                let Some(volume) = crate::volume_slider::volume_at_accessible_value(*value) else { return; };
                                                let _ = value_reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open { this.set_playback_volume(volume, cx); cx.notify(); }
                                                });
                                            })
                                            .child(gpui::canvas(move |bounds, _, _| measured_bounds.set(Some(bounds)),
                                                move |bounds, _, window, _| {
                                                    if bounds.size.width <= px(0.) { return; }
                                                    let center_y = bounds.origin.y + bounds.size.height * 0.5;
                                                    let track = gpui::Bounds::new(gpui::point(bounds.origin.x, center_y - px(2.)),
                                                        gpui::size(bounds.size.width, px(4.)));
                                                    window.paint_quad(gpui::fill(track, rgb(palette.border)).corner_radii(px(2.)));
                                                    let filled = bounds.size.width * (volume as f32 / 100.);
                                                    window.paint_quad(gpui::fill(gpui::Bounds::new(track.origin,
                                                        gpui::size(filled, track.size.height)), rgb(palette.accent)).corner_radii(px(2.)));
                                                    let marker = (filled - px(5.)).clamp(px(0.), (bounds.size.width - px(10.)).max(px(0.)));
                                                    let center_x = bounds.origin.x + marker + px(5.);
                                                    let thumb = gpui::Bounds::new(gpui::point(center_x - px(5.), center_y - px(5.)),
                                                        gpui::size(px(10.), px(10.)));
                                                    window.paint_quad(gpui::fill(thumb, rgb(palette.text)).corner_radii(px(5.)));
                                                    let reader = reader.clone();
                                                    window.on_mouse_event(move |event: &gpui::TouchDragEvent, phase, window, cx| {
                                                        if phase != gpui::DispatchPhase::Bubble { return; }
                                                        if event.phase == gpui::TouchPhase::Started {
                                                            // The thumb can be dragged. The rest of the row
                                                            // leaves vertical gestures available to Settings.
                                                            let start = event.start_position;
                                                            if !bounds.contains(&start) || (start.x - center_x).abs() > px(12.)
                                                                || (start.y - center_y).abs() > px(12.) { return; }
                                                            window.prevent_default();
                                                        }
                                                        let value = crate::volume_slider::volume_at_fraction(
                                                            (event.position.x - bounds.origin.x) / bounds.size.width);
                                                        let _ = reader.update(cx, |this, cx| {
                                                            if !this.compact_tools_open { return; }
                                                            match event.phase {
                                                                gpui::TouchPhase::Started => {
                                                                    if let Some(value) = value { this.volume_drag = Some(value); this.set_playback_volume(value, cx); cx.notify(); }
                                                                }
                                                                gpui::TouchPhase::Moved if this.volume_drag.is_some() => {
                                                                    if let Some(value) = value { this.volume_drag = Some(value); this.set_playback_volume(value, cx); cx.notify(); }
                                                                }
                                                                gpui::TouchPhase::Ended | gpui::TouchPhase::Cancelled if this.volume_drag.is_some() => {
                                                                    if event.phase == gpui::TouchPhase::Ended {
                                                                        if let Some(value) = value { this.set_playback_volume(value, cx); }
                                                                    }
                                                                    this.volume_drag = None;
                                                                    cx.notify();
                                                                }
                                                                _ => {}
                                                            }
                                                        });
                                                    });
                                                }).absolute().inset_0())
                                            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                                let Some(bounds) = bounds.get() else { return; };
                                                if bounds.size.width <= px(0.) { return; }
                                                if let Some(value) = crate::volume_slider::volume_at_fraction(
                                                    (event.position.x - bounds.origin.x) / bounds.size.width) {
                                                    this.set_playback_volume(value, cx);
                                                }
                                            })))
                                    })
                                    .child(div().id("background-playback").px_5().min_h(px(48.)).text_sm()
                                        .role(gpui::Role::Switch).focusable().aria_label("Continue in background")
                                        .when(settings_keyboard, settings_control)
                                        .aria_toggled(if self.background_playback { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                        .flex().flex_row().items_center().justify_between().gap_3()
                                        .child(div().flex_1().min_w_0()
                                            .child("Continue in background"))
                                        .child(settings_switch(self.background_playback, palette))
                                        .on_click(cx.listener(|this, _, _, cx| this.toggle_background_playback(cx)))
                                        .on_a11y_action(gpui::AccessibleAction::Click, {
                                            let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                            let enabled = self.background_playback;
                                            move |_, _, cx| { let _ = reader.update(cx, |this, cx| {
                                                if this.compact_tools_open && this.sleep_display_generation == generation && this.background_playback == enabled {
                                                    this.toggle_background_playback(cx);
                                                }
                                            }); }
                                        }))
                                    .child({
                                        let snapshot = audio::sleep_display_snapshot();
                                        let current = snapshot.map_or(audio::SleepPreset::Off, |state| state.preset);
                                        let expected = snapshot.map(|state| (state.preset, state.revision));
                                        let rows = [
                                            &[(audio::SleepPreset::Minutes5, "5m"), (audio::SleepPreset::Minutes10, "10m"),
                                             (audio::SleepPreset::Minutes15, if cfg!(feature = "benchmark-short-sleep") { "5s test" } else { "15m" })][..],
                                            &[(audio::SleepPreset::Minutes30, if cfg!(feature = "benchmark-short-sleep") { "10s test" } else { "30m" }),
                                             (audio::SleepPreset::Minutes45, "45m"), (audio::SleepPreset::Minutes60, "60m")][..],
                                            &[(audio::SleepPreset::Chapter, "End of chapter")][..],
                                        ];
                                        let generation = self.sleep_display_generation;
                                        let button = |preset, label: &'static str, accessible: String| {
                                            let reader = cx.weak_entity();
                                            div().id(format!("sleep-{preset:?}")).min_h(px(48.))
                                                .role(gpui::Role::Button).focusable().aria_label(accessible)
                                                .when(settings_keyboard, settings_control)
                                                .when(settings_keyboard && matches!(preset, audio::SleepPreset::Minutes5 | audio::SleepPreset::Off),
                                                    |button| button.track_focus(&self.settings_sleep_focus))
                                                .flex().items_center().justify_center().rounded_md()
                                                .bg(rgb(palette.background)).text_color(rgb(palette.text)).child(label)
                                                .on_click(cx.listener(move |this, event, window, cx| {
                                                    if this.choose_sleep_timer(preset, generation, expected, cx)
                                                        && matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                                        window.focus(&this.settings_sleep_focus, cx);
                                                    }
                                                }))
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = reader.update(cx, |this, cx| this.choose_sleep_timer(preset, generation, expected, cx));
                                                })
                                        };
                                        let mut panel = div().id("sleep-timer").px_5().py_2().text_sm();
                                        if current == audio::SleepPreset::Off {
                                            panel = panel.child(group_label("Sleep timer"))
                                                .child(div().flex().flex_col().gap_2().children(rows.iter().map(|row| div().flex().gap_2().children(row.iter().map(|&(preset, label)|
                                                    button(preset, label, format!("Sleep timer: {}",
                                                        if preset == audio::SleepPreset::Chapter { "Chapter" } else { label })).flex_1().min_w_0())))));
                                        } else {
                                            let countdown = if current == audio::SleepPreset::Chapter {
                                                "End of chapter".to_owned()
                                            } else if let Some(seconds) = snapshot.and_then(|state| state.remaining_seconds) {
                                                crate::sleep_display::format_remaining(seconds)
                                            } else {
                                                rows.iter().flat_map(|row| row.iter()).find(|&&(preset, _)| preset == current)
                                                    .map_or("Timer active", |&(_, label)| label).to_owned()
                                            };
                                            panel = panel.child(div().id("sleep-timer-active").rounded_md().border_1().border_color(rgb(palette.accent))
                                                .bg(rgb(palette.bar)).px_3().py_2().flex().items_center().justify_between().gap_2()
                                                .child(div().flex_1().min_w_0().flex().flex_col()
                                                    .child(div().text_color(rgb(palette.muted)).child("Sleep timer"))
                                                    .child(div().id("sleep-countdown").role(gpui::Role::Label)
                                                        .aria_label(if current == audio::SleepPreset::Chapter { "Sleep timer: end of chapter".into() }
                                                            else { format!("Sleep timer: {countdown} left") })
                                                        .text_color(rgb(palette.text)).text_lg().child(countdown)))
                                                .child(button(audio::SleepPreset::Off, "Cancel", "Cancel sleep timer".into()).px_3().flex_shrink_0()));
                                        }
                                        panel
                                            .when_some(self.sleep_timer_notice.as_ref(), |panel, notice| panel.child(
                                                div().id("sleep-timer-notice").pt_2().text_color(rgb(palette.text)).child(notice.clone())))
                                    })
                                )
                                .when(section == SettingsSection::Voice, |panel| panel
                                    .child(section_heading("Narration voice"))
                                    .when(!self.install_status.is_empty(), |sheet| {
                                        let message = crate::install_progress::display_message(&self.install_status,
                                            crate::playback_status::timing_install_needs_restart(self.playing, &self.alive, self.timing_installed_during.as_ref()));
                                        sheet.child(div().id("settings-install-status").flex_shrink_0().px_5().pb_2().text_sm()
                                            .child(div().id("settings-install-message").role(gpui::Role::Label).aria_label(message.to_owned())
                                                .child(message.to_owned()))
                                            .when(self.installing && !self.install_cancelling, |notice| notice
                                                .when_some(self.install_percent, |notice, percent| notice.child(
                                                    install_progress_bar("settings-install-file-progress", self.installing_bundled_sky, percent, palette)))
                                                .child({
                                                    let reader = cx.weak_entity();
                                                    let revision = self.install_revision;
                                                    let generation = self.sleep_display_generation;
                                                    div().id(format!("settings-cancel-download-{generation}-{revision}"))
                                                        .min_h(px(48.)).flex().items_center().text_color(rgb(palette.accent))
                                                        .role(gpui::Role::Button).focusable().aria_label(cancel_install_label).child(cancel_install_label)
                                                        .when(settings_keyboard, |button| button.tab_index(0).focus_visible(settings_outline))
                                                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                            let _ = reader.update(cx, |this, cx| {
                                                                if this.compact_tools_open && this.sleep_display_generation == generation
                                                                    && crate::install_progress::cancel_action_allowed(this.installing, this.install_cancelling, this.install_revision, revision) {
                                                                    this.cancel_model_install(cx);
                                                                }
                                                            });
                                                        })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if this.compact_tools_open && this.sleep_display_generation == generation
                                                                && crate::install_progress::cancel_action_allowed(this.installing, this.install_cancelling, this.install_revision, revision) {
                                                                this.cancel_model_install(cx);
                                                            }
                                                        }))
                                                })))
                                    })
                                    .child({
                                        let voice_button = |(voice, label): (audio::Voice, &'static str)| {
                                            let reader = cx.weak_entity(); let generation = self.sleep_display_generation;
                                            let (name, subtitle) = if label == "Paradee 8M v1.3" {
                                                ("Paradee", Some("8M v1.3"))
                                            } else {
                                                label.split_once(" · ").map_or((label, None), |(name, detail)| (name, Some(detail)))
                                            };
                                            // A voice that is not on the phone yet installs first.
                                            // Only Sky comes inside the app.
                                            let download = match voice {
                                                audio::Voice::Phonon => self.missing_downloads[0],
                                                audio::Voice::Leokani => self.missing_downloads[1],
                                                #[cfg(feature = "experimental-sky")]
                                                audio::Voice::Sky => self.missing_downloads[2],
                                                _ => false,
                                            } && self.voice != voice;
                                            let subtitle = if download && matches!(voice, audio::Voice::Phonon | audio::Voice::Leokani) { Some("Download") }
                                                else if download { Some("Set up") } else { subtitle };
                                            let choose = move |this: &mut Self, cx: &mut Context<Self>| {
                                                if download {
                                                    if !this.installing { this.voice_after_install = Some(voice); }
                                                    this.install_voice(voice == audio::Voice::Leokani, !matches!(voice, audio::Voice::Phonon | audio::Voice::Leokani), false, cx);
                                                } else { this.voice_after_install = None; this.set_voice(voice, cx); }
                                            };
                                            div().id(format!("voice-{label}"))
                                            .role(gpui::Role::RadioButton).focusable()
                                            .aria_label(if download { format!("Download voice: {label}") } else { format!("Voice: {label}") })
                                            .when(settings_keyboard && !self.installing, settings_control)
                                            .aria_toggled(if self.voice == voice { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                            .aria_disabled(self.installing)
                                            .flex_1().min_w_0().min_h(px(48.)).px_2().py_1().flex().flex_col()
                                            .items_center().justify_center().text_center().rounded_md()
                                            .bg(rgb(palette.background)).text_color(rgb(palette.text))
                                            .when(self.voice == voice, |button| button.bg(rgb(palette.highlight)).text_color(rgb(palette.text)))
                                            .child(name)
                                            .when_some(subtitle, |button, detail| button.child(div().text_xs().child(detail)))
                                            .on_click(cx.listener(move |this, _, _, cx| choose(this, cx)))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation { choose(this, cx); }
                                                });
                                            })
                                        };
                                        let other_voices = [
                                            (audio::Voice::Auto, "Auto"), (audio::Voice::Phonon, "Phonon"),
                                            (audio::Voice::Leokani, "Leokani"),
                                            #[cfg(feature = "experimental-sky")]
                                            (audio::Voice::Sky, "Sky"),
                                        ];
                                        let paradee = self.voice.paradee_speaker().map_or(audio::Voice::Paradee, audio::Voice::with_paradee_speaker);
                                        let kale = if let audio::Voice::Kale(_) = self.voice { self.voice }
                                            else { audio::Voice::Kale(reader_tts::kale::DEFAULT_SPEAKER) };
                                        let mesm = if let audio::Voice::Mesm(_) = self.voice { self.voice }
                                            else { audio::Voice::Mesm(reader_tts::mesm::DEFAULT_SPEAKER) };
                                        let speakers: Vec<_> = if matches!(self.voice, audio::Voice::Mesm(_) | audio::Voice::Auto) {
                                            reader_tts::mesm::SPEAKERS.iter().copied().map(|speaker|
                                                (audio::Voice::Mesm(speaker), speaker.label)).collect()
                                        } else if self.voice.paradee_speaker().is_some() {
                                            reader_tts::paradee::SPEAKERS.iter().copied().map(|speaker| {
                                                let label = match speaker.id {
                                                    "af_heart" => "Heart · US English", "am_puck" => "Puck · US English",
                                                    "bf_isabella" => "Isabella · UK English", "bm_fable" => "Fable · UK English",
                                                    "hf_alpha" => "Alpha · Hindi", "hm_omega" => "Omega · Hindi",
                                                    "ff_siwis" => "Siwis · French", "em_alex" => "Alex · Spanish",
                                                    _ => speaker.name,
                                                };
                                                (audio::Voice::with_paradee_speaker(speaker), label)
                                            }).collect()
                                        } else if matches!(self.voice, audio::Voice::Kale(_)) {
                                            reader_tts::kale::SPEAKERS.iter().copied().map(|speaker| {
                                                let label = match speaker.id {
                                                    "d03" => "Amy · UK English",
                                                    "d13" => "Jack · UK English",
                                                    _ => speaker.name,
                                                };
                                                (audio::Voice::Kale(speaker), label)
                                            }).collect()
                                        } else { Vec::new() };
                                        div().id("voice").px_5().py_2().text_sm().flex().flex_col().gap_2()
                                            .child(div().flex().gap_2()
                                                .child(voice_button((mesm, "Mesm · 10 voices"))))
                                            .child(div().flex().gap_2()
                                                .child(voice_button((paradee, "Paradee 8M v1.3")))
                                                .child(voice_button((kale, "Kale Nano"))))
                                            .children(other_voices.chunks(if settings_width < px(420.) || font_scale > 1.25 { 2 } else { 4 })
                                                .map(|row| div().flex().gap_2().children(row.iter().copied().map(&voice_button))))
                                            .when(self.voice == audio::Voice::Auto, |choices| choices.child(
                                                div().text_color(rgb(palette.muted)).child("Auto uses Mesm Heart when available.")))
                                            .when(!speakers.is_empty(), |choices| choices.child(
                                                div().id("narration-speakers").flex().flex_col().gap_2()
                                                    .role(gpui::Role::Group).aria_label("Narration speakers")
                                                    .child(div().pt_2().text_color(rgb(palette.muted)).child("Choose a speaker"))
                                                    .children(speakers.chunks(if settings_width < px(510.) || font_scale > 1.25 { 2 } else { 3 })
                                                        .map(|row| div().flex().gap_2().children(row.iter().copied().map(&voice_button))))))
                                    })
                                    .child(div().id("generation-speed").px_5().py_2().text_sm()
                                        .child(group_label("Voice pace").pb_1())
                                        .child(div().pb_2().text_color(rgb(palette.muted)).child(match self.voice {
                                            audio::Voice::Phonon => "Phonon always speaks at its own pace.",
                                            _ => "How briskly the voice reads. Speech that is ready keeps its pace.",
                                        }))
                                        .child(div().flex().flex_col().gap_2().children(
                                            [(90, "0.9×"), (100, "1×"), (105, "1.05×"), (110, "1.1×"), (125, "1.25×"), (150, "1.5×")]
                                                .chunks(if compact || font_scale > 1.0 { 3 } else { 6 }).map(|row|
                                                div().flex().flex_row().gap_2().children(row.iter().copied().map(|(speed, label)| {
                                                    let reader = cx.weak_entity();
                                                    let generation = self.sleep_display_generation;
                                                    div().id(format!("generation-speed-{speed}"))
                                                    .role(gpui::Role::RadioButton).focusable().aria_label(format!("Voice pace: {label}"))
                                                    .when(settings_keyboard, settings_control)
                                                    .aria_toggled(if self.generation_speed == speed { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                                    .flex_1().min_w(px(48.)).min_h(px(48.)).flex().items_center().justify_center().rounded_md()
                                                    .bg(rgb(palette.background)).text_color(rgb(palette.text))
                                                    .when(self.generation_speed == speed, |button| button.bg(rgb(palette.highlight)).text_color(rgb(palette.text)))
                                                    .child(label).on_click(cx.listener(move |this, _, _, cx| this.set_generation_speed(speed, cx)))
                                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                        let _ = reader.update(cx, |this, cx| {
                                                            if this.compact_tools_open && this.sleep_display_generation == generation { this.set_generation_speed(speed, cx); }
                                                        });
                                                    })
                                                }))))))
                                    .child(div().px_5().pt_2().pb_1().text_sm()
                                        .child(timeline_stat("word-timing-installed", match self.word_timing_installed {
                                            _ if self.voice.model_word_timing() || self.voice == audio::Voice::Auto => "This voice has built-in word timing",
                                            Some(true) => "Word highlighting is ready for this voice",
                                            Some(false) => "This voice needs a download to highlight words",
                                            None => "Checking word highlighting…",
                                        }, palette.muted))
                                        // Playback still offers the model if Auto has to fall back to a voice that needs it.
                                        .when(!self.voice.model_word_timing() && self.voice != audio::Voice::Auto, |timing| timing.child(
                                            div().flex().pt_1().child(settings_model_button(3, (
                                            if self.word_timing_installed == Some(true) { "Repair word highlighting" } else { "Download word highlighting" },
                                            false, false, true))))))
                                    .child({
                                        let options = [("Repair Phonon", false, false, false), ("Repair Leokani", true, false, false),
                                            ("Repair Sky", false, true, false)];
                                        div().id("model-downloads").px_5().py_2().text_sm()
                                            .when(self.missing_downloads.iter().all(|missing| *missing), |group| group.hidden())
                                            .child(group_label("Downloaded voices"))
                                            .child(div().flex().flex_wrap().gap_2().children(options.into_iter().enumerate()
                                                .filter(|(index, _)| !self.missing_downloads[*index] && (*index < 2 || cfg!(feature = "experimental-sky")))
                                                .map(|(index, option)| settings_model_button(index, option))))
                                    })
                                )
                                .when_some(self.book.as_ref().filter(|_| contents), |panel, book| {
                                    let entries = &book.navigation.contents;
                                    let page = crate::chapter_paging::page(entries.len(), self.settings_chapter_page);
                                    let reading = book.navigation.current(self.chapter, self.sentence_index);
                                    // Share the book's estimated narration time out by length of text.
                                    let bytes = book.chapters.iter().map(|chapter| chapter.plain_text.len() as u64).sum::<u64>().max(1);
                                    let sentences = book.chapters.iter().map(|chapter| chapter.sentences.len() as u64).sum::<u64>();
                                    // The same pace as the time left shown in the player.
                                    let ahead = self.sentence_index..book.chapters[self.chapter].sentences.len();
                                    let pace = self.speech_index.as_ref().and_then(|index| index.counts(self.chapter, self.sentence_index)).and_then(|counts| {
                                        let known = self.book_durations(self.chapter, self.chapter_durations(self.chapter, ahead.clone()));
                                        self.remaining_pace(self.chapter, ahead, counts.book_remaining, known, true)
                                    });
                                    let seconds = pace.map(|ms| ms.saturating_mul(sentences) / 10 / u64::from(self.playback_speed).max(1));
                                    let rows = entries.iter().enumerate().skip(page.chapters.start).take(page.chapters.len()).map(|(index, entry)| {
                                        let accessible_book = book.clone();
                                        let book = book.clone();
                                        let reader = cx.weak_entity();
                                        let expected_page = page.index;
                                        let current = reading == Some(index);
                                        let read = reading.is_some_and(|reading| index < reading);
                                        let time = seconds.map(|seconds| crate::pace_estimate::format_duration(
                                            (seconds.saturating_mul(entry.bytes as u64) / bytes).max(1)));
                                        let label = format!("{}{}{}", entry.label, time.as_ref().map_or(String::new(), |time| format!(", about {time}")),
                                            if current { ", current" } else { "" });
                                        div().id(("contents-entry", index)).min_h(px(52.)).py_2().pr_5()
                                            .pl(px(17. + 16. * entry.depth.min(4) as f32)).border_l(px(3.))
                                            .border_color(if current { gpui::Hsla::from(rgb(palette.accent)) } else { gpui::transparent_black() })
                                            .role(gpui::Role::Button).focusable().when(settings_keyboard, settings_control).aria_label(label)
                                            .flex().items_center().gap_4()
                                            .text_color(rgb(if read { palette.muted } else { palette.text }))
                                            .when(current, |row| row.bg(rgb(palette.background)).font_weight(FontWeight::SEMIBOLD))
                                            .child(div().flex_1().min_w_0().text_size(px(if entry.depth == 0 { 16. } else { 15. })).child(entry.label.clone()))
                                            .when_some(time, |row, time| row.child(div().flex_shrink_0().text_sm().font_weight(FontWeight::NORMAL)
                                                .text_color(rgb(palette.muted)).child(format!("~{time}"))))
                                            .on_click(cx.listener(move |this, event, window, cx| {
                                                this.select_settings_chapter(&book, index, expected_page, cx);
                                                if !this.compact_tools_open && matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                                    window.focus(&this.settings_button_focus, cx);
                                                }
                                            }))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx|
                                                    this.select_settings_chapter(&accessible_book, index, expected_page, cx));
                                            })
                                    }).collect::<Vec<_>>();
                                    let previous = page.index.checked_sub(1);
                                    let next = (page.index + 1 < page.count).then_some(page.index + 1);
                                    // Rows come first so that their position matches the scroll target.
                                    panel.children(rows).when(page.count > 1, |section| {
                                        let previous_book = book.clone();
                                        let next_book = book.clone();
                                        let previous_a11y_book = book.clone();
                                        let next_a11y_book = book.clone();
                                        let previous_reader = cx.weak_entity();
                                        let next_reader = cx.weak_entity();
                                        let current = page.index;
                                        section
                                                    .child(div().flex().justify_between().px_3().pt_2()
                                                        .child(div().id("settings-chapters-previous").min_h(px(48.)).px_3().flex().items_center().rounded_md()
                                                            .role(gpui::Role::Button).aria_label("Previous chapter page").aria_disabled(previous.is_none())
                                                            .when(previous.is_some(), |button| button.focusable())
                                                            .when(settings_keyboard && previous.is_some(), settings_control)
                                                            .text_color(rgb(if previous.is_some() { palette.accent } else { palette.muted }))
                                                            .child("Previous")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if let Some(target) = previous { this.change_settings_chapter_page(&previous_book, current, target, cx); }
                                                            }))
                                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                                if let Some(target) = previous { let _ = previous_reader.update(cx, |this, cx|
                                                                    this.change_settings_chapter_page(&previous_a11y_book, current, target, cx)); }
                                                            }))
                                                        .child(div().id("settings-chapters-next").min_h(px(48.)).px_3().flex().items_center().rounded_md()
                                                            .role(gpui::Role::Button).aria_label("Next chapter page").aria_disabled(next.is_none())
                                                            .when(next.is_some(), |button| button.focusable())
                                                            .when(settings_keyboard && next.is_some(), settings_control)
                                                            .text_color(rgb(if next.is_some() { palette.accent } else { palette.muted }))
                                                            .child("Next")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if let Some(target) = next { this.change_settings_chapter_page(&next_book, current, target, cx); }
                                                            }))
                                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                                if let Some(target) = next { let _ = next_reader.update(cx, |this, cx|
                                                                    this.change_settings_chapter_page(&next_a11y_book, current, target, cx)); }
                                                            })))
                                    })
                                })
                                .when(section == SettingsSection::Book, |panel| panel
                                    .when_some(self.imported_appearance, |panel, appearance| {
                                        let theme = appearance.theme.map(|theme| theme.name()).unwrap_or("keep current theme");
                                        let size = appearance.text_size.map(|size| format!("text {size}"))
                                            .unwrap_or_else(|| "keep current text size".into());
                                        let label = format!("Apply imported appearance: {theme}, {size}");
                                        let reader = cx.weak_entity();
                                        let generation = self.sleep_display_generation;
                                        panel.child(div().id("apply-web-appearance").px_5().min_h(px(48.)).flex().items_center().text_sm()
                                            .role(gpui::Role::Button).focusable().aria_label(label.clone()).child(label)
                                            .when(settings_keyboard, settings_control)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.compact_tools_open && this.sleep_display_generation == generation
                                                    && this.imported_appearance == Some(appearance) { this.apply_imported_appearance(cx); }
                                            }))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation
                                                        && this.imported_appearance == Some(appearance) { this.apply_imported_appearance(cx); }
                                                });
                                            }))
                                    })
                                    .when_some(self.imported_follow, |panel, imported| {
                                        use reader_library::web_appearance::WebScrollPosition;
                                        let enabled = match imported.enabled { Some(true) => "on", Some(false) => "off", None => "keep current" };
                                        let position = match imported.position { Some(WebScrollPosition::Top) => "top", Some(WebScrollPosition::Center) => "center", None => "keep current" };
                                        let label = format!("Apply imported follow: {enabled}, {position}");
                                        let reader = cx.weak_entity();
                                        let generation = self.sleep_display_generation;
                                        panel.child(div().id("apply-web-follow").px_5().min_h(px(48.)).flex().items_center().text_sm()
                                            .role(gpui::Role::Button).focusable().aria_label(label.clone()).child(label)
                                            .when(settings_keyboard, settings_control)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.compact_tools_open && this.sleep_display_generation == generation
                                                    && this.imported_follow == Some(imported) { this.apply_imported_follow(cx); }
                                            }))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation
                                                        && this.imported_follow == Some(imported) { this.apply_imported_follow(cx); }
                                                });
                                            }))
                                    })
                                    .when_some(self.imported_voice.filter(|_| cfg!(feature = "experimental-sky")), |panel, imported| {
                                        #[cfg(feature = "experimental-sky")]
                                        {
                                            let reader = cx.weak_entity();
                                            let generation = self.sleep_display_generation;
                                            let label = "Apply imported voice: Sky v3 (download if needed)";
                                            panel.child(div().id("apply-web-voice").px_5().min_h(px(48.)).flex().items_center().text_sm()
                                                .role(gpui::Role::Button).focusable().aria_label(label).child(label)
                                                .when(settings_keyboard, settings_control)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation
                                                        && this.imported_voice == Some(imported) { this.set_voice(audio::Voice::Sky, cx); }
                                                }))
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = reader.update(cx, |this, cx| {
                                                        if this.compact_tools_open && this.sleep_display_generation == generation
                                                            && this.imported_voice == Some(imported) { this.set_voice(audio::Voice::Sky, cx); }
                                                    });
                                                }))
                                        }
                                        #[cfg(not(feature = "experimental-sky"))]
                                        { let _ = imported; panel }
                                    })
                                    .when_some(self.imported_playback, |panel, imported| {
                                        let mut panel = panel;
                                        let labels = [
                                            imported.volume.map(|value| format!("Apply imported volume: {value}%")),
                                            imported.speed.map(|value| format!("Apply imported playback speed: {}×", value as f32 / 100.0)),
                                            imported.background.map(|value| format!("Apply imported background playback: {}", if value { "on" } else { "off" })),
                                            imported.generation_speed.map(|value| format!("Apply imported speech generation speed: {}×", value as f32 / 100.0)),
                                            imported.word_timing.map(|value| format!("Apply imported word timing: {}", if value { "on" } else { "off" })),
                                        ];
                                        for (choice, label) in labels.into_iter().enumerate() {
                                            let Some(label) = label else { continue; };
                                            let choice = choice as u8;
                                            let reader = cx.weak_entity();
                                            let generation = self.sleep_display_generation;
                                            panel = panel.child(div().id(("apply-web-playback", choice as usize))
                                                .px_5().min_h(px(48.)).flex().items_center().text_sm()
                                                .role(gpui::Role::Button).focusable().aria_label(label.clone()).child(label)
                                                .when(settings_keyboard, settings_control)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation
                                                        && this.imported_playback == Some(imported) { this.apply_imported_playback(choice, cx); }
                                                }))
                                                .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                    let _ = reader.update(cx, |this, cx| {
                                                        if this.compact_tools_open && this.sleep_display_generation == generation
                                                            && this.imported_playback == Some(imported) { this.apply_imported_playback(choice, cx); }
                                                    });
                                                }));
                                        }
                                        panel
                                    })
                                )))
                })
                .when_some(self.leokani_consent, |root, revision| {
                    let cancel_reader = cx.weak_entity();
                    let accept_reader = cancel_reader.clone();
                    root.child(div().id("leokani-consent-scrim").absolute().inset_0()
                        .bg(gpui::rgba(0x000000b0)).occlude())
                        .child(div().id("leokani-consent").absolute().left(px(20.)).right(px(20.))
                            .top(visible_height * 0.25).p_5().rounded_lg().bg(rgb(palette.sheet))
                            .occlude().role(gpui::Role::Dialog).aria_label("Leokani license")
                            .child(div().text_lg().text_color(rgb(palette.text)).child("Leokani license"))
                            .child(div().pt_3().text_sm().text_color(rgb(palette.text))
                                .child("Leokani is licensed under CC BY-NC 4.0 for noncommercial use only. Accept this license to install it."))
                            .child(div().pt_4().flex().flex_row().gap_4()
                                .child(div().id("leokani-consent-cancel").min_h(px(48.)).px_2().flex().items_center()
                                    .role(gpui::Role::Button).tab_index(0).focus_visible(settings_outline)
                                    .aria_label("Cancel Leokani installation").child("Cancel")
                                    .on_click(cx.listener(move |this, _, _, cx| this.respond_to_leokani_consent(revision, false, cx)))
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = cancel_reader.update(cx, |this, cx| this.respond_to_leokani_consent(revision, false, cx));
                                    }))
                                .child(div().id("leokani-consent-accept").min_h(px(48.)).px_3().rounded_md().flex().items_center()
                                    .bg(rgb(palette.accent)).text_color(rgb(palette.button_text))
                                    .role(gpui::Role::Button).tab_index(0).focus_visible(settings_outline)
                                    .aria_label("Accept license and install Leokani").child("Accept & install")
                                    .on_click(cx.listener(move |this, _, _, cx| this.respond_to_leokani_consent(revision, true, cx)))
                                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                        let _ = accept_reader.update(cx, |this, cx| this.respond_to_leokani_consent(revision, true, cx));
                                    }))))
                })
                .children(self.picture_viewer(cx))
                .into_any_element()
        }
    }
    #[no_mangle]
    fn android_main(app: android_activity::AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("Narrator"),
        );
        gpui_mobile::android::jni::install_panic_hook();
        crate::diagnostics::record_panics();
        let _platform = gpui_mobile::android::jni::init_platform(&app);
        let Some(shared) = gpui_mobile::android::jni::shared_platform() else {
            log::error!("GPUI platform unavailable");
            return;
        };
        Application::with_platform(shared.into_rc()).run(|cx: &mut App| {
            gpui_kit::init(cx);
            if let Err(err) = cx.open_window(WindowOptions::default(), |window, cx| {
                let library = audio::library_path().and_then(Library::open);
                let reader: gpui::AnyView = match library {
                    Ok(library) => cx.new(|cx| Reader::new(Arc::new(library), window, cx)).into(),
                    Err(details) => {
                        log::error!("Could not open library: {details}");
                        cx.new(|_| LibraryStartupFailure { details }).into()
                    }
                };
                cx.new(|cx| gpui_kit::component::Root::new(reader, window, cx))
            }) {
                log::error!("opening reader: {err:#}")
            }
            cx.activate(true);
        });
    }
}
