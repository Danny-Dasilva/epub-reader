// Copyright 2025 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from the Flutter engine.
// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use std::time::{Duration, Instant};

use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Node as NodeData,
    NodeId as LocalNodeId, Orientation, Point, Role, ScrollUnit, TextSelection, Tree as TreeData,
    TreeId, TreeUpdate,
};
use accesskit_consumer::{FilterResult, Node, TextPosition, Tree, TreeChangeHandler};
use jni::{
    JNIEnv,
    objects::JObject,
    sys::{jfloat, jint},
};

use crate::{
    action::{PlatformAction, PlatformActionInner},
    event::{QueuedEvent, QueuedEvents, ScrollDimension},
    filters::filter,
    node::{NodeWrapper, add_action},
    util::*,
};

fn enqueue_window_content_changed(events: &mut Vec<QueuedEvent>) {
    events.push(QueuedEvent::WindowContentChanged {
        virtual_view_id: HOST_VIEW_ID,
    });
}

fn enqueue_focus_event_if_applicable(
    events: &mut Vec<QueuedEvent>,
    node_id_map: &mut NodeIdMap,
    node: &Node,
) {
    if node.is_root() && node.role() == Role::Window {
        return;
    }
    let id = node_id_map.get_or_create_java_id(node);
    events.push(QueuedEvent::Simple {
        virtual_view_id: id,
        event_type: EVENT_VIEW_FOCUSED,
    });
}

struct AdapterChangeHandler<'a> {
    events: &'a mut Vec<QueuedEvent>,
    node_id_map: &'a mut NodeIdMap,
    accessibility_focus: Option<jint>,
    requested_range_value: &'a mut Option<RequestedRangeValue>,
    removed_focus: Option<(String, jint)>,
    focus_successors: Vec<(String, jint)>,
    enqueued_window_content_changed: bool,
}

impl<'a> AdapterChangeHandler<'a> {
    fn new(
        events: &'a mut Vec<QueuedEvent>,
        node_id_map: &'a mut NodeIdMap,
        accessibility_focus: Option<jint>,
        requested_range_value: &'a mut Option<RequestedRangeValue>,
    ) -> Self {
        Self {
            events,
            node_id_map,
            accessibility_focus,
            requested_range_value,
            removed_focus: None,
            focus_successors: Vec::new(),
            enqueued_window_content_changed: false,
        }
    }
}

// Successor-only identities can receive focus from a control without becoming
// focus donors themselves (for example, the first result at a page boundary).
fn focus_successor_key(author: &str) -> Option<&str> {
    author.strip_prefix("focus-preserve:").or_else(|| author.strip_prefix("focus-successor:"))
}

// The range remains readable as it changes. Speak a change only when the
// accessibility service adjusts the control.
fn announces_range_actions_only(node: &Node) -> bool {
    node.role() == Role::Slider && node.author_id().is_some_and(|author| {
        author.starts_with("focus-preserve:range-on-action:")
    })
}

#[derive(Debug)]
struct RequestedRangeValue {
    id: jint,
    value: f64,
    expires: Instant,
}

impl RequestedRangeValue {
    fn new(node: &Node, id: jint, destination: impl FnOnce(f64, f64) -> f64) -> Option<Self> {
        if !announces_range_actions_only(node) { return None; }
        let current = node.numeric_value()?;
        let min = node.min_numeric_value()?;
        let max = node.max_numeric_value()?;
        let step = node.numeric_value_step()?;
        if !step.is_finite() || step <= 0. || !min.is_finite() || !max.is_finite() || min > max {
            return None;
        }
        let requested = destination(current, step);
        let value = (min + ((requested - min) / step).round() * step).clamp(min, max);
        (value.is_finite() && value != current).then(|| Self {
            id,
            value,
            expires: Instant::now() + Duration::from_secs(1),
        })
    }
}

impl AdapterChangeHandler<'_> {
    fn enqueue_window_content_changed_if_needed(&mut self) {
        if self.enqueued_window_content_changed {
            return;
        }
        enqueue_window_content_changed(self.events);
        self.enqueued_window_content_changed = true;
    }
}

impl TreeChangeHandler for AdapterChangeHandler<'_> {
    fn node_added(&mut self, node: &Node) {
        self.enqueue_window_content_changed_if_needed();
        // Only controls that explicitly opt in with a unique author ID can
        // inherit accessibility focus when their action identity changes.
        if let Some(key) = node.author_id().and_then(focus_successor_key) {
            if filter(node) == FilterResult::Include && !node.is_disabled() && node.is_focusable(&filter) {
                let id = self.node_id_map.get_or_create_java_id(node);
                self.focus_successors.push((key.to_owned(), id));
            }
        }
        // TODO: live regions?
    }

    fn node_updated(&mut self, old_node: &Node, new_node: &Node) {
        self.enqueue_window_content_changed_if_needed();
        if filter(new_node) != FilterResult::Include {
            return;
        }
        let old_wrapper = NodeWrapper(old_node);
        let new_wrapper = NodeWrapper(new_node);
        let old_text = old_wrapper.text();
        let new_text = new_wrapper.text();
        if old_text != new_text {
            let id = self.node_id_map.get_or_create_java_id(new_node);
            self.events.push(QueuedEvent::TextChanged {
                virtual_view_id: id,
                old: old_text.unwrap_or_else(String::new),
                new: new_text.clone().unwrap_or_else(String::new),
            });
        }
        if old_node.raw_text_selection() != new_node.raw_text_selection()
            || (new_node.raw_text_selection().is_some()
                && old_node.is_focused() != new_node.is_focused())
        {
            if let Some((start, end)) = new_wrapper.text_selection() {
                if let Some(text) = new_text {
                    let id = self.node_id_map.get_or_create_java_id(new_node);
                    self.events.push(QueuedEvent::TextSelectionChanged {
                        virtual_view_id: id,
                        text,
                        start: start as jint,
                        end: end as jint,
                    });
                }
            }
        }
        let scroll_x = old_wrapper
            .scroll_x()
            .zip(new_wrapper.scroll_x())
            .and_then(|(old, new)| {
                (new != old).then(|| ScrollDimension {
                    current: new,
                    delta: new - old,
                    max: new_wrapper.max_scroll_x(),
                })
            });
        let scroll_y = old_wrapper
            .scroll_y()
            .zip(new_wrapper.scroll_y())
            .and_then(|(old, new)| {
                (new != old).then(|| ScrollDimension {
                    current: new,
                    delta: new - old,
                    max: new_wrapper.max_scroll_y(),
                })
            });
        if scroll_x.is_some() || scroll_y.is_some() {
            let id = self.node_id_map.get_or_create_java_id(new_node);
            self.events.push(QueuedEvent::Scrolled {
                virtual_view_id: id,
                x: scroll_x,
                y: scroll_y,
            });
        }
        if old_node.numeric_value() != new_node.numeric_value() && new_node.data().value().is_none()
        {
            if let (Some(current), Some(min), Some(max)) = (
                new_node.numeric_value(),
                new_node.min_numeric_value(),
                new_node.max_numeric_value(),
            ) {
                let id = self.node_id_map.get_or_create_java_id(new_node);
                if announces_range_actions_only(new_node) {
                    let requested = self.requested_range_value.take_if(|request| request.id == id);
                    if self.accessibility_focus != Some(id) || !requested.is_some_and(|request| {
                        request.value == current && Instant::now() <= request.expires
                    }) {
                        return;
                    }
                }
                let event_type = if self.accessibility_focus == Some(id) {
                    EVENT_VIEW_SELECTED
                } else {
                    EVENT_VIEW_SCROLLED
                };
                self.events.push(QueuedEvent::RangeValueChanged {
                    virtual_view_id: id,
                    event_type,
                    current,
                    min,
                    max,
                });
            }
        }
        // TODO: other events
    }

    fn focus_moved(&mut self, _old_node: Option<&Node>, new_node: Option<&Node>) {
        if let Some(new_node) = new_node {
            enqueue_focus_event_if_applicable(self.events, self.node_id_map, new_node);
        }
    }

    fn node_removed(&mut self, node: &Node) {
        self.enqueue_window_content_changed_if_needed();
        if let Some(focused) = self.accessibility_focus {
            if self.node_id_map.get_accesskit_id(focused) == Some(node.id()) {
                if let Some(key) = node.author_id().and_then(|id| id.strip_prefix("focus-preserve:")) {
                    self.removed_focus = Some((key.to_owned(), focused));
                }
            }
        }
        // TODO: other events?
    }
}

const PLACEHOLDER_ROOT_ID: LocalNodeId = LocalNodeId(0);

#[derive(Debug, Default)]
enum State {
    #[default]
    Inactive,
    Placeholder(Tree),
    Active(Tree),
}

impl State {
    fn get_or_init_tree<H: ActivationHandler + ?Sized>(
        &mut self,
        activation_handler: &mut H,
    ) -> &Tree {
        match self {
            Self::Inactive => {
                *self = match activation_handler.request_initial_tree() {
                    Some(initial_state) => Self::Active(Tree::new(initial_state, true)),
                    None => {
                        let placeholder_update = TreeUpdate {
                            nodes: vec![(PLACEHOLDER_ROOT_ID, NodeData::new(Role::Window))],
                            tree: Some(TreeData::new(PLACEHOLDER_ROOT_ID)),
                            tree_id: TreeId::ROOT,
                            focus: PLACEHOLDER_ROOT_ID,
                        };
                        Self::Placeholder(Tree::new(placeholder_update, true))
                    }
                };
                self.get_or_init_tree(activation_handler)
            }
            Self::Placeholder(tree) => tree,
            Self::Active(tree) => tree,
        }
    }

    fn get_full_tree(&mut self) -> Option<&mut Tree> {
        match self {
            Self::Inactive => None,
            Self::Placeholder(_) => None,
            Self::Active(tree) => Some(tree),
        }
    }
}

fn update_tree(
    events: &mut Vec<QueuedEvent>,
    node_id_map: &mut NodeIdMap,
    accessibility_focus: Option<jint>,
    requested_range_value: &mut Option<RequestedRangeValue>,
    tree: &mut Tree,
    update: TreeUpdate,
) -> Option<jint> {
    let mut handler = AdapterChangeHandler::new(events, node_id_map, accessibility_focus, requested_range_value);
    tree.update_and_process_changes(update, &mut handler);
    let replacement = handler.removed_focus.as_ref().and_then(|(author, old)| {
        let mut matches = handler.focus_successors.iter().filter(|(candidate, _)| candidate == author);
        let (_, next) = matches.next()?;
        (matches.next().is_none() && next != old).then_some((*old, *next, author.clone()))
    });
    drop(handler);
    if let Some((old, next, author)) = replacement {
        // Do not transfer to an ambiguous author ID, including an unchanged
        // node that did not appear in the change handler's added-node list.
        let state = tree.state();
        let mut pending = vec![state.root()];
        let mut matches = 0usize;
        while let Some(node) = pending.pop() {
            if node.author_id().and_then(focus_successor_key) == Some(author.as_str()) {
                matches += 1;
                if matches > 1 { return None; }
            }
            pending.extend(node.children());
        }
        if matches != 1 { return None; }
        events.push(QueuedEvent::InvalidateHost);
        events.push(QueuedEvent::Simple { virtual_view_id: old, event_type: EVENT_VIEW_ACCESSIBILITY_FOCUS_CLEARED });
        events.push(QueuedEvent::Simple { virtual_view_id: next, event_type: EVENT_VIEW_ACCESSIBILITY_FOCUSED });
        Some(next)
    } else { None }
}

/// Low-level AccessKit adapter for Android.
///
/// This layer provides maximum flexibility in the application threading
/// model, the interface between Java and native code, and the implementation
/// of action callbacks, at the expense of requiring its caller to provide
/// glue code. For a higher-level implementation built on this type, see
/// [`InjectingAdapter`].
///
/// [`InjectingAdapter`]: crate::InjectingAdapter
#[derive(Debug, Default)]
pub struct Adapter {
    node_id_map: NodeIdMap,
    state: State,
    accessibility_focus: Option<jint>,
    requested_range_value: Option<RequestedRangeValue>,
    hover_target: Option<jint>,
}

impl Adapter {
    /// If and only if the tree has been initialized, call the provided function
    /// and apply the resulting update. Note: If the caller's implementation of
    /// [`ActivationHandler::request_initial_tree`] initially returned `None`,
    /// the [`TreeUpdate`] returned by the provided function must contain
    /// a full tree.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it.
    ///
    /// This method may be safely called on any thread, but refer to
    /// [`QueuedEvents::raise`] for restrictions on the context in which
    /// it should be called.
    pub fn update_if_active(
        &mut self,
        update_factory: impl FnOnce() -> TreeUpdate,
    ) -> Option<QueuedEvents> {
        match &mut self.state {
            State::Inactive => None,
            State::Placeholder(_) => {
                let tree = Tree::new(update_factory(), true);
                let mut events = Vec::new();
                enqueue_window_content_changed(&mut events);
                let state = tree.state();
                if let Some(focus) = state.focus() {
                    enqueue_focus_event_if_applicable(&mut events, &mut self.node_id_map, &focus);
                }
                self.state = State::Active(tree);
                Some(QueuedEvents(events))
            }
            State::Active(tree) => {
                let mut events = Vec::new();
                if let Some(focus) = update_tree(
                    &mut events,
                    &mut self.node_id_map,
                    self.accessibility_focus,
                    &mut self.requested_range_value,
                    tree,
                    update_factory(),
                ) { self.accessibility_focus = Some(focus); }
                Some(QueuedEvents(events))
            }
        }
    }

    /// Create an `AccessibilityNodeInfo` for the AccessKit node
    /// corresponding to the given virtual view ID. Returns null if
    /// there is no such node.
    ///
    /// The `host` parameter is the Android view for this adapter.
    /// It must be an instance of `android.view.View` or a subclass.
    pub fn create_accessibility_node_info<'local, H: ActivationHandler + ?Sized>(
        &mut self,
        activation_handler: &mut H,
        env: &mut JNIEnv<'local>,
        host: &JObject,
        virtual_view_id: jint,
    ) -> JObject<'local> {
        let tree = self.state.get_or_init_tree(activation_handler);
        let tree_state = tree.state();
        let node = if virtual_view_id == HOST_VIEW_ID {
            tree_state.root()
        } else {
            let Some(accesskit_id) = self.node_id_map.get_accesskit_id(virtual_view_id) else {
                return JObject::null();
            };
            let Some(node) = tree_state.node_by_id(accesskit_id) else {
                return JObject::null();
            };
            node
        };

        let node_info_class = env
            .find_class("android/view/accessibility/AccessibilityNodeInfo")
            .unwrap();
        let node_info = env
            .call_static_method(
                &node_info_class,
                "obtain",
                "(Landroid/view/View;I)Landroid/view/accessibility/AccessibilityNodeInfo;",
                &[host.into(), virtual_view_id.into()],
            )
            .unwrap()
            .l()
            .unwrap();

        let package_name = get_package_name(env, host);
        env.call_method(
            &node_info,
            "setPackageName",
            "(Ljava/lang/CharSequence;)V",
            &[(&package_name).into()],
        )
        .unwrap();

        let wrapper = NodeWrapper(&node);
        wrapper.populate_node_info(env, host, &mut self.node_id_map, &node_info);

        let is_accessibility_focus = self.accessibility_focus == Some(virtual_view_id);
        env.call_method(
            &node_info,
            "setAccessibilityFocused",
            "(Z)V",
            &[is_accessibility_focus.into()],
        )
        .unwrap();
        add_action(
            env,
            &node_info,
            if is_accessibility_focus {
                ACTION_CLEAR_ACCESSIBILITY_FOCUS
            } else {
                ACTION_ACCESSIBILITY_FOCUS
            },
        );

        node_info
    }

    /// Create an `AccessibilityNodeInfo` for the AccessKit node
    /// with the given focus type. Returns null if there is no such node.
    ///
    /// The `host` parameter is the Android view for this adapter.
    /// It must be an instance of `android.view.View` or a subclass.
    pub fn find_focus<'local, H: ActivationHandler + ?Sized>(
        &mut self,
        activation_handler: &mut H,
        env: &mut JNIEnv<'local>,
        host: &JObject,
        focus_type: jint,
    ) -> JObject<'local> {
        let virtual_view_id = match focus_type {
            FOCUS_INPUT => {
                let tree = self.state.get_or_init_tree(activation_handler);
                let tree_state = tree.state();
                let node = tree_state.focus_in_tree();
                self.node_id_map.get_or_create_java_id(&node)
            }
            FOCUS_ACCESSIBILITY => {
                let Some(id) = self.accessibility_focus else {
                    return JObject::null();
                };
                id
            }
            _ => return JObject::null(),
        };
        self.create_accessibility_node_info(activation_handler, env, host, virtual_view_id)
    }

    fn perform_simple_action<H: ActionHandler + ?Sized>(
        &mut self,
        action_handler: &mut H,
        virtual_view_id: jint,
        action: jint,
    ) -> Option<QueuedEvents> {
        let tree = self.state.get_full_tree()?;
        let tree_state = tree.state();
        let target = if virtual_view_id == HOST_VIEW_ID {
            tree_state.root_id()
        } else {
            self.node_id_map.get_accesskit_id(virtual_view_id)?
        };
        let (target_node, target_tree) = tree_state.locate_node(target)?;
        // A stale Android node can still send an action after the control
        // becomes unavailable. Do not dispatch activation or scrolling to it.
        if matches!(action, ACTION_CLICK | ACTION_SCROLL_BACKWARD | ACTION_SCROLL_FORWARD)
            && tree_state.node_by_id(target).is_some_and(|node| node.is_disabled()) {
            return None;
        }
        let mut events = Vec::new();
        let request = match action {
            ACTION_CLICK => ActionRequest {
                action: {
                    let node = tree_state.node_by_id(target).unwrap();
                    if node.is_focusable(&filter)
                        && !node.is_focused()
                        && !node.is_clickable(&filter)
                    {
                        Action::Focus
                    } else {
                        Action::Click
                    }
                },
                target_tree,
                target_node,
                data: None,
            },
            ACTION_FOCUS => ActionRequest {
                action: Action::Focus,
                target_tree,
                target_node,
                data: None,
            },
            ACTION_SCROLL_BACKWARD | ACTION_SCROLL_FORWARD => ActionRequest {
                action: {
                    let node = tree_state.node_by_id(target).unwrap();
                    if let Some(orientation) = node.orientation() {
                        match orientation {
                            Orientation::Horizontal => {
                                if action == ACTION_SCROLL_BACKWARD {
                                    Action::ScrollLeft
                                } else {
                                    Action::ScrollRight
                                }
                            }
                            Orientation::Vertical => {
                                if action == ACTION_SCROLL_BACKWARD {
                                    Action::ScrollUp
                                } else {
                                    Action::ScrollDown
                                }
                            }
                        }
                    } else if action == ACTION_SCROLL_BACKWARD {
                        if node.supports_action(Action::ScrollUp, &filter) {
                            Action::ScrollUp
                        } else {
                            Action::ScrollLeft
                        }
                    } else if node.supports_action(Action::ScrollDown, &filter) {
                        Action::ScrollDown
                    } else {
                        Action::ScrollRight
                    }
                },
                target_tree,
                target_node,
                data: Some(ActionData::ScrollUnit(ScrollUnit::Page)),
            },
            ACTION_ACCESSIBILITY_FOCUS => {
                if self.accessibility_focus != Some(virtual_view_id) {
                    self.requested_range_value = None;
                }
                self.accessibility_focus = Some(virtual_view_id);
                events.push(QueuedEvent::InvalidateHost);
                events.push(QueuedEvent::Simple {
                    virtual_view_id,
                    event_type: EVENT_VIEW_ACCESSIBILITY_FOCUSED,
                });
                return Some(QueuedEvents(events));
            }
            ACTION_CLEAR_ACCESSIBILITY_FOCUS => {
                if self.accessibility_focus == Some(virtual_view_id) {
                    self.accessibility_focus = None;
                    self.requested_range_value = None;
                }
                events.push(QueuedEvent::InvalidateHost);
                events.push(QueuedEvent::Simple {
                    virtual_view_id,
                    event_type: EVENT_VIEW_ACCESSIBILITY_FOCUS_CLEARED,
                });
                return Some(QueuedEvents(events));
            }
            _ => {
                return None;
            }
        };
        if matches!(action, ACTION_SCROLL_BACKWARD | ACTION_SCROLL_FORWARD)
            && self.accessibility_focus == Some(virtual_view_id)
        {
            let node = tree_state.node_by_id(target)?;
            let direction = if action == ACTION_SCROLL_BACKWARD { -1. } else { 1. };
            self.requested_range_value = RequestedRangeValue::new(&node, virtual_view_id,
                |current, step| current + direction * step);
        }
        action_handler.do_action(request);
        if action == ACTION_CLICK {
            events.push(QueuedEvent::Simple {
                virtual_view_id,
                event_type: EVENT_VIEW_CLICKED,
            });
        }
        Some(QueuedEvents(events))
    }

    fn set_text_selection_common<H: ActionHandler + ?Sized, F, Extra>(
        &mut self,
        action_handler: &mut H,
        events: &mut Vec<QueuedEvent>,
        virtual_view_id: jint,
        selection_factory: F,
    ) -> Option<Extra>
    where
        for<'a> F: FnOnce(&'a Node<'a>) -> Option<(TextPosition<'a>, TextPosition<'a>, Extra)>,
    {
        let tree = self.state.get_full_tree()?;
        let tree_state = tree.state();
        let node = if virtual_view_id == HOST_VIEW_ID {
            tree_state.root()
        } else {
            let id = self.node_id_map.get_accesskit_id(virtual_view_id)?;
            tree_state.node_by_id(id).unwrap()
        };
        let (node_id, tree_id) = tree_state.locate_node(node.id())?;
        let (focus_id, _) = tree_state.locate_node(tree_state.focus_id_in_tree())?;
        // TalkBack expects the text selection change to take effect
        // immediately, so we optimistically update the node.
        // But don't be *too* optimistic.
        if !node.supports_action(Action::SetTextSelection, &filter) {
            return None;
        }
        let (anchor, focus, extra) = selection_factory(&node)?;
        let selection = TextSelection {
            anchor: anchor.to_raw(),
            focus: focus.to_raw(),
        };
        let mut new_node = node.data().clone();
        new_node.set_text_selection(selection);
        let update = TreeUpdate {
            nodes: vec![(node_id, new_node)],
            tree: None,
            tree_id,
            focus: focus_id,
        };
        if let Some(focus) = update_tree(
            events,
            &mut self.node_id_map,
            self.accessibility_focus,
            &mut self.requested_range_value,
            tree,
            update,
        ) { self.accessibility_focus = Some(focus); }
        let request = ActionRequest {
            action: Action::SetTextSelection,
            target_tree: tree_id,
            target_node: node_id,
            data: Some(ActionData::SetTextSelection(selection)),
        };
        action_handler.do_action(request);
        Some(extra)
    }

    fn set_text_selection<H: ActionHandler + ?Sized>(
        &mut self,
        action_handler: &mut H,
        virtual_view_id: jint,
        anchor: jint,
        focus: jint,
    ) -> Option<QueuedEvents> {
        let mut events = Vec::new();
        self.set_text_selection_common(action_handler, &mut events, virtual_view_id, |node| {
            let anchor = usize::try_from(anchor).ok()?;
            let anchor = node.text_position_from_global_utf16_index(anchor)?;
            let focus = usize::try_from(focus).ok()?;
            let focus = node.text_position_from_global_utf16_index(focus)?;
            Some((anchor, focus, ()))
        })?;
        Some(QueuedEvents(events))
    }

    fn collapse_text_selection<H: ActionHandler + ?Sized>(
        &mut self,
        action_handler: &mut H,
        virtual_view_id: jint,
    ) -> Option<QueuedEvents> {
        let mut events = Vec::new();
        self.set_text_selection_common(action_handler, &mut events, virtual_view_id, |node| {
            node.text_selection_focus().map(|pos| (pos, pos, ()))
        })?;
        Some(QueuedEvents(events))
    }

    fn traverse_text<H: ActionHandler + ?Sized>(
        &mut self,
        action_handler: &mut H,
        virtual_view_id: jint,
        granularity: jint,
        forward: bool,
        extend_selection: bool,
    ) -> Option<QueuedEvents> {
        let mut events = Vec::new();
        let (segment_start, segment_end) =
            self.set_text_selection_common(action_handler, &mut events, virtual_view_id, |node| {
                let current = node.text_selection_focus().unwrap_or_else(|| {
                    let range = node.document_range();
                    if forward { range.start() } else { range.end() }
                });
                if (forward && current.is_document_end())
                    || (!forward && current.is_document_start())
                {
                    return None;
                }
                let current = if forward {
                    current.biased_to_start()
                } else {
                    current.biased_to_end()
                };
                let (segment_start, segment_end) = match granularity {
                    MOVEMENT_GRANULARITY_CHARACTER => {
                        if forward {
                            (current, current.forward_to_character_end())
                        } else {
                            (current.backward_to_character_start(), current)
                        }
                    }
                    MOVEMENT_GRANULARITY_WORD => {
                        if forward {
                            let start = if current.is_word_start() {
                                current
                            } else {
                                let start = current.forward_to_word_start();
                                if start.is_document_end() {
                                    return None;
                                }
                                start
                            };
                            (start, start.forward_to_word_end())
                        } else {
                            let end = if current.is_line_end() || current.is_word_start() {
                                current
                            } else {
                                let end = current.backward_to_word_start().biased_to_end();
                                if end.is_document_start() {
                                    return None;
                                }
                                end
                            };
                            (end.backward_to_word_start(), end)
                        }
                    }
                    MOVEMENT_GRANULARITY_LINE => {
                        if forward {
                            let start = if current.is_line_start() {
                                current
                            } else {
                                let start = current.forward_to_line_start();
                                if start.is_document_end() {
                                    return None;
                                }
                                start
                            };
                            (start, start.forward_to_line_end())
                        } else {
                            let end = if current.is_line_end() {
                                current
                            } else {
                                let end = current.backward_to_line_start().biased_to_end();
                                if end.is_document_start() {
                                    return None;
                                }
                                end
                            };
                            (end.backward_to_line_start(), end)
                        }
                    }
                    MOVEMENT_GRANULARITY_PARAGRAPH => {
                        if forward {
                            let mut start = current;
                            while start.is_paragraph_separator() {
                                start = start.forward_to_paragraph_start();
                            }
                            if start.is_document_end() {
                                return None;
                            }
                            let mut end = start.forward_to_paragraph_end();
                            let prev = end.backward_to_character_start();
                            if prev.is_paragraph_separator() {
                                end = prev;
                            }
                            (start, end)
                        } else {
                            let mut end = current;
                            while !end.is_document_start()
                                && end.backward_to_character_start().is_paragraph_separator()
                            {
                                end = end.backward_to_character_start();
                            }
                            if end.is_document_start() {
                                return None;
                            }
                            (end.backward_to_paragraph_start(), end)
                        }
                    }
                    _ => {
                        return None;
                    }
                };
                if segment_start == segment_end {
                    return None;
                }
                let focus = if forward { segment_end } else { segment_start };
                let anchor = if extend_selection {
                    node.text_selection_anchor().unwrap_or(if forward {
                        segment_start
                    } else {
                        segment_end
                    })
                } else {
                    focus
                };
                Some((
                    anchor,
                    focus,
                    (
                        segment_start.to_global_utf16_index(),
                        segment_end.to_global_utf16_index(),
                    ),
                ))
            })?;
        events.push(QueuedEvent::TextTraversed {
            virtual_view_id,
            granularity,
            forward,
            segment_start: segment_start as jint,
            segment_end: segment_end as jint,
        });
        Some(QueuedEvents(events))
    }

    /// Perform the specified accessibility action.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it, and the Java `performAction` method
    /// must return `true`. Otherwise, the Java `performAction` method
    /// must either handle the action some other way or return `false`.
    ///
    /// This method may be safely called on any thread, but refer to
    /// [`QueuedEvents::raise`] for restrictions on the context in which
    /// it should be called.
    pub fn perform_action<H: ActionHandler + ?Sized>(
        &mut self,
        action_handler: &mut H,
        virtual_view_id: jint,
        action: &PlatformAction,
    ) -> Option<QueuedEvents> {
        match action.0 {
            PlatformActionInner::Simple { action } => {
                self.perform_simple_action(action_handler, virtual_view_id, action)
            }
            PlatformActionInner::SetTextSelection { anchor, focus } => {
                self.set_text_selection(action_handler, virtual_view_id, anchor, focus)
            }
            PlatformActionInner::CollapseTextSelection => {
                self.collapse_text_selection(action_handler, virtual_view_id)
            }
            PlatformActionInner::SetProgress { value } => {
                let tree = self.state.get_full_tree()?;
                let state = tree.state();
                let target = if virtual_view_id == HOST_VIEW_ID {
                    state.root_id()
                } else {
                    self.node_id_map.get_accesskit_id(virtual_view_id)?
                };
                let node = state.node_by_id(target)?;
                if node.is_disabled() || !node.supports_action(Action::SetValue, &filter)
                    || node.numeric_value().is_none() || node.min_numeric_value().is_none()
                    || node.max_numeric_value().is_none() { return None; }
                let (target_node, target_tree) = state.locate_node(target)?;
                if self.accessibility_focus == Some(virtual_view_id) {
                    self.requested_range_value = RequestedRangeValue::new(&node, virtual_view_id,
                        |_, _| value as f64);
                }
                action_handler.do_action(ActionRequest {
                    action: Action::SetValue, target_tree, target_node,
                    data: Some(ActionData::NumericValue(value as f64)),
                });
                Some(QueuedEvents(Vec::new()))
            }
            PlatformActionInner::TraverseText {
                granularity,
                forward,
                extend_selection,
            } => self.traverse_text(
                action_handler,
                virtual_view_id,
                granularity,
                forward,
                extend_selection,
            ),
        }
    }

    fn virtual_view_at_point<H: ActivationHandler + ?Sized>(
        &mut self,
        activation_handler: &mut H,
        x: jfloat,
        y: jfloat,
    ) -> Option<jint> {
        let tree = self.state.get_or_init_tree(activation_handler);
        let tree_state = tree.state();
        let root = tree_state.root();
        let point = Point::new(x.into(), y.into());
        let point = root.transform().inverse() * point;
        let node = root.node_at_point(point, &filter)?;
        Some(self.node_id_map.get_or_create_java_id(&node))
    }

    /// Handle the provided hover event.
    ///
    /// The `action`, `x`, and `y` parameters must be retrieved from
    /// the corresponding properties on an Android motion event. These
    /// parameters are passed individually so you can use either a Java
    /// or NDK event.
    ///
    /// If a [`QueuedEvents`] instance is returned, the caller must call
    /// [`QueuedEvents::raise`] on it, and if using Java, the event handler
    /// must return `true`. Otherwise, if using Java, the event handler
    /// must either handle the event some other way or return `false`.
    ///
    /// This method may be safely called on any thread, but refer to
    /// [`QueuedEvents::raise`] for restrictions on the context in which
    /// it should be called.
    pub fn on_hover_event<H: ActivationHandler + ?Sized>(
        &mut self,
        activation_handler: &mut H,
        action: jint,
        x: jfloat,
        y: jfloat,
    ) -> Option<QueuedEvents> {
        let mut events = Vec::new();
        match action {
            MOTION_ACTION_HOVER_ENTER | MOTION_ACTION_HOVER_MOVE => {
                let new_id = self.virtual_view_at_point(activation_handler, x, y);
                if self.hover_target != new_id {
                    if let Some(virtual_view_id) = new_id {
                        events.push(QueuedEvent::Simple {
                            virtual_view_id,
                            event_type: EVENT_VIEW_HOVER_ENTER,
                        });
                    }
                    if let Some(virtual_view_id) = self.hover_target {
                        events.push(QueuedEvent::Simple {
                            virtual_view_id,
                            event_type: EVENT_VIEW_HOVER_EXIT,
                        });
                    }
                    self.hover_target = new_id;
                }
            }
            MOTION_ACTION_HOVER_EXIT => {
                if let Some(virtual_view_id) = self.hover_target.take() {
                    events.push(QueuedEvent::Simple {
                        virtual_view_id,
                        event_type: EVENT_VIEW_HOVER_EXIT,
                    });
                }
            }
            _ => return None,
        }
        Some(QueuedEvents(events))
    }
}

#[cfg(test)]
mod focus_replacement_tests {
    use super::*;

    fn button(author: &str) -> NodeData {
        let mut node = NodeData::new(Role::Button);
        node.set_author_id(author);
        node.set_label("Transport");
        node.add_action(Action::Focus);
        node.add_action(Action::Click);
        node
    }

    fn replacement_to(focused: bool, duplicate: bool, author: &str, successor: &str) -> Option<jint> {
        let mut root = NodeData::new(Role::Window);
        root.set_children(if duplicate { vec![LocalNodeId(1), LocalNodeId(3)] } else { vec![LocalNodeId(1)] });
        let mut nodes = vec![(LocalNodeId(0), root), (LocalNodeId(1), button(author))];
        if duplicate { nodes.push((LocalNodeId(3), button(author))); }
        let mut tree = Tree::new(TreeUpdate { nodes, tree: Some(TreeData::new(LocalNodeId(0))),
            tree_id: TreeId::ROOT, focus: LocalNodeId(0) }, true);
        let mut ids = NodeIdMap::default();
        let old = ids.get_or_create_java_id(&tree.state().root().children().next().unwrap());
        let mut new_root = NodeData::new(Role::Window);
        new_root.set_children(if duplicate { vec![LocalNodeId(2), LocalNodeId(3)] } else { vec![LocalNodeId(2)] });
        let update = TreeUpdate { nodes: vec![(LocalNodeId(0), new_root), (LocalNodeId(2), button(successor))],
            tree: None, tree_id: TreeId::ROOT, focus: LocalNodeId(0) };
        let mut events = Vec::new();
        update_tree(&mut events, &mut ids, focused.then_some(old), &mut None, &mut tree, update)
    }

    #[test]
    fn focused_opted_in_control_transfers_only_to_unique_replacement() {
        assert!(replacement_to(true, false, "focus-preserve:transport", "focus-preserve:transport").is_some());
        assert!(replacement_to(false, false, "focus-preserve:transport", "focus-preserve:transport").is_none());
        assert!(replacement_to(true, true, "focus-preserve:transport", "focus-preserve:transport").is_none());
        assert!(replacement_to(true, false, "ordinary-author-id", "ordinary-author-id").is_none());
        assert!(replacement_to(true, false, "focus-preserve:transport", "focus-successor:transport").is_some());
        assert!(replacement_to(true, true, "focus-preserve:transport", "focus-successor:transport").is_none());
        assert!(replacement_to(true, false, "focus-successor:transport", "focus-preserve:transport").is_none());
        assert!(replacement_to(true, false, "focus-preserve:transport", "focus-successor:other").is_none());
    }

    #[test]
    fn focused_chapter_range_announces_the_requested_value_once() {
        let slider_id = LocalNodeId(1);
        let slider = |value| {
            let mut node = NodeData::new(Role::Slider);
            node.set_author_id("focus-preserve:range-on-action:chapter-timeline");
            node.set_min_numeric_value(1.);
            node.set_max_numeric_value(13.);
            node.set_numeric_value_step(1.);
            node.set_numeric_value(value);
            node
        };
        let mut root = NodeData::new(Role::Window);
        root.set_children(vec![slider_id]);
        let mut tree = Tree::new(TreeUpdate {
            nodes: vec![(LocalNodeId(0), root), (slider_id, slider(3.))],
            tree: Some(TreeData::new(LocalNodeId(0))),
            tree_id: TreeId::ROOT,
            focus: LocalNodeId(0),
        }, true);
        let mut ids = NodeIdMap::default();
        let id = ids.get_or_create_java_id(&tree.state().root().children().next().unwrap());
        let mut request = None;
        for (value, user_requested) in [(4., false), (5., true), (6., false)] {
            if user_requested {
                let node = tree.state().root().children().next().unwrap();
                request = RequestedRangeValue::new(&node, id, |current, step| current + step);
            }
            let mut events = Vec::new();
            update_tree(&mut events, &mut ids, Some(id), &mut request, &mut tree, TreeUpdate {
                nodes: vec![(slider_id, slider(value))],
                tree: None,
                tree_id: TreeId::ROOT,
                focus: LocalNodeId(0),
            });
            assert_eq!(events.iter().any(|event| matches!(event, QueuedEvent::RangeValueChanged {
                event_type: EVENT_VIEW_SELECTED, current, ..
            } if *current == value)), user_requested);
            assert!(events.iter().any(|event| matches!(event, QueuedEvent::WindowContentChanged { .. })));
            assert!(request.is_none());
        }
        assert_eq!(tree.state().root().children().next().unwrap().numeric_value(), Some(6.));
    }
}
