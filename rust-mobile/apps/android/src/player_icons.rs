//! Header and transport glyphs shared by the native reader surfaces.
#[cfg(not(target_os = "android"))]
use gpui_kit::gpui;
use gpui::{prelude::*, px, rgb};

#[derive(Clone, Copy)]
pub(crate) enum PlayerIcon { Play, Pause, Previous, Next, Settings, Details { expanded: bool } }

#[derive(Clone, Copy)]
pub(crate) enum ReaderHeaderIcon { Back, Search, Close }

pub(crate) fn reader_header_icon(icon: ReaderHeaderIcon, color: u32) -> impl IntoElement {
    gpui::canvas(|_, _, _| (), move |bounds, (), window, _| {
        let point = |x: f32, y: f32| gpui::point(
            bounds.origin.x + px(x * 20. / 24.), bounds.origin.y + px(y * 20. / 24.));
        let mut path = gpui::PathBuilder::stroke(px(20. / 12.));
        match icon {
            ReaderHeaderIcon::Back => {
                path.move_to(point(15., 6.));
                path.line_to(point(9., 12.));
                path.line_to(point(15., 18.));
            }
            ReaderHeaderIcon::Search => {
                let radius = gpui::point(px(8. * 20. / 24.), px(8. * 20. / 24.));
                path.move_to(point(19., 11.));
                path.arc_to(radius, px(0.), false, true, point(3., 11.));
                path.arc_to(radius, px(0.), false, true, point(19., 11.));
                path.close();
                path.move_to(point(16.65, 16.65));
                path.line_to(point(21., 21.));
            }
            ReaderHeaderIcon::Close => {
                path.move_to(point(6., 6.));
                path.line_to(point(18., 18.));
                path.move_to(point(18., 6.));
                path.line_to(point(6., 18.));
            }
        }
        if let Ok(path) = path.build() { window.paint_path(path, rgb(color)); }
    }).w(px(20.)).h(px(20.))
}

pub(crate) fn player_loading_icon(color: u32, rotation: f32) -> impl IntoElement {
    gpui::canvas(|_, _, _| (), move |bounds, (), window, _| {
        let mut path = gpui::PathBuilder::stroke(px(2.));
        for index in 0..=18 {
            let angle = rotation * std::f32::consts::TAU
                + (index as f32 / 24.) * std::f32::consts::TAU;
            let point = gpui::point(bounds.origin.x + px(10. + 7. * angle.cos()),
                bounds.origin.y + px(10. + 7. * angle.sin()));
            if index == 0 { path.move_to(point); } else { path.line_to(point); }
        }
        if let Ok(path) = path.build() { window.paint_path(path, rgb(color)); }
    }).w(px(20.)).h(px(20.))
}

// The same 24-unit shapes used by the web player's SVGs, drawn in a
// 20-pixel box. The surrounding control retains its larger touch target.
pub(crate) fn player_icon(icon: PlayerIcon, color: u32) -> impl IntoElement {
    gpui::canvas(|_, _, _| (), move |bounds, (), window, _| {
        let point = |x: f32, y: f32| gpui::point(
            bounds.origin.x + px(x * 20. / 24.), bounds.origin.y + px(y * 20. / 24.));
        let mut fill = |points: &[(f32, f32)]| {
            let mut path = gpui::PathBuilder::fill();
            path.move_to(point(points[0].0, points[0].1));
            for &(x, y) in &points[1..] { path.line_to(point(x, y)); }
            path.close();
            if let Ok(path) = path.build() { window.paint_path(path, rgb(color)); }
        };
        match icon {
            PlayerIcon::Play => fill(&[(8., 5.), (8., 19.), (19., 12.)]),
            PlayerIcon::Pause => {
                fill(&[(6., 4.), (10., 4.), (10., 20.), (6., 20.)]);
                fill(&[(14., 4.), (18., 4.), (18., 20.), (14., 20.)]);
            }
            PlayerIcon::Previous => {
                fill(&[(6., 6.), (8., 6.), (8., 18.), (6., 18.)]);
                fill(&[(9.5, 12.), (18., 18.), (18., 6.)]);
            }
            PlayerIcon::Next => {
                fill(&[(16., 6.), (18., 6.), (18., 18.), (16., 18.)]);
                fill(&[(6., 18.), (14.5, 12.), (6., 6.)]);
            }
            PlayerIcon::Settings => {
                for (x0, y0, x1, y1) in [
                    (4., 21., 4., 14.), (4., 10., 4., 3.),
                    (12., 21., 12., 12.), (12., 8., 12., 3.),
                    (20., 21., 20., 16.), (20., 12., 20., 3.),
                    (1., 14., 7., 14.), (9., 8., 15., 8.), (17., 16., 23., 16.),
                ] {
                    let mut path = gpui::PathBuilder::stroke(px(20. / 12.));
                    path.move_to(point(x0, y0));
                    path.line_to(point(x1, y1));
                    if let Ok(path) = path.build() { window.paint_path(path, rgb(color)); }
                }
            }
            PlayerIcon::Details { expanded } => {
                let (edge, center) = if expanded { (15., 9.) } else { (9., 15.) };
                let mut path = gpui::PathBuilder::stroke(px(2.));
                path.move_to(point(6., edge));
                path.line_to(point(12., center));
                path.line_to(point(18., edge));
                if let Ok(path) = path.build() { window.paint_path(path, rgb(color)); }
            }
        }
    }).w(px(20.)).h(px(20.))
}
