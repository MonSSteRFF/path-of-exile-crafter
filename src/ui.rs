#[path = "item_ui.rs"]
mod item_ui;
#[path = "layout_ui.rs"]
mod layout_ui;
pub(super) fn app_icon() -> IconData {
    IconData {
        rgba: include_bytes!("../assets/pc.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}
fn elapsed(duration: Duration) -> String {
    let s = duration.as_secs();
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
use super::*;

type Text = &'static str;

fn tr(en: bool, ru: Text, us: Text) -> Text {
    if en { us } else { ru }
}

pub(super) fn configure(ctx: &Context) {
    for theme in [Theme::Dark, Theme::Light] {
        let dark = theme == Theme::Dark;
        let rgb = Color32::from_rgb;
        let color = |a: [u8; 3], b: [u8; 3]| {
            let [r, g, b] = if dark { a } else { b };
            rgb(r, g, b)
        };
        let canvas = color([20, 22, 24], [235, 239, 238]);
        let surface = color([29, 32, 35], [250, 251, 249]);
        let field = color([17, 19, 21], [228, 233, 232]);
        let control = color([43, 48, 51], [223, 229, 228]);
        let border = color([61, 67, 70], [192, 204, 204]);
        let hover = color([50, 64, 71], [205, 217, 216]);
        let accent = color([123, 221, 193], [15, 103, 85]);
        let selected = color([32, 68, 61], [206, 232, 223]);
        let ink = color([229, 237, 239], [28, 42, 46]);

        let mut visuals = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = canvas;
        visuals.window_fill = surface;
        visuals.faint_bg_color = surface;
        visuals.extreme_bg_color = field;
        visuals.selection = style::Selection {
            bg_fill: selected,
            stroke: Stroke::new(1.0_f32, accent),
        };
        visuals.hyperlink_color = accent;
        visuals.warn_fg_color = color([238, 191, 111], [135, 80, 16]);
        visuals.error_fg_color = color([246, 147, 133], [162, 46, 37]);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, ink);
        visuals.widgets.noninteractive.weak_bg_fill = canvas;
        for (widget, fill, line) in [
            (&mut visuals.widgets.inactive, control, border),
            (&mut visuals.widgets.hovered, hover, accent),
            (&mut visuals.widgets.active, selected, accent),
            (&mut visuals.widgets.open, selected, accent),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0_f32, line);
            widget.fg_stroke = Stroke::new(1.0_f32, ink);
            widget.corner_radius = 6.into();
            widget.expansion = 0.0;
        }
        let mut style = Style {
            visuals,
            ..Default::default()
        };
        style.spacing.item_spacing = vec2(4.0, 4.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
        style.spacing.interact_size.y = 24.0;
        style.animation_time = 0.12;
        style.spacing.scroll = style::ScrollStyle::solid();
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(17.0));
        ctx.set_style_of(theme, style);
    }
}

fn card(ui: &Ui) -> Frame {
    Frame::new()
        .inner_margin(8)
        .corner_radius(6)
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
}

fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    let color = if ui.visuals().dark_mode {
        Color32::from_rgb(180, 191, 194)
    } else {
        Color32::from_rgb(76, 91, 94)
    };
    ui.label(RichText::new(text).color(color))
}

fn primary(ui: &Ui, text: impl Into<String>) -> Button<'static> {
    Button::new(RichText::new(text).color(ui.visuals().panel_fill))
        .fill(ui.visuals().selection.stroke.color)
        .min_size(vec2(112.0, 28.0))
}

impl App {
    pub(super) fn draw(
        &mut self,
        ctx: &Context,
        status: &Status,
        running: bool,
        paused: bool,
        start: &mut bool,
        stop: &mut bool,
    ) {
        ctx.set_theme(if self.cfg.light {
            Theme::Light
        } else {
            Theme::Dark
        });
        TopBottomPanel::top("toolbar")
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.faint_bg_color)
                    .inner_margin(8),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(!running, |ui| self.toolbar(ui));
            });
        TopBottomPanel::bottom("execution")
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.faint_bg_color)
                    .inner_margin(Margin::same(8)),
            )
            .show(ctx, |ui| {
                if paused && let Some(plan) = &self.last_plan {
                    ui.small(format!(
                        "{} «{}». {}",
                        tr(self.cfg.en, "На паузе", "Paused"),
                        plan.name,
                        tr(
                            self.cfg.en,
                            "Изменения разметки и фильтров применятся к следующему запуску.",
                            "Layout and filter changes apply to the next run."
                        )
                    ));
                }
                self.execution(ui, status, running, paused, start, stop)
            });
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(8),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(self.page == Page::Crafter || (!running), |ui| {
                    ScrollArea::vertical()
                        .id_salt(("workspace", self.page))
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.page {
                            Page::Crafter => self.crafter(ui, status, stop),
                            Page::Filters => self.filters(ui),
                            Page::Layout => self.positions(ui),
                            Page::Settings => self.settings(ui),
                        });
                });
            });
    }

    fn exchange_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .button(tr(self.cfg.en, "Импорт .md", "Import .md"))
                .clicked()
            {
                self.import_md();
            }
            if ui
                .button(tr(self.cfg.en, "Экспорт .md", "Export .md"))
                .clicked()
            {
                self.export_md();
            }
            if ui
                .button(tr(self.cfg.en, "Копировать .md", "Copy .md"))
                .clicked()
            {
                let plan = &self.cfg.plans[self.cfg.current];
                ui.ctx().copy_text(presets::markdown(plan));
                self.message = tr(
                    self.cfg.en,
                    "Пресет скопирован в Markdown",
                    "Preset copied as Markdown",
                )
                .into();
            }
        });
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        let previous = self.cfg.current;
        let compact = ui.available_width() < 665.;
        ui.horizontal_wrapped(|ui| {
            let name = |plan: &Plan| {
                if plan.name.trim().is_empty() {
                    t("Без имени", "Untitled").to_owned()
                } else {
                    plan.name.clone()
                }
            };
            let current_name = name(&self.cfg.plans[self.cfg.current]);
            ComboBox::from_id_salt("preset")
                .width(
                    (ui.max_rect().width() - if compact { 235. } else { 590. }).clamp(64.0, 240.0),
                )
                .height(230.0)
                .truncate()
                .selected_text(&current_name)
                .show_ui(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                    for (i, plan) in self.cfg.plans.iter().enumerate() {
                        let label = name(plan);
                        ui.selectable_value(&mut self.cfg.current, i, &label)
                            .on_hover_text(label);
                    }
                })
                .response
                .on_hover_text(current_name);
            let new_label = if ui.max_rect().width() < 370.0 {
                "+"
            } else {
                t("+ Новый", "+ New")
            };
            if ui
                .button(new_label)
                .on_hover_text(t("Создать пресет", "Create preset"))
                .clicked()
            {
                self.cfg.plans.push(Plan {
                    name: t("Новый пресет", "New preset").into(),
                    ..Plan::default()
                });
                self.cfg.current = self.cfg.plans.len() - 1;
                self.page = Page::Filters;
            }
            if ui.button(t("Сохранить", "Save")).clicked() {
                self.save();
            }
            if !compact {
                self.exchange_buttons(ui);
            }
            ui.menu_button(t("Ещё", "More"), |ui| {
                ui.label(t("Имя пресета", "Preset name"));
                ui.add(
                    TextEdit::singleline(&mut self.cfg.plans[self.cfg.current].name)
                        .desired_width(160.0),
                );
                ui.separator();
                if compact {
                    self.exchange_buttons(ui);
                    ui.separator();
                }
                if ui.button(t("Удалить пресет…", "Delete preset…")).clicked() {
                    self.delete_preset = true;
                    self.capture = None;
                    ui.close_menu();
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_sized(
                        [32.0, 28.0],
                        Button::new(RichText::new("⚙").size(19.0))
                            .selected(self.page == Page::Settings),
                    )
                    .on_hover_text(t("Настройки", "Settings"))
                    .clicked()
                {
                    self.page = Page::Settings;
                    self.capture = None;
                    self.delete_preset = false;
                }
            });
        });
        if previous != self.cfg.current {
            self.editing_area = None;

            self.capture = None;
            self.delete_preset = false;
            self.search = Default::default();
        }
        if self.delete_preset {
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Удалить этот пресет?", "Delete this preset?"));
                if ui.button(t("Удалить", "Delete")).clicked() {
                    self.cfg.plans.remove(self.cfg.current);
                    if self.cfg.plans.is_empty() {
                        self.cfg.plans.push(Plan::default());
                    }
                    self.cfg.current = self.cfg.current.min(self.cfg.plans.len() - 1);
                    self.search = Default::default();
                    self.delete_preset = false;
                }
                if ui.button(t("Отмена", "Cancel")).clicked() {
                    self.delete_preset = false;
                }
            });
        }
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
            for (page, label) in [
                (Page::Crafter, t("Крафтер", "Crafter")),
                (Page::Filters, t("Фильтры", "Filters")),
                (Page::Layout, t("Разметка", "Layout")),
            ] {
                if ui
                    .add_sized(
                        [width, 28.0],
                        Button::new(label)
                            .selected(self.page == page)
                            .corner_radius(6),
                    )
                    .clicked()
                {
                    self.page = page;
                    self.capture = None;
                    self.delete_preset = false;
                }
            }
        });
    }

    fn filters(&mut self, ui: &mut Ui) {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        let plan = &mut self.cfg.plans[self.cfg.current];
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if item_ui::picker(ui, &self.db, plan, en) {
                    self.search = Default::default();
                }
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(&mut plan.size[0]).range(1..=2));
                    ui.label("×");
                    ui.add(DragValue::new(&mut plan.size[1]).range(1..=4));
                    footprint_preview(ui, plan.size, en);
                });
            });
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Тип крафта", "Craft type"));
                ComboBox::from_id_salt("craft_type")
                    .selected_text("Alt + Aug")
                    .show_ui(ui, |ui| {
                        let _ = ui.selectable_label(true, "Alt + Aug");
                    });
                ui.checkbox(&mut plan.aug, "+Aug");
                ui.checkbox(&mut plan.annul,"+Anul").on_hover_text(t(
                    "После Alteration с одним нужным и одним лишним модом применить Orb of Annulment. Есть риск потерять нужный мод. Назначьте сферу в разметке.",
                    "After an Alteration rolls one wanted and one unwanted modifier, try an Orb of Annulment. It can remove the wanted modifier. Assign the orb in Layout."
                ));
            });
        });
        let base = &self.db[&plan.base];
        let invalid: Vec<_> = plan
            .filters
            .keys()
            .filter(|key| !base.mods.get(*key).is_some_and(|m| plan.allows_mod(m)))
            .cloned()
            .collect();
        for key in invalid {
            plan.filters.remove(&key);
        }
        ui.add_space(4.0);
        ui.columns(2, |columns| {
            for (side, column) in columns.iter_mut().enumerate() {
                affix_panel(column, plan, base, side, &mut self.search[side], en);
            }
        });
        if let Some(reason) = plan.slot_error(base, en) {
            ui.colored_label(ui.visuals().warn_fg_color, reason);
        }
        if !plan.aug
            && (0..2).all(|side| plan.filters.keys().any(|key| base.mods[key].side == side))
        {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t(
                    "Без Augmentation может потребоваться больше Alteration.",
                    "Without Augmentation, more Alteration may be needed.",
                ),
            );
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong(t("Интерфейс", "Interface"));
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Язык", "Language"));
                ComboBox::from_id_salt("language")
                    .selected_text(if self.cfg.en {
                        "English"
                    } else {
                        "Русский"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.cfg.en, false, "Русский");
                        ui.selectable_value(&mut self.cfg.en, true, "English");
                    });
            });
            let mut dark = !self.cfg.light;
            if ui
                .checkbox(&mut dark, t("Тёмная тема", "Dark theme"))
                .changed()
            {
                self.cfg.light = !dark;
            }
            if ui
                .checkbox(
                    &mut self.cfg.topmost,
                    t("Поверх других окон", "Always on top"),
                )
                .changed()
            {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::WindowLevel(if self.cfg.topmost {
                        WindowLevel::AlwaysOnTop
                    } else {
                        WindowLevel::Normal
                    }));
            }
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_enabled_ui(self.worker.is_none(), |ui| {
                let timing = |ui: &mut Ui, cfg: &mut Config| {
                    ui.strong(t("Курсор и задержки", "Cursor and delays"));
                    timing_settings(ui, cfg, en);
                };
                if ui.available_width() >= 620. {
                    ui.columns(2, |cols| {
                        timing(&mut cols[0], &mut self.cfg);
                        visibility_settings(
                            &mut cols[1],
                            &mut self.cfg.visibility,
                            en,
                            &mut self.sample,
                        );
                    });
                } else {
                    timing(ui, &mut self.cfg);
                    ui.separator();
                    visibility_settings(ui, &mut self.cfg.visibility, en, &mut self.sample);
                }
            });
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong(t("Горячие клавиши", "Hotkeys"));
            eframe::egui::Grid::new("hotkeys")
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for (i,label) in [t("Старт / продолжить","Start / resume"),t("Стоп","Stop"),t("Сквозные клики","Click through")].into_iter().enumerate(){
                        ui.label(label);
                        let active=self.binding==Some(i);
                        let text=if active {t("Нажмите клавиши…","Press keys…").to_owned()}else{self.cfg.bindings[i].label()};
                        if ui.add_enabled(self.keyboard.is_ok(),Button::new(text)).clicked(){
                            self.binding=if active {None}else{Some(i)};
                            self.binding_conflict=false;
                        }
                        ui.end_row();
                    }
                });
            if let Err(e)=&self.keyboard {ui.label(e);}
            if self.binding.is_some() && self.binding_conflict {
                ui.label(t("Сочетание занято. Нажмите другое или Esc.","Already assigned. Press another shortcut or Esc."));
            }
            muted(ui,t("Нажмите кнопку и введите сочетание с Ctrl, Alt или Shift либо одну клавишу. Esc отменяет запись.","Click a button and press a key, optionally with Ctrl, Alt or Shift. Esc cancels."));
        });
    }

    pub(super) fn start_blocker(&self) -> Option<Text> {
        if self.paused.is_some() {
            return None;
        }
        let plan = &self.cfg.plans[self.cfg.current];
        if let Some(reason) = plan.slot_error(&self.db[&plan.base], self.cfg.en) {
            Some(reason)
        } else if plan.overlapping_cards() {
            Some(tr(
                self.cfg.en,
                "Области пересекаются. Разделите клетки карточек",
                "Cards overlap. Select distinct slots",
            ))
        } else if plan.annul
            && !plan.currency_tabs.values().any(|tab| {
                tab.items.iter().any(|&id| {
                    plan.kind(id) == 9
                        && (plan.area(id).enabled || !plan.positions(id, false).is_empty())
                })
            })
        {
            Some(tr(
                self.cfg.en,
                "Назначьте Orb of Annulment в разметке для +Anul",
                "Assign Orb of Annulment in Layout for +Anul",
            ))
        } else if !plan.layout_ready() {
            Some(tr(
                self.cfg.en,
                "Завершите разметку и выберите доступные клетки",
                "Complete the layout and select usable slots",
            ))
        } else if plan.validate(&self.db[&plan.base]).is_err() {
            Some(tr(
                self.cfg.en,
                "Проверьте выбранные свойства и тиры",
                "Check selected modifiers and tiers",
            ))
        } else {
            None
        }
    }

    fn execution(
        &self,
        ui: &mut Ui,
        s: &Status,
        running: bool,
        paused: bool,
        start: &mut bool,
        stop: &mut bool,
    ) {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        let visuals = ui.visuals();
        let (state, tone) = if running && self.reset {
            (t("Остановка…", "Stopping…"), visuals.warn_fg_color)
        } else if running {
            (t("В работе", "Running"), visuals.selection.stroke.color)
        } else if paused {
            (t("Пауза", "Paused"), visuals.warn_fg_color)
        } else if self.finished {
            (t("Завершено", "Complete"), visuals.selection.stroke.color)
        } else if self.stopped && self.failed {
            (
                t("Ошибка · остановлено", "Error · stopped"),
                visuals.error_fg_color,
            )
        } else if self.stopped {
            (t("Остановлено", "Stopped"), visuals.text_color())
        } else {
            (t("Ожидание", "Idle"), visuals.text_color())
        };
        let detail = if running && !self.reset {
            if s.text.is_empty() {
                t("Ожидание окна игры", "Waiting for game").into()
            } else if en {
                phase_en(&s.text)
            } else {
                s.text.clone()
            }
        } else {
            self.message.clone()
        };
        let blocker = self.start_blocker();
        ui.horizontal(|ui| {
            let action = if paused {
                t("Продолжить", "Resume")
            } else {
                t("Старт", "Start")
            };
            if ui
                .add_enabled(
                    !running && blocker.is_none(),
                    primary(ui, format!("{action}  {}", self.cfg.bindings[0].label())),
                )
                .on_disabled_hover_text(blocker.unwrap_or(""))
                .clicked()
            {
                *start = true;
            }
            let red = if ui.visuals().dark_mode {
                Color32::from_rgb(179, 49, 45)
            } else {
                Color32::from_rgb(166, 36, 35)
            };
            let stop_button = Button::new(
                RichText::new(format!(
                    "{}  {}",
                    t("Стоп", "Stop"),
                    self.cfg.bindings[1].label()
                ))
                .color(Color32::WHITE),
            )
            .fill(red)
            .min_size(vec2(96.0, 28.0));
            if ui.add_enabled(self.can_stop(), stop_button).clicked() {
                *stop = true;
            }
            let status = if detail.is_empty() {
                state.to_owned()
            } else {
                format!("{state} · {detail}")
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let game = input::game_bounds()
                    .map(|[(x, y), (r, b)]| format!("Path of Exile   {} × {}", r - x, b - y))
                    .unwrap_or_else(|| t("Игра не найдена", "Game not found").into());
                ui.vertical(|ui| {
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        ui.add(Label::new(RichText::new(&status).color(tone)).truncate())
                            .on_hover_text(status);
                        ui.add(Label::new(RichText::new(game).small().weak()).truncate());
                    });
                });
            });
        });
    }

    fn crafter(&mut self, ui: &mut Ui, status: &Status, stop: &mut bool) {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        let plan = self
            .last_plan
            .as_ref()
            .unwrap_or(&self.cfg.plans[self.cfg.current]);
        let base = &self.db[&plan.base];
        let (totals, cps, cpm) = log::activity();
        if self.paused.as_ref().is_some_and(|job| job.output_full) {
            ui.colored_label(ui.visuals().warn_fg_color, t(
                "Предмет остался в инвентаре. Освободите место во вкладке результатов, проверьте привязку вкладки и нажмите «Продолжить».",
                "The item is still in your inventory. Free space in a results tab, check its binding and press Resume.",
            ));
        }
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.heading(t("Прогресс", "Progress"));
                ui.monospace(format!("{} / {}", status.done, status.total));
                muted(
                    ui,
                    format!("{} {}", t("Пропущено", "Skipped"), status.skipped),
                );
            });
            let ratio = if self.finished {
                1.0
            } else {
                status.done as f32 / status.total.max(1) as f32
            };
            let fill = if ratio > 0.0 {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().extreme_bg_color
            };
            ui.add(
                ProgressBar::new(ratio)
                    .fill(fill)
                    .desired_height(8.0)
                    .desired_width(ui.available_width()),
            );
        });
        if self.paused.is_some()
            && ui
                .button(t("Завершить прерванный запуск", "End paused run"))
                .clicked()
        {
            *stop = true;
        }
        if self.last_plan.is_some() && self.worker.is_none() && self.paused.is_none() {
            muted(
                ui,
                format!(
                    "{} · {} · {}",
                    t("Последний запуск", "Last run"),
                    plan.name,
                    plan.base
                ),
            );
        }
        ui.columns(2, |columns| {
            for (side, column) in columns.iter_mut().enumerate() {
                card(column).show(column, |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading(match (side, plan.any[side]) {
                        (0, true) => t("Любой из префиксов", "Any of these prefixes"),
                        (0, false) => t("Префикс", "Prefix"),
                        (_, true) => t("Любой из суффиксов", "Any of these suffixes"),
                        (_, false) => t("Суффикс", "Suffix"),
                    });
                    let mut empty = true;
                    for (bound, value) in plan.open_slots[side].iter().enumerate() {
                        if let Some(n) = value {
                            empty = false;
                            ui.colored_label(
                                slot_color(ui),
                                format!("{} · {n}", slot_label(side, bound, en)),
                            )
                            .on_hover_text(slot_hint(en));
                        }
                    }
                    for (key, tier) in &plan.filters {
                        let Some(modifier) = base.mods.get(key).filter(|m| m.side == side) else {
                            continue;
                        };
                        empty = false;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("T{tier}"))
                                    .monospace()
                                    .color(ui.visuals().selection.stroke.color),
                            );
                            ui.add(Label::new(&modifier.name).wrap());
                        });
                    }
                    if empty {
                        muted(ui, t("Без ограничений", "Unrestricted"));
                    }
                });
            }
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading(t("Расход валюты","Currency used")).on_hover_text(t(
                "По кликам применения. При разрыве связи игра могла не обработать последний клик",
                "Based on application clicks. A disconnect can prevent the last click from registering",
            ));
            currency_usage(ui,totals,t("Всего","Total"));
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let count = if ui.available_width() >= 560. { 4 } else { 2 };
            ui.columns(count, |columns| {
                muted(&mut columns[0], t("Клики за запуск", "Run clicks"));
                columns[0].label(
                    RichText::new(totals.clicks.to_string())
                        .monospace()
                        .size(20.),
                );
                muted(&mut columns[1], t("Время крафта", "Craft time"));
                columns[1].label(
                    RichText::new(elapsed(log::active_time()))
                        .monospace()
                        .size(20.),
                );
                for (i, (label, value)) in [("CPS", cps), ("CPM", cpm)].into_iter().enumerate() {
                    let col = &mut columns[(i + 2) % count];
                    if count == 2 {
                        col.add_space(6.);
                    }
                    muted(col, format!("{} {label}", t("Средний", "Average")));
                    col.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{value:.2}")).monospace().size(20.));
                        let r = ui
                            .add_enabled(
                                !self.cfg.turbo,
                                DragValue::new(&mut self.cfg.click_limits[i])
                                    .range(0..=u32::MAX as usize)
                                    .prefix(t("Лимит ", "Cap ")),
                            )
                            .on_hover_text(t("0 снимает ограничение", "0 disables the cap"));
                        if self.cfg.turbo {
                            ui.label("∞")
                                .on_hover_text(t("Без ограничения", "Unlimited"));
                        }
                        if r.changed() {
                            log::set_limits(if self.cfg.turbo {
                                [0, 0]
                            } else {
                                self.cfg.click_limits
                            });
                        }
                    });
                }
            });
        });
        ui.add_enabled_ui(self.worker.is_none(), |ui| {
            card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                speed_row(
                    ui,
                    &mut self.cfg.turbo,
                    &mut self.cfg.motion.turbo_tab_ms,
                    en,
                );
            });
        });
        if !self.last_report.is_empty() {
            card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(
                    if self.failed {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().weak_text_color()
                    },
                    t("Последняя ошибка крафта", "Last crafting error"),
                );
                ui.add(Label::new(&self.last_report).wrap());
                if ui.button(t("Копировать отчёт", "Copy report")).clicked() {
                    ui.ctx().copy_text(self.last_report.clone());
                }
            });
        }
    }
}

fn phase_en(text: &str) -> String {
    let (phase, detail) = text.split_once(" · ").unwrap_or((text, ""));
    let name = match phase {
        "Проверка валюты" => "Checking currency",
        "Проверка баз" => "Scanning bases",
        "Проверка инвентаря" => "Scanning inventory",
        "Трансмутка" => "Transmuting",
        "Проверка трансмутки" => "Checking transmutation",
        "В инвентарь" => "Moving to inventory",
        "Проверка партии" => "Checking inventory batch",
        "В результат" => "Storing result",
        "Крафт" => "Crafting",
        _ => phase,
    };
    if detail.is_empty() {
        name.into()
    } else {
        format!("{name} · {}", detail.replace("найдено ", "found "))
    }
}

fn usage_columns(width: f32, cell: f32, gap: f32) -> usize {
    (((width + gap) / (cell + gap)).floor() as usize).clamp(1, 4)
}

fn currency_usage(ui: &mut Ui, totals: log::Totals, total_label: &str) {
    let entries = [
        ("Orb of Alteration", totals.alteration),
        ("Orb of Augmentation", totals.augmentation),
        ("Orb of Transmutation", totals.transmutation),
        ("Orb of Annulment", totals.annulment),
    ];
    let gap = 14.;
    let spacing = 6.;
    let measure = |text: &str, style: TextStyle| {
        ui.painter()
            .layout_no_wrap(
                text.into(),
                style.resolve(ui.style()),
                ui.visuals().text_color(),
            )
            .size()
            .x
            .ceil()
    };
    // Reserve at least three digits so the columns stay put as counters grow.
    let cell = entries
        .iter()
        .map(|(name, n)| {
            measure(name, TextStyle::Body)
                + spacing
                + measure(&format!("{n:03}"), TextStyle::Monospace)
                + 2.
        })
        .fold(0., f32::max);
    let count = usage_columns(ui.available_width(), cell, gap);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.columns(count, |columns| {
            for (index, (name, n)) in entries.iter().enumerate() {
                columns[index % count].horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing;
                    ui.label(*name);
                    ui.monospace(n.to_string());
                });
            }
        });
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        ui.strong(total_label);
        ui.monospace(entries.iter().map(|(_, n)| n).sum::<usize>().to_string());
    });
}

#[test]
fn currency_columns_fit_complete_equal_cells() {
    for count in 1..=4 {
        let width = count as f32 * 175. + (count - 1) as f32 * 14.;
        assert_eq!(usage_columns(width, 175., 14.), count);
        assert_eq!(
            usage_columns(width - 1., 175., 14.),
            count.saturating_sub(1).max(1)
        );
    }
    assert_eq!(usage_columns(1600., 175., 14.), 4);
    assert_eq!(usage_columns(600., 200., 14.), 2);
}

fn point_controls(
    ui: &mut Ui,
    points: &mut Vec<Point>,
    (id, tab): (usize, bool),
    capture: &mut Option<(usize, bool)>,
    preview: &mut Option<Point>,
    message: &mut String,
    en: bool,
) -> bool {
    let t = |ru, us| tr(en, ru, us);
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let label = if tab {
            if points.is_empty() {
                t("Точка вкладки", "Set tab point")
            } else {
                t("Изменить точку", "Change point")
            }
        } else {
            t("+ Точка", "+ Point")
        };
        if ui
            .button(label)
            .on_hover_text(t(
                "Следующий клик запишет точку. Esc отменяет выбор",
                "Click to record the position. Esc cancels",
            ))
            .clicked()
        {
            *capture = Some((id, tab))
        }
        points.retain(|&pt| {
            let r = ui
                .small_button(format!("{}, {}", pt.0, pt.1))
                .on_hover_text(t(
                    "Нажать в игре без перемещения курсора",
                    "Click in game without moving the cursor",
                ));
            if r.hovered() {
                *preview = Some(pt)
            }
            if r.clicked() {
                *message = input::click_position(pt)
                    .err()
                    .unwrap_or_else(|| t("Клик отправлен", "Click sent").into())
            }
            let delete = ui
                .small_button("×")
                .on_hover_text(t("Удалить точку", "Remove point"))
                .clicked();
            changed |= delete;
            !delete
        });
    });
    changed
}

fn category_name(group: &str, en: bool) -> Text {
    match group {
        "Flask" => tr(en, "Флаконы", "Flasks"),
        "Item" => tr(en, "Предметы", "Items"),
        "Jewel" => tr(en, "Самоцветы", "Jewels"),
        _ => tr(en, "Карты", "Maps"),
    }
}

fn slot_label(side: usize, bound: usize, en: bool) -> Text {
    match (side, bound) {
        (0, 0) => tr(en, "Минимум свободных префиксов", "Minimum open prefixes"),
        (0, 1) => tr(en, "Максимум свободных префиксов", "Maximum open prefixes"),
        (1, 0) => tr(en, "Минимум свободных суффиксов", "Minimum open suffixes"),
        _ => tr(en, "Максимум свободных суффиксов", "Maximum open suffixes"),
    }
}
fn slot_color(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(255, 169, 72)
    } else {
        Color32::from_rgb(167, 71, 0)
    }
}
fn slot_hint(en: bool) -> Text {
    tr(
        en,
        "Обязательное условие даже при «Любой из списка». У Magic с каждой стороны свободно 0 или 1 место.",
        "Required even with Any selected. Magic items have 0 or 1 open slot per side.",
    )
}

fn available_slots(ui: &mut Ui, plan: &mut Plan, side: usize, query: &str, en: bool) -> bool {
    let mut found = false;
    for (bound, slot) in plan.open_slots[side].iter_mut().enumerate() {
        let terms = format!(
            "{} {} {} {} открытых псевдо pseudo free",
            slot_label(side, bound, false),
            slot_label(side, bound, true),
            if bound == 0 {
                "min мин"
            } else {
                "max макс"
            },
            if side == 0 {
                "prefix преф"
            } else {
                "suffix суф"
            }
        )
        .to_lowercase();
        if slot.is_some() || !query.split_whitespace().all(|word| terms.contains(word)) {
            continue;
        }
        found = true;
        let label = RichText::new(slot_label(side, bound, en)).color(slot_color(ui));
        if ui
            .add(SelectableLabel::new(false, label))
            .on_hover_text(slot_hint(en))
            .clicked()
        {
            *slot = Some(if bound == 0 { 1 } else { 0 });
        }
    }
    found
}
fn selected_slots(ui: &mut Ui, plan: &mut Plan, side: usize, en: bool) {
    for (bound, slot) in plan.open_slots[side].iter_mut().enumerate() {
        let Some(mut value) = *slot else { continue };
        let mut keep = true;
        ui.push_id(("open", side, bound), |ui| {
            ui.horizontal_wrapped(|ui| {
                keep = !ui
                    .small_button("×")
                    .on_hover_text(tr(en, "Убрать условие", "Remove requirement"))
                    .clicked();
                ui.colored_label(slot_color(ui), slot_label(side, bound, en))
                    .on_hover_text(slot_hint(en));
                ui.selectable_value(&mut value, 0, "0");
                ui.selectable_value(&mut value, 1, "1");
            })
        });
        *slot = keep.then_some(value);
        ui.separator();
    }
}

fn affix_panel(
    ui: &mut Ui,
    plan: &mut Plan,
    base: &Base,
    side: usize,
    search: &mut String,
    en: bool,
) {
    let t = |ru, us| tr(en, ru, us);
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let title = if side == 0 {
            t("Префиксы", "Prefixes")
        } else {
            t("Суффиксы", "Suffixes")
        };
        ui.heading(format!("{title} ({})",plan.side_weight(base,side)));
        ui.checkbox(&mut plan.any[side], t("Любой из списка", "Any selected"))
            .on_hover_text(t(
                "Включите для выбора нескольких свойств этой стороны",
                "Enable to allow several modifiers on this side",
            ));
        ui.add(
            TextEdit::singleline(search)
                .hint_text(t("Поиск", "Search"))
                .desired_width(f32::INFINITY),
        );
        let query = search.trim().to_lowercase();
        let mut found = false;
        ScrollArea::vertical()
            .id_salt(("catalog", side, &plan.base))
            .max_height((ui.ctx().screen_rect().height() * 0.30).clamp(112.0, 360.0))
            .min_scrolled_height(48.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                found |= available_slots(ui,plan,side,&query,en);
                for (key, modifier) in &base.mods {
                    if modifier.side != side || !plan.allows_mod(modifier)
                        || plan.filters.contains_key(key)
                        || !modifier.name.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    found = true;
                    if ui
                        .add(SelectableLabel::new(false, &modifier.name))
                        .clicked()
                    {
                        plan.filters.insert(key.clone(), 1);
                    }
                }
                if !found {
                    muted(ui, t("Свойства не найдены", "No modifiers found"));
                }
            });
        ui.add_space(4.0);
        ui.separator();
        let count = plan.filters.keys().filter(|key| base.mods[*key].side == side).count()
            + plan.open_slots[side].iter().flatten().count();
        let mut title = format!("{} {count}", t("Выбрано", "Selected"));
        if plan.any[side] {
            let (weight, avg) = plan.selected_odds(base, side);
            let clicks = avg.map_or_else(|| "—".into(), |n| format!("{n:.1}"));
            title.push_str(&format!(" ({} {weight} ≈ {clicks} {})",
                t("общий вес", "total weight"), t("кликов", "clicks")));
        }
        let label = RichText::new(title).color(ui.visuals().selection.stroke.color);
        let response = ui.add(Label::new(label).wrap());
        if plan.any[side] {
            response.on_hover_text(t(
                "Среднее число применений Alteration до любого выбранного свойства этой стороны с указанным тиром или лучше. Все тиры считаются доступными. Оранжевые условия обязательны, но не имеют веса.",
                "Estimated Alterations for any selected modifier on this side at the chosen tier or better. Assumes all tiers are available. Orange requirements remain mandatory and have no weight.",
            ));
        }
        if count == 0 {
            muted(ui, t("Выберите свойство выше", "Choose a modifier above"));
        }
        ScrollArea::vertical()
            .id_salt(("selected", side, &plan.base))
            .max_height((ui.ctx().screen_rect().height() * 0.24).clamp(104.0, 300.0))
            .min_scrolled_height(48.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                selected_slots(ui,plan,side,en);
                let mut filters=std::mem::take(&mut plan.filters);filters.retain(|key, tier| {
                    let modifier = &base.mods[key];
                    if modifier.side != side {
                        return true;
                    }
                    *tier = (*tier).clamp(1, modifier.tiers.len());
                    ui.push_id(key, |ui| {
                        let mut keep = true;
                        ui.horizontal(|ui| {
                            keep = !ui
                                .small_button("×")
                                .on_hover_text(t("Убрать фильтр", "Remove filter"))
                                .clicked();
                            ui.add(Label::new(RichText::new(&modifier.name).strong()).wrap());
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                DragValue::new(tier)
                                    .range(1..=modifier.tiers.len())
                                    .prefix("T"),
                            )
                            .on_hover_text(t("Худший допустимый тир", "Worst accepted tier"));
                            let (level, range) = &modifier.tiers[*tier - 1];
                            let values = tier_values(range);
                            let detail = if values.is_empty() {
                                format!("ilvl {level}")
                            } else {
                                format!("ilvl {level}  ·  {values}")
                            };
                            muted(ui,detail);
                            let weight=plan.mod_weight(modifier,*tier);
                            ui.separator();ui.label(format!("{} {weight}",t("Вес","Weight")));
                            let avg=plan.average_clicks(base,modifier,*tier).map_or_else(||"—".into(),|n|format!("{n:.1}"));
                            ui.label(format!("≈ {avg} {}",t("кликов","clicks"))).on_hover_text(t("Среднее число применений Alteration до этого свойства без Augmentation. Модель считает все тиры доступными. В 50% случаев выпадает один мод по общему весу, в остальных 50% — префикс и суффикс. Фактическое число кликов может отличаться.","Estimated Alterations to this modifier without Augmentation. All tiers are assumed available. Half of rolls give one modifier drawn by total weight, half give both a prefix and a suffix. Actual results vary."));
                        });
                        ui.separator();
                        keep
                    })
                    .inner
                });plan.filters=filters;
            });
    });
}

fn tier_values(range: &str) -> String {
    let Ok(values) = serde_json::from_str::<Vec<Vec<serde_json::Number>>>(range) else {
        return range.to_owned();
    };
    values
        .iter()
        .map(|value| match value.as_slice() {
            [min, max] if min != max => format!("{min}–{max}"),
            [value] | [value, _] => value.to_string(),
            _ => String::new(),
        })
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn slot_picker(ui: &mut Ui, g: model::Grid, excluded: &mut std::collections::BTreeSet<usize>) {
    let cell = (ui.available_width() / g.columns as f32).min(23.);
    let (rect, response) = ui.allocate_exact_size(
        vec2(cell * g.columns as f32, cell * g.rows as f32),
        Sense::click_and_drag(),
    );
    let index = |pt: Pos2| {
        let v = pt - rect.min;
        ((v.x / cell) as usize).min(g.columns - 1)
            + ((v.y / cell) as usize).min(g.rows - 1) * g.columns
    };
    let key = response.id.with("anchor");
    if response.drag_started()
        && let Some(pt) = ui.input(|i| i.pointer.press_origin())
    {
        ui.data_mut(|d| d.insert_temp(key, index(pt)))
    }
    let end = response
        .interact_pointer_pos()
        .or_else(|| ui.input(|i| i.pointer.latest_pos()))
        .map(index);
    let start = if response.clicked() {
        end
    } else if response.dragged() || response.drag_stopped() {
        ui.data(|d| d.get_temp::<usize>(key))
    } else {
        None
    };
    let paint = start.is_some_and(|a| excluded.contains(&a));
    for n in 0..g.columns * g.rows {
        let (x, y) = (n % g.columns, n / g.columns);
        let mut selected = !excluded.contains(&n);
        if let Some((a, b)) = start.zip(end) {
            let (ax, ay, bx, by) = (a % g.columns, a / g.columns, b % g.columns, b / g.columns);
            if (ax.min(bx)..=ax.max(bx)).contains(&x) && (ay.min(by)..=ay.max(by)).contains(&y) {
                selected = paint;
                if response.clicked() || response.drag_stopped() {
                    if paint {
                        excluded.remove(&n);
                    } else {
                        excluded.insert(n);
                    }
                }
            }
        }
        paint_slot(ui, rect.min, cell, x, y, selected);
    }
}

fn paint_slot(ui: &Ui, origin: Pos2, cell: f32, x: usize, y: usize, selected: bool) {
    let rect = Rect::from_min_size(origin + vec2(x as f32, y as f32) * cell, Vec2::splat(cell))
        .shrink(1.0);
    let fill = if selected {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    ui.painter().rect_filled(rect, 2.0, fill);
}

fn footprint_preview(ui: &mut Ui, [width, height]: [u8; 2], en: bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(20.0, 40.0), Sense::hover());
    for y in 0..4 {
        for x in 0..2 {
            paint_slot(
                ui,
                rect.min,
                10.0,
                x,
                y,
                x < usize::from(width) && y < usize::from(height),
            );
        }
    }
    let label = tr(en, "Занято клеток", "Occupied slots");
    response.on_hover_text(format!("{label}  {}  ({width} × {height})", width * height));
}
fn visibility_settings(
    ui: &mut Ui,
    v: &mut overlay::Visibility,
    en: bool,
    sample: &mut Option<overlay::Sample>,
) {
    let t = |ru, us| tr(en, ru, us);
    ui.strong(t("Прозрачность", "Transparency"));
    muted(
        ui,
        t(
            "Наведите на глаз для просмотра. Чем выше процент, тем заметнее элемент. При 0% фон скрыт, но защищает игру от кликов.",
            "Hover over an eye to preview. Higher values are more visible. At zero the selection background still captures clicks.",
        ),
    );
    let width = ui.available_width();
    eframe::egui::Grid::new("visibility")
        .spacing([8., 7.])
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (width - 245.).clamp(42., 160.);
            for (i, (label, value, max)) in [
                (t("Окно при крафте", "Craft window"), &mut v.craft, 100),
                (t("Сквозные клики", "Click through"), &mut v.manual, 100),
                (t("Поиск валюты", "Currency scan"), &mut v.scan, 100),
                (t("Выбор точки", "Point picker"), &mut v.picking, 100),
                (t("Фон выбора слотов", "Slot shading"), &mut v.shade, 95),
                (
                    t("Фон выбора точки", "Point shading"),
                    &mut v.point_shade,
                    95,
                ),
                (t("Рамка и сетка", "Border and grid"), &mut v.lines, 100),
            ]
            .into_iter()
            .enumerate()
            {
                let (rect, eye) = ui.allocate_exact_size(vec2(20., 22.), Sense::hover());
                let center = rect.center();
                let color = if eye.hovered() {
                    ui.visuals().selection.stroke.color
                } else {
                    ui.visuals().text_color()
                };
                ui.painter().add(Shape::ellipse_stroke(
                    center,
                    vec2(8., 5.),
                    Stroke::new(1.4_f32, color),
                ));
                ui.painter().circle_filled(center, 2.4, color);
                if eye.hovered() {
                    *sample = Some(match i {
                        0..=3 => overlay::Sample::Window(*value),
                        4 | 5 => overlay::Sample::Shade(*value),
                        _ => overlay::Sample::Lines,
                    });
                }
                ui.label(label);
                ui.add(Slider::new(value, 0..=max).suffix("%"));
                ui.end_row();
            }
        });
}
fn timing_settings(ui: &mut Ui, cfg: &mut Config, en: bool) -> Response {
    let t = |ru, us| tr(en, ru, us);
    ui.checkbox(&mut cfg.turbo, "i am speed mode (localexile)");
    let turbo = cfg.turbo;
    let m = &mut cfg.motion;
    let plan = &mut cfg.plans[cfg.current];
    let unit = t(" мс", " ms");
    let hint = t(
        "Пауза после наведения перед чтением предмета или проверкой пустой клетки. При сверке партии минимум 25 мс.",
        "Wait after hovering before reading an item or checking an empty slot. Batch verification waits at least 25 ms.",
    );
    let narrow = ui.available_width() < 390.;
    eframe::egui::Grid::new(("cursor_settings",turbo)).min_col_width(36.).spacing([if narrow{6.}else{12.},6.]).show(ui,|ui|{
        if narrow {
            ui.style_mut().override_font_id=Some(FontId::proportional(12.));
            ui.spacing_mut().button_padding.x=2.;
            ui.spacing_mut().interact_size.x=29.;
        }
        if turbo {
            ui.label("");
            ui.strong(t("Обычный","Normal"));
            ui.strong("Speed");
            ui.end_row();
        }
        ui.label(t("После клика","After click"));
        ui.add_enabled(!turbo,DragValue::new(&mut plan.click).range(30..=3000).suffix(unit));
        if turbo {ui.label(format!("0{unit}"));}
        ui.end_row();
        ui.label(t("Смена вкладки","Tab switch"));
        ui.add_enabled(!turbo,DragValue::new(&mut plan.tab).range(50..=5000).suffix(unit));
        if turbo {ui.add(DragValue::new(&mut m.turbo_tab_ms).range(30..=5000).suffix(unit));}
        ui.end_row();
        ui.label(if narrow {t("Проверка","Item check")}else{t("Проверка предмета","Item check")}).on_hover_text(hint);
        ui.add_enabled(!turbo,DragValue::new(&mut m.hover_ms).range(0..=5000).suffix(unit)).on_hover_text(hint);
        if turbo {ui.add(DragValue::new(&mut m.turbo_hover_ms).range(0..=5000).suffix(unit)).on_hover_text(hint);}
        ui.end_row();
        ui.label(t("Доп. задержка до","Extra delay up to")).on_hover_text(t("Случайная добавка после клика или смены вкладки.","Random extra time after a click or tab switch."));
        ui.add_enabled(!turbo,DragValue::new(&mut m.delay_ms).range(0..=1000).suffix(unit));
        if turbo {ui.label(format!("0{unit}"));}
        ui.end_row();
        ui.label(if narrow {t("Плавность","Smoothing")}else{t("Плавное движение","Smooth movement")});
        ui.add_enabled(!turbo,Checkbox::without_text(&mut m.smooth));
        if turbo {ui.label(t("Выкл.","Off"));}
        ui.end_row();
        ui.label(t("Время движения","Travel time"));
        ui.add_enabled(!turbo && m.smooth,DragValue::new(&mut m.travel_ms).range(1..=2000).suffix(unit));
        if turbo {ui.label(format!("0{unit}"));}
        ui.end_row();
        ui.label(t("Разброс времени","Travel variation"));
        ui.add_enabled(!turbo && m.smooth,DragValue::new(&mut m.variation).range(0..=90).prefix("±").suffix("%"));
        if turbo {ui.label("0%");}
        ui.end_row();
        ui.label(if narrow {t("Разброс клика","Click spread")}else{t("Разброс точки клика","Click spread")}).on_hover_text(t("Общий для обоих режимов. 0% сохраняет центр. При Shift смещение ограничено одним пикселем по каждой оси.","Shared by both modes. Zero keeps the center. Shift limits offsets to one pixel per axis."));
        if turbo {ui.label(t("Общий","Shared"));}
        ui.add(DragValue::new(&mut m.spread).range(0..=100).suffix("%"));
        ui.end_row();
    }).response
}
fn speed_row(ui: &mut Ui, turbo: &mut bool, turbo_tab: &mut u64, en: bool) -> Response {
    let t = |ru, us| tr(en, ru, us);
    let width = ui.available_width();

    let narrow = width < 430.;
    ui.horizontal(|ui|{
        if narrow {
            ui.style_mut().override_font_id=Some(FontId::proportional(11.5));
            ui.spacing_mut().item_spacing.x=2.;
            ui.spacing_mut().interact_size.x=29.;
            ui.spacing_mut().button_padding.x=3.;
        }
        let unit=t(" мс"," ms");
        ui.checkbox(turbo,"i am speed mode (localexile)").on_hover_text(t(
            "Только для LocalExile. Отдельные задержки для смены вкладки и проверки предмета. Плавное движение и лимиты CPS/CPM отключены. Разброс точек сохраняется.",
            "LocalExile only. Tab switches and item checks use separate delays. Smooth movement and CPS/CPM limits are disabled. Click spread is retained.",
        ));
        if *turbo {
            ui.label(if narrow {t("Таб","Tab")}else{t("Смена вкладки","Tab switch")});
            ui.add(DragValue::new(turbo_tab).range(30..=5000).suffix(unit))
                .on_hover_text(t("Ожидание после смены вкладки в ускоренном режиме","Wait after switching tabs in speed mode"));
        }
    }).response
}

#[test]
fn visibility_preview_tracks_hover_without_changing_settings() {
    let ctx = Context::default();
    configure(&ctx);
    let mut v = overlay::Visibility {
        shade: 35,
        ..Default::default()
    };
    let mut draw = |pos: Pos2| {
        let mut sample = None;
        let out = ctx.run(
            RawInput {
                events: vec![Event::PointerMoved(pos)],
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(300.);
                    visibility_settings(ui, &mut v, false, &mut sample);
                });
            },
        );
        (sample, out)
    };
    let away = pos2(500., 500.);
    draw(away);
    let eyes: Vec<_> = draw(away)
        .1
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Ellipse(e) if e.radius == vec2(8., 5.) => Some(e.center),
            _ => None,
        })
        .collect();
    assert_eq!(eyes.len(), 7);
    assert!(matches!(draw(eyes[0]).0, Some(overlay::Sample::Window(40))));
    assert!(matches!(draw(eyes[4]).0, Some(overlay::Sample::Shade(35))));
    assert!(matches!(draw(eyes[6]).0, Some(overlay::Sample::Lines)));
    assert!(draw(away).0.is_none());
    assert_eq!(v.shade, 35);
}
#[test]
fn timing_columns_fit_and_preserve_both_modes() {
    let ctx = Context::default();
    configure(&ctx);
    for en in [false, true] {
        let mut cfg = Config::default();
        cfg.motion.turbo_tab_ms = 5000;
        cfg.motion.turbo_hover_ms = 4987;
        cfg.plans[0].tab = 4321;
        for turbo in [false, true, false] {
            cfg.turbo = turbo;
            let before = serde_json::to_value(&cfg).unwrap();
            let mut width = 0.;
            for _ in 0..2 {
                let _ = ctx.run(RawInput::default(), |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ui.scope(|ui| {
                            ui.set_width(294.);
                            assert!(ui.available_width() <= 295.);
                            width = timing_settings(ui, &mut cfg, en).rect.width();
                        });
                    });
                });
            }
            assert!(width <= 295., "en={en} turbo={turbo} width={width}");
            assert_eq!(before, serde_json::to_value(&cfg).unwrap());
        }
    }
}
#[test]
fn speed_label_fits_narrow_window() {
    let ctx = Context::default();
    configure(&ctx);
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            for en in [false, true] {
                for width in [294., 430., 560., 730.] {
                    ui.scope(|ui| {
                        ui.set_width(width);

                        for mut turbo in [false, true] {
                            let row = speed_row(ui, &mut turbo, &mut 5000, en);
                            assert!(
                                row.rect.width() <= width + 1. && row.rect.height() <= 30.,
                                "{width} {:?}",
                                row.rect
                            );
                        }
                    });
                }
            }
        });
    });
}
