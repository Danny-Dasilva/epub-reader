//! Illustrations: one at a time over the page, and freed with their chapter.
use super::*;

impl Reader {
    /// The decoder and the GPU keep every picture ever shown. Give back those
    /// of the chapter that is about to be replaced.
    pub(super) fn release_pictures(&mut self, cx: &mut Context<Self>) {
        self.open_picture = None;
        let pictures: Vec<Arc<Image>> = self.blocks.iter().filter_map(|block| match block {
            #[cfg(feature = "reader-background-images")]
            ReadingBlock::Image { image, .. } => image.borrow().image.clone(),
            #[cfg(not(feature = "reader-background-images"))]
            ReadingBlock::Image { image, .. } => image.clone(),
            _ => None,
        }).collect();
        if pictures.is_empty() { return; }
        let Some(window) = cx.windows().into_iter().next() else { return; };
        // The window is in use while it handles an event or draws.
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| for picture in pictures { picture.release(window, cx); });
        });
    }

    pub(super) fn picture_viewer(&self, cx: &Context<Self>) -> Option<gpui::AnyElement> {
        let (picture, description) = self.open_picture.clone()?;
        let reader = cx.weak_entity();
        Some(div().id("picture-viewer").absolute().inset_0().occlude().flex().flex_col().bg(rgb(0x000000))
            .pt(status_bar_height()).pb(px(21.).max(navigation_buttons_height()))
            .role(gpui::Role::Button).focusable()
            .aria_label(if description.is_empty() { "Picture. Closes the picture".into() } else { format!("{description}. Closes the picture") })
            .on_click(cx.listener(|this, _, _, cx| { this.open_picture = None; cx.notify(); }))
            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                let _ = reader.update(cx, |this, cx| { this.open_picture = None; cx.notify(); });
            })
            .child(div().flex_1().min_h_0().relative()
                .child(img(picture).absolute().inset_0().w_full().h_full().object_fit(gpui::ObjectFit::Contain)))
            .when(!description.is_empty(), |view| view.child(div().flex_shrink_0().px_5().py_3().text_sm().text_center()
                .text_color(rgb(0xd4d4d4)).child(description)))
            .into_any_element())
    }
}
