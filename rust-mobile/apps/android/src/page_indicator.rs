//! The wide reader's margin page number, shared by the native clients.

use crate::reader_theme::Palette;
use gpui::{Animation, AnimationExt, AnyElement, ElementId, Role, div, prelude::*, px, rgb};
#[cfg(not(target_os = "android"))]
use gpui_kit::gpui;
use std::time::Duration;

#[derive(Default)]
pub(crate) struct PageIndicator {
    page: Option<usize>,
    pulsing: bool,
}

impl PageIndicator {
    pub(crate) fn element(
        &mut self,
        page: Option<(usize, usize)>,
        visible: bool,
        reduced_motion: bool,
        palette: Palette,
        font: Option<&'static str>,
    ) -> Option<AnyElement> {
        let previous = std::mem::replace(&mut self.page, page.map(|(number, _)| number));
        if !visible || reduced_motion || page.is_none() {
            self.pulsing = false;
        } else if previous != self.page {
            self.pulsing = previous.is_some();
        }
        let (number, total) = page.filter(|_| visible)?;
        let muted = gpui::Hsla::from(rgb(palette.muted));
        let marker = div()
            .id("reader-page-indicator")
            .absolute()
            .left(px(24.))
            .top(gpui::relative(0.5))
            .w(px(48.))
            .text_center()
            .text_xs()
            .text_color(muted)
            .role(Role::Group)
            .aria_label(format!("Page {number} of {total}"))
            .when_some(font, |marker, font| marker.font_family(font))
            .child(number.to_string());

        Some(if self.pulsing {
            let text = gpui::Hsla::from(rgb(palette.text));
            marker
                .with_animation(
                    ElementId::named_usize("page-turn", number),
                    Animation::new(Duration::from_millis(400)).with_max_fps(30.),
                    move |marker, progress| {
                        marker.text_color(muted.blend(text.opacity((1. - progress).powi(2))))
                    },
                )
                .into_any_element()
        } else {
            marker.into_any_element()
        })
    }
}
