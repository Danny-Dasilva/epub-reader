use gpui_kit::{
    canvas, point, px, rgb, App, Bounds, BoxShadow, Div, ElementId, FocusHandle,
    InteractiveElement, ListState, ParentElement, Pixels, ScrollHandle, Size, Stateful, Styled,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone, Default)]
pub(crate) struct PanelKeyboard {
    handles: Rc<RefCell<HashMap<ElementId, FocusHandle>>>,
    revealed: Rc<RefCell<Option<(FocusHandle, Size<Pixels>)>>>,
    pub(crate) scroll: ScrollHandle,
}

impl PanelKeyboard {
    pub(crate) fn reset(&self) {
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.handles.borrow_mut().clear();
        self.revealed.borrow_mut().take();
    }

    pub(crate) fn handle(&self, key: impl Into<ElementId>, cx: &App) -> FocusHandle {
        self.handles
            .borrow_mut()
            .entry(key.into())
            .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true))
            .clone()
    }

    pub(crate) fn control(
        &self,
        key: impl Into<ElementId>,
        element: Stateful<Div>,
        color: u32,
        cx: &App,
    ) -> Stateful<Div> {
        self.bind(element, self.handle(key, cx), color, None)
    }

    pub(crate) fn bind(
        &self,
        element: Stateful<Div>,
        handle: FocusHandle,
        color: u32,
        row: Option<(ListState, usize)>,
    ) -> Stateful<Div> {
        let scroll = self.scroll.clone();
        let revealed = self.revealed.clone();
        element
            .relative()
            .track_focus(&handle)
            .focus_visible(move |style| {
                style.shadow(vec![BoxShadow::new(px(0.), px(0.), rgb(color).into())
                    .spread_radius(px(2.))
                    .inset()])
            })
            .child(
                canvas(
                    move |bounds, window, _| {
                        let mut visible = scroll.bounds().size;
                        if !handle.is_focused(window) || (visible.height <= px(0.) && row.is_none())
                        {
                            return;
                        }
                        if visible.height <= px(0.) {
                            visible = window.viewport_size();
                        }
                        let mut revealed = revealed.borrow_mut();
                        if revealed
                            .as_ref()
                            .is_some_and(|(previous, size)| previous == &handle && *size == visible)
                        {
                            return;
                        }
                        *revealed = Some((handle.clone(), visible));
                        let offset = scroll.offset();
                        let scroll = scroll.clone();
                        let focus = handle.clone();
                        let row = row.clone();
                        // A chapter list is still laying out its children during prepaint.
                        window.on_next_frame(move |window, _| {
                            if !focus.is_focused(window) || scroll.offset() != offset {
                                return;
                            }
                            let mut moved_row = false;
                            let target = if let Some((list, index)) = row {
                                let visible = list.viewport_bounds();
                                if visible.size.height > px(0.)
                                    && (bounds.top() < visible.top()
                                        || bounds.bottom() > visible.bottom())
                                {
                                    list.scroll_to_reveal_item(index);
                                    moved_row = true;
                                }
                                visible
                            } else {
                                bounds
                            };
                            if reveal(&scroll, target) || moved_row {
                                window.refresh();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
    }
}

fn reveal(scroll: &ScrollHandle, target: Bounds<Pixels>) -> bool {
    let visible = scroll.bounds();
    if visible.size.height <= px(0.) || target.size.height <= px(0.) {
        return false;
    }
    let delta = if target.size.height > visible.size.height || target.top() < visible.top() {
        visible.top() - target.top()
    } else {
        (visible.bottom() - target.bottom()).min(px(0.))
    };
    let offset = scroll.offset();
    let next = (offset.y + delta).clamp(-scroll.max_offset().y, px(0.));
    if next == offset.y {
        return false;
    }
    scroll.set_offset(point(offset.x, next));
    true
}
