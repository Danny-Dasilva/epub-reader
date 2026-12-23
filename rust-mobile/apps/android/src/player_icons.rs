//! Header and transport glyphs shared by the native reader surfaces.
//!
//! Each shape is drawn once and kept with the letters of the text. A vector
//! path instead costs a full-screen pass every time the window is redrawn,
//! which is many times a second while words are highlighted.
#[cfg(not(target_os = "android"))]
use gpui_kit::gpui;
use gpui::{prelude::*, px, rgb, TransformationMatrix};

#[derive(Clone, Copy)]
pub(crate) enum PlayerIcon { Play, Pause, Previous, Next, Settings, Details { expanded: bool } }

#[derive(Clone, Copy)]
pub(crate) enum ReaderHeaderIcon { Back, Search, Close, Contents }

macro_rules! glyph {
    ($style:literal, $shape:literal) => {
        concat!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path "##, $style, r#" d=""#, $shape, r#""/></svg>"#)
    };
    (fill $shape:literal) => { glyph!("", $shape) };
    (stroke $shape:literal) => { glyph!(r##"fill="none" stroke="#000" stroke-width="2""##, $shape) };
    (bold $shape:literal) => { glyph!(r##"fill="none" stroke="#000" stroke-width="2.4""##, $shape) };
}

/// The same 24-unit shapes used by the web player's SVGs, drawn in a
/// 20-pixel box. The surrounding control retains its larger touch target.
fn draw(name: &'static str, svg: &'static str, color: u32, rotation: f32) -> impl IntoElement {
    gpui::canvas(|_, _, _| (), move |bounds, (), window, cx| {
        let turn = if rotation == 0. { TransformationMatrix::unit() } else {
            let scale = window.scale_factor();
            TransformationMatrix::unit().translate(bounds.center().scale(scale))
                .rotate(gpui::radians(rotation * std::f32::consts::TAU)).translate(bounds.center().scale(-scale))
        };
        if let Err(error) = window.paint_svg(bounds, name.into(), Some(svg.as_bytes()), turn, rgb(color).into(), cx) {
            log_failure(name, &error);
        }
    }).w(px(20.)).h(px(20.))
}

fn log_failure(name: &str, error: &dyn std::fmt::Display) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| eprintln!("Could not draw {name}: {error}"));
}

pub(crate) fn reader_header_icon(icon: ReaderHeaderIcon, color: u32) -> impl IntoElement {
    let (name, svg) = match icon {
        ReaderHeaderIcon::Back => ("narrator-back", glyph!(stroke "M15 6L9 12L15 18")),
        ReaderHeaderIcon::Search => ("narrator-search", glyph!(stroke "M19 11A8 8 0 0 1 3 11A8 8 0 0 1 19 11ZM16.65 16.65L21 21")),
        ReaderHeaderIcon::Contents => ("narrator-contents", glyph!(stroke "M7 10L12 15L17 10")),
        ReaderHeaderIcon::Close => ("narrator-close", glyph!(stroke "M6 6L18 18M18 6L6 18")),
    };
    draw(name, svg, color, 0.)
}

/// Three quarters of a ring, turned by a fraction of a full circle.
pub(crate) fn player_loading_icon(color: u32, rotation: f32) -> impl IntoElement {
    draw("narrator-loading", glyph!(bold "M20.4 12A8.4 8.4 0 1 1 12 3.6"), color, rotation)
}

pub(crate) fn player_icon(icon: PlayerIcon, color: u32) -> impl IntoElement {
    let (name, svg) = match icon {
        PlayerIcon::Play => ("narrator-play", glyph!(fill "M8 5V19L19 12Z")),
        PlayerIcon::Pause => ("narrator-pause", glyph!(fill "M6 4H10V20H6ZM14 4H18V20H14Z")),
        PlayerIcon::Previous => ("narrator-previous", glyph!(fill "M6 6H8V18H6ZM9.5 12L18 18V6Z")),
        PlayerIcon::Next => ("narrator-next", glyph!(fill "M16 6H18V18H16ZM6 18L14.5 12L6 6Z")),
        PlayerIcon::Settings => ("narrator-settings", glyph!(stroke
            "M4 21V14M4 10V3M12 21V12M12 8V3M20 21V16M20 12V3M1 14H7M9 8H15M17 16H23")),
        PlayerIcon::Details { expanded: true } => ("narrator-details-open", glyph!(bold "M6 15L12 9L18 15")),
        PlayerIcon::Details { expanded: false } => ("narrator-details", glyph!(bold "M6 9L12 15L18 9")),
    };
    draw(name, svg, color, 0.)
}
