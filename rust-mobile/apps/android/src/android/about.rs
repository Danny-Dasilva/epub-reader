//! About: the version and its updates, library backup, diagnostics and licenses.
use super::*;
use crate::reader_theme::Palette;

fn heading(label: &'static str, palette: Palette) -> gpui::Div {
    div().px_5().pt_3().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(palette.text)).child(label)
}

impl Reader {
    pub(super) fn open_about(&mut self, cx: &mut Context<Self>) {
        if !self.compact_tools_open { self.toggle_settings(cx); }
        self.select_settings_section(SettingsSection::About, cx);
    }

    /// One line of text with what it does below it. The whole line is the button.
    fn about_row(&self, id: &'static str, label: &'static str, detail: impl Into<gpui::SharedString>, palette: Palette,
        cx: &Context<Self>, run: fn(&mut Self, &mut Context<Self>)) -> gpui::Stateful<gpui::Div> {
        let detail = detail.into();
        let reader = cx.weak_entity();
        let generation = self.sleep_display_generation;
        div().id(id).px_5().py_2().min_h(px(56.)).text_sm().flex().flex_col().justify_center()
            .role(gpui::Role::Button).focusable().aria_label(format!("{label}. {detail}"))
            .tab_index(0).focus_visible(|style| style.border_2().border_color(rgb(palette.text)))
            .reveal_on_keyboard_focus(&self.settings_scroll)
            .child(div().text_color(rgb(palette.accent)).child(label))
            .child(div().text_xs().text_color(rgb(palette.muted)).child(detail))
            .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                let _ = reader.update(cx, |this, cx| {
                    if this.compact_tools_open && this.sleep_display_generation == generation { run(this, cx); }
                });
            })
    }

    pub(super) fn about_panel(&self, palette: Palette, cx: &Context<Self>) -> gpui::Div {
        let settings_keyboard = self.leokani_consent.is_none();
        let settings_control = |control: gpui::Stateful<gpui::Div>| control.tab_index(0)
            .focus_visible(|style| style.border_2().border_color(rgb(palette.text)))
            .reveal_on_keyboard_focus(&self.settings_scroll);
        div()
            // Updates
                        .when_some(self.app_update.clone(), |panel, update| {
                            let status = if update.local_build() { "Local build. Releases do not replace it.".to_string() } else { update.status() };
                            let generation = self.sleep_display_generation;
                            panel.child(heading("Narrator", palette))
                                .child(div().px_5().min_h(px(48.)).text_sm().flex().items_center().justify_between().gap_3()
                                    .child(div().id("app-version").flex_1().min_w_0().role(gpui::Role::Label)
                                        .aria_label(format!("Version {}. {status}", update.version))
                                        .child(format!("Version {}", update.version))
                                        .child(div().text_xs().text_color(rgb(palette.muted)).child(status)))
                                    .when_some(update.action().filter(|_| !update.local_build()), |row, action| {
                                        let reader = cx.weak_entity();
                                        row.child(div().id("app-update-action").flex_shrink_0().min_h(px(44.)).px_3().flex().items_center()
                                            .rounded_md().bg(rgb(palette.background)).role(gpui::Role::Button).focusable()
                                            .aria_label(action.clone()).child(action)
                                            .when(settings_keyboard, settings_control)
                                            .on_click(cx.listener(|this, _, _, cx| this.act_on_app_update(cx)))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation { this.act_on_app_update(cx); }
                                                });
                                            }))
                                    }))
                                .when(!update.local_build() && update.automatic && update.needs_permission, |panel| {
                                    let reader = cx.weak_entity();
                                    panel.child(div().px_5().min_h(px(48.)).text_sm().flex().items_center().justify_between().gap_3()
                                        .child(div().flex_1().min_w_0().text_xs().text_color(rgb(palette.muted))
                                            .child("Android needs your permission, once, for Narrator to install its own updates."))
                                        .child(div().id("allow-app-updates").flex_shrink_0().min_h(px(44.)).px_3().flex().items_center()
                                            .rounded_md().bg(rgb(palette.background)).role(gpui::Role::Button).focusable()
                                            .aria_label("Allow Narrator to install its updates").child("Allow")
                                            .when(settings_keyboard, settings_control)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.app_update_changed(crate::reading_settings::allow_app_updates(), cx);
                                            }))
                                            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                                let _ = reader.update(cx, |this, cx| {
                                                    if this.compact_tools_open && this.sleep_display_generation == generation {
                                                        this.app_update_changed(crate::reading_settings::allow_app_updates(), cx);
                                                    }
                                                });
                                            })))
                                })
                                .when(!update.local_build(), |panel| {
                                    let reader = cx.weak_entity();
                                    panel.child(div().id("automatic-app-updates").px_5().min_h(px(48.)).text_sm()
                                        .role(gpui::Role::Switch).focusable().aria_label("Update automatically")
                                        .when(settings_keyboard, settings_control)
                                        .aria_toggled(if update.automatic { gpui::accesskit::Toggled::True } else { gpui::accesskit::Toggled::False })
                                        .flex().flex_row().items_center().justify_between().gap_3()
                                        .child(div().flex_1().min_w_0().child("Update automatically"))
                                        .child(settings_switch(update.automatic, palette))
                                        .on_click(cx.listener(|this, _, _, cx| this.toggle_automatic_app_updates(cx)))
                                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                                            let _ = reader.update(cx, |this, cx| {
                                                if this.compact_tools_open && this.sleep_display_generation == generation { this.toggle_automatic_app_updates(cx); }
                                            });
                                        }))
                                })
                        })
            .child(heading("Your library", palette))
            .child(self.about_row("back-up-library", if self.backing_up { "Backing up…" } else { "Back up" },
                self.backup_status.clone().unwrap_or_else(|| "Saves your books, reading positions and settings in one file.".into()),
                palette, cx, Self::back_up_library))
            .when(self.book.is_none(), |panel| panel.child(self.about_row("restore-library", "Restore a backup",
                "Adds the books and positions from a backup. Nothing is removed.", palette, cx, Self::import_backup)))
            .child(heading("Help", palette))
            .child(self.about_row("share-diagnostics", "Share diagnostics",
                "Recent errors and device details. No book titles or text.", palette, cx, |this, cx| {
                    if let Err(error) = crate::diagnostics::share() {
                        this.status = format!("Could not share diagnostics: {error}");
                        cx.notify();
                    }
                }))
            .child(self.about_row("open-notices", "Open source licenses",
                "The software, voices and fonts in Narrator.", palette, cx,
                |this, cx| { this.open_notice = None; this.select_settings_section(SettingsSection::Notices, cx); }))
    }

    pub(super) fn notices_panel(&self, palette: Palette, cx: &Context<Self>) -> gpui::Div {
        div().child(heading("Open source licenses", palette))
            .children(crate::notices::NOTICES.iter().enumerate().map(|(index, notice)| {
                let open = self.open_notice == Some(index);
                let reader = cx.weak_entity();
                let toggle = move |this: &mut Self, cx: &mut Context<Self>| {
                    this.open_notice = (this.open_notice != Some(index)).then_some(index);
                    cx.notify();
                };
                div()
                    .child(div().id(("notice", index)).px_5().py_2().min_h(px(48.)).text_sm().flex().items_center().justify_between().gap_3()
                        .role(gpui::Role::Button).focusable().aria_label(format!("{}. {}", notice.name, notice.license)).aria_expanded(open)
                        .child(div().flex_shrink_0().child(notice.name))
                        .child(div().min_w_0().text_xs().text_right().text_color(rgb(palette.muted)).child(notice.license))
                        .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)))
                        .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                            let _ = reader.update(cx, |this, cx| toggle(this, cx));
                        }))
                    .when(open, |view| view.child(div().px_5().pb_3().text_xs().text_color(rgb(palette.muted)).flex().flex_col().gap_2()
                        .children(notice.texts.iter().flat_map(|text| crate::notices::paragraphs(text)))))
            }))
    }

    fn back_up_library(&mut self, cx: &mut Context<Self>) {
        if self.backing_up || self.loading || self.removing { return; }
        let _ = self.persist_progress(cx);
        self.backing_up = true;
        self.backup_status = Some("Choose where to keep it. This can take a moment for many books.".into());
        let library = self.library.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { crate::library_backup::save(&library) }).await;
            let _ = this.update(cx, |this, cx| {
                this.backing_up = false;
                this.backup_status = match result {
                    Ok(report) => report.map(|report| report.message()),
                    Err(error) => {
                        log::warn!("Backup failed: {error}");
                        Some(if reader_library::Problem::of(&error) == reader_library::Problem::StorageFull {
                            "There was not enough space for the backup.".into()
                        } else { "The backup could not be saved. Try another place.".into() })
                    }
                };
                cx.notify();
            });
        }).detach();
    }

    /// A restored backup changed the saved settings.
    pub(super) fn reload_settings(&mut self, cx: &mut Context<Self>) {
        self.reading_text_size = crate::reading_settings::text_size();
        self.reading_theme = crate::reading_settings::theme();
        self.theme_follows_system = crate::reading_settings::theme_follows_system();
        self.follow_enabled = crate::reading_settings::follow_reading();
        self.follow_reading = self.follow_enabled;
        self.follow_position = crate::reading_settings::follow_position();
        self.background_playback = crate::reading_settings::background_playback();
        self.precise_word_timing = crate::reading_settings::precise_word_timing();
        self.generation_speed = crate::reading_settings::generation_speed();
        self.voice = audio::voice_preference();
        self.playback_speed = audio::playback_speed();
        self.playback_sample_speed.store(self.playback_speed, Ordering::Release);
        audio::invalidate_sentence_cache();
        self.list_state.remeasure();
        self.invalidate_library_layout();
        cx.notify();
    }
}
