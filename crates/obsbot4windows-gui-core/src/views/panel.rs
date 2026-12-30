use crate::filter::{self, FilteredPanel};
use crate::layout::Layout;
use crate::model::{Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::panels::{PanelData, PanelKind};
use crate::theme::{
    CARD_RADIUS, CONTENT_RIGHT_MARGIN, CONTENT_X, Color, RADIUS_CONTROL, TYPE_BODY, TYPE_META,
    TYPE_SECTION, TYPE_TITLE,
};
use crate::view::View;
use crate::views::panel_fields;

pub struct PanelView;

#[derive(Clone, Debug)]
enum PanelItem {
    Gimbal,
    Section {
        label: &'static str,
        section_index: usize,
        collapsed: bool,
    },
    Field(String, usize),
    ActionsHeading,
    Action(String, usize),
}

impl PanelView {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        let Some(panel) = view.state.panel().cloned() else {
            return;
        };
        let x = CONTENT_X;
        let content_w = layout.content_w;
        view.state.settings_search_rect = RectF::default();
        view.text(
            RectF::new(x, 12.0, content_w - 140.0, 30.0),
            &panel.label,
            TextStyle::new(TYPE_TITLE, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(x, 42.0, (content_w - 360.0).max(120.0), 18.0),
            &crate::model::abbreviate(&panel.help, 120),
            TextStyle::new(TYPE_META, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        let counts = match (panel.settings.len(), panel.actions.len()) {
            (settings, actions) if settings > 0 && actions > 0 => {
                format!("{settings} settings · {actions} actions")
            }
            (settings, _) if settings > 0 => format!("{settings} settings"),
            (_, actions) if actions > 0 => format!("{actions} actions"),
            _ => String::new(),
        };
        let status = if let Some(error) = view.state.error_text() {
            format!("Error: {}", crate::model::abbreviate(&error, 70))
        } else if let Some(draft) = view.state.last_draft_summary() {
            format!("Draft: {}", crate::model::abbreviate(&draft, 70))
        } else if counts.is_empty() {
            view.state.connection_label().to_string()
        } else {
            format!("{} · {counts}", view.state.connection_label())
        };
        let status_color: Color = if view.state.error_text().is_some() {
            view.pal.red
        } else {
            view.pal.muted
        };
        view.text(
            RectF::new(x + content_w - 350.0, 62.0, 350.0, 18.0),
            &status,
            TextStyle::new(TYPE_META, 500),
            status_color,
            TextAlign::Right,
        );
        let refresh = RectF::new(x + content_w - 94.0, 12.0, 94.0, 28.0);
        view.button(Hit::Refresh, refresh, "Refresh", false);

        let card = RectF::new(
            x,
            86.0,
            content_w,
            (layout.client_h - 86.0 - CONTENT_RIGHT_MARGIN).max(160.0),
        );
        view.fill_round(card, CARD_RADIUS, view.pal.card);
        view.stroke_round(card, CARD_RADIUS, view.pal.border, 1.0);
        let inner = RectF::new(card.x + 14.0, card.y + 12.0, card.w - 28.0, card.h - 24.0);
        let searchable = panel.kind == PanelKind::Settings
            && (!panel.settings.is_empty() || !panel.actions.is_empty());
        let content_inner = if searchable {
            let bar_h = Self::filter_bar_height(inner.w);
            Self::draw_filter_bar(view, &panel, RectF::new(inner.x, inner.y, inner.w, bar_h));
            RectF::new(
                inner.x,
                inner.y + bar_h + 8.0,
                inner.w,
                (inner.h - bar_h - 8.0).max(80.0),
            )
        } else {
            inner
        };
        view.state.scroll_rect = content_inner;
        view.push_clip(content_inner);
        match panel.kind {
            PanelKind::Devices => crate::views::panel_special::devices(view, content_inner),
            PanelKind::Description => crate::views::panel_special::description(view, content_inner),
            PanelKind::Diagnostics => crate::views::panel_special::diagnostics(view, content_inner),
            PanelKind::Overview | PanelKind::Settings => {
                Self::draw_panel_content(view, content_inner)
            }
            PanelKind::Preview => {}
            PanelKind::Presets => crate::preset_cards::view::draw(
                view,
                content_inner,
                crate::preset_cards::CardKind::Preset,
            ),
            PanelKind::Views => crate::preset_cards::view::draw(
                view,
                content_inner,
                crate::preset_cards::CardKind::View,
            ),
        }
        view.pop_clip();
        Self::scroll_bar(view, card, content_inner);
        if view.state.scroll > view.state.scroll_max {
            view.state.scroll = view.state.scroll_max.max(0.0);
        }
    }

    fn filter_bar_height(width: f32) -> f32 {
        if width >= 620.0 { 34.0 } else { 76.0 }
    }

    fn draw_filter_bar(view: &mut View<'_>, panel: &PanelData, rect: RectF) {
        let narrow = rect.w < 620.0;
        let search_w = if narrow {
            rect.w
        } else {
            (rect.w - 310.0 - 12.0).max(140.0)
        };
        let search = RectF::new(rect.x, rect.y, search_w, 30.0);
        let focused = view.state.focus == Some(Hit::SettingsSearch) && view.state.focus_visible;
        view.fill_round(search, RADIUS_CONTROL, view.pal.subtle);
        view.stroke_round(
            search,
            RADIUS_CONTROL,
            if focused {
                view.pal.focus
            } else {
                view.pal.border
            },
            1.0,
        );
        let query = view.state.settings_query.clone();
        let (text, color) = if query.is_empty() {
            (
                "Search settings, actions, values  (/)".to_string(),
                view.pal.muted,
            )
        } else {
            (query, view.pal.text)
        };
        view.text(
            RectF::new(search.x + 10.0, search.y + 7.0, search.w - 20.0, 18.0),
            &crate::model::abbreviate(&text, 64),
            TextStyle::new(TYPE_BODY, 500),
            color,
            TextAlign::Left,
        );
        view.register_hit(Hit::SettingsSearch, search);
        view.state.settings_search_rect = search;

        let controls_y = if narrow { rect.y + 40.0 } else { rect.y + 1.0 };
        let mut cx = if narrow {
            rect.x
        } else {
            rect.x + search_w + 12.0
        };
        let scope_common = RectF::new(cx, controls_y, 78.0, 28.0);
        view.button(
            Hit::SettingsScopeCommon,
            scope_common,
            "Common",
            !view.state.settings_scope_all,
        );
        cx += 78.0 + 6.0;
        let scope_all = RectF::new(cx, controls_y, 48.0, 28.0);
        view.button(
            Hit::SettingsScopeAll,
            scope_all,
            "All",
            view.state.settings_scope_all,
        );
        cx += 48.0 + 6.0;
        let modified = RectF::new(cx, controls_y, 112.0, 28.0);
        view.button(
            Hit::SettingsModifiedOnly,
            modified,
            if view.state.settings_modified_only {
                "Modified ✓"
            } else {
                "Modified only"
            },
            view.state.settings_modified_only,
        );
        cx += 112.0 + 6.0;
        let clear = RectF::new(cx, controls_y, 54.0, 28.0);
        view.button(Hit::SettingsClear, clear, "Clear", false);
        if narrow {
            let _ = panel;
        }
    }

    fn summary_height(dirty: usize, undo: bool) -> f32 {
        let mut height = 0.0;
        if dirty > 0 || undo {
            height += 24.0;
            height += dirty as f32 * 30.0;
            if undo {
                height += 32.0;
            }
            height += 10.0;
        }
        height
    }

    fn build_items(
        state: &crate::model::State,
        panel: &PanelData,
        filtered: &FilteredPanel,
    ) -> Vec<PanelItem> {
        let sections = filter::filtered_sections(filtered);
        let mut items = Vec::new();
        if panel.id == "gimbal" {
            items.push(PanelItem::Gimbal);
        }
        let mut last_section: Option<&'static str> = None;
        let mut current_collapsed = false;
        for setting in &filtered.settings {
            let label = setting.section.unwrap_or("Settings");
            if last_section != Some(label) {
                let section_index = sections
                    .iter()
                    .position(|candidate| *candidate == label)
                    .unwrap_or(0);
                current_collapsed = filter::collapsed(state, &panel.id, label);
                items.push(PanelItem::Section {
                    label,
                    section_index,
                    collapsed: current_collapsed,
                });
                last_section = Some(label);
            }
            if !current_collapsed {
                items.push(PanelItem::Field(setting.path.clone(), setting.index));
            }
        }
        if !filtered.actions.is_empty() {
            items.push(PanelItem::ActionsHeading);
            for action in &filtered.actions {
                items.push(PanelItem::Action(action.name.clone(), action.index));
            }
        }
        items
    }

    fn items_height(view: &mut View<'_>, items: &[PanelItem], row_width: f32) -> (f32, Vec<f32>) {
        let mut heights = Vec::with_capacity(items.len());
        let mut total = 0.0_f32;
        for item in items {
            let height = match item {
                PanelItem::Gimbal => 354.0,
                PanelItem::Section { .. } => 30.0,
                PanelItem::Field(path, _) => view
                    .state
                    .field(path)
                    .map(|field| panel_fields::field_row_height(field, row_width))
                    .unwrap_or(66.0),
                PanelItem::ActionsHeading => 34.0,
                PanelItem::Action(name, _) => {
                    view.state
                        .action(name)
                        .map(panel_fields::action_card_height)
                        .unwrap_or(90.0)
                        + 12.0
                }
            };
            heights.push(height);
            total += height;
        }
        (total, heights)
    }

    fn draw_panel_content(view: &mut View<'_>, inner: RectF) {
        let Some(panel) = view.state.panel().cloned() else {
            return;
        };
        let heading_x = inner.x + 6.0;
        let row_width = inner.w - 12.0;
        let filtered = filter::filter_panel(view.state, &panel);
        let items = Self::build_items(view.state, &panel, &filtered);
        let dirty = filter::panel_dirty(view.state, &panel);
        let undo_present = view.state.settings_undo.is_some();
        let summary_h = Self::summary_height(dirty.len(), undo_present);
        let (items_h, heights) = Self::items_height(view, &items, row_width);
        let filters_active = filter::has_active_filters(view.state);
        let empty = items.is_empty();
        let empty_h = if empty {
            if filters_active { 86.0 } else { 46.0 }
        } else {
            0.0
        };
        let mut total = 8.0 + summary_h + items_h + empty_h + 12.0;
        if !panel.settings.is_empty() && !panel.actions.is_empty() {
            total += 12.0;
        }
        view.state.scroll_max = (total - inner.h).max(0.0);
        let mut scroll = view.state.scroll.clamp(0.0, view.state.scroll_max);
        if let Some(path) = view.state.focus_path.clone() {
            let mut offset = 8.0 + summary_h;
            for (index, item) in items.iter().enumerate() {
                if let PanelItem::Field(candidate, _) = item
                    && candidate == &path
                {
                    let top = offset;
                    let bottom = offset + heights[index];
                    if top < scroll + 6.0 {
                        scroll = (top - 6.0).max(0.0);
                    } else if bottom > scroll + inner.h - 6.0 {
                        scroll = (bottom - inner.h + 6.0).min(view.state.scroll_max);
                    }
                    break;
                }
                offset += heights[index];
            }
        }
        view.state.scroll = scroll;
        let mut y = inner.y + 6.0 - scroll;
        y += Self::draw_summary(view, &dirty, inner, heading_x, row_width, y);
        if empty {
            Self::draw_empty_state(
                view,
                &panel,
                &filtered,
                RectF::new(heading_x, y, row_width, empty_h),
                filters_active,
            );
            return;
        }
        for (item_index, item) in items.iter().enumerate() {
            let height = heights[item_index];
            let item_rect = RectF::new(heading_x, y, row_width, height);
            let before_hits = view.state.hits.len();
            let before_a11y = view.state.a11y_hits.len();
            match item {
                PanelItem::Gimbal => {
                    crate::views::gimbal::GimbalCard::draw(
                        view,
                        RectF::new(heading_x, y, row_width, 344.0),
                    );
                }
                PanelItem::Section {
                    label,
                    section_index,
                    collapsed,
                } => {
                    let header = RectF::new(heading_x, y, row_width, 26.0);
                    let hovered = view.state.hover == Some(Hit::SectionToggle(*section_index));
                    if hovered {
                        view.fill_round(header, RADIUS_CONTROL, view.pal.hover);
                    }
                    let chevron = if *collapsed { "▸" } else { "▾" };
                    view.text(
                        RectF::new(heading_x + 2.0, y + 6.0, row_width, 20.0),
                        &format!("{chevron}  {label}"),
                        TextStyle::new(TYPE_SECTION, 700),
                        view.pal.accent,
                        TextAlign::Left,
                    );
                    view.register_hit(Hit::SectionToggle(*section_index), header);
                }
                PanelItem::Field(path, index) => {
                    if let Some(field) = view.state.field(path).cloned() {
                        let field_height = panel_fields::field_row_height(&field, row_width);
                        panel_fields::draw_field_row(
                            view,
                            *index,
                            path,
                            &field,
                            RectF::new(heading_x, y, row_width, field_height),
                        );
                        if view.state.focus_path.as_deref() == Some(path.as_str()) {
                            let hit = view
                                .state
                                .hits
                                .iter()
                                .skip(before_hits)
                                .map(|(hit, _)| *hit)
                                .find(|hit| match hit {
                                    Hit::FieldToggle(other)
                                    | Hit::FieldChoice(other, _)
                                    | Hit::FieldStep(other, _)
                                    | Hit::FieldEdit(other)
                                    | Hit::FieldApply(other)
                                    | Hit::FieldClear(other) => *other == *index,
                                    _ => false,
                                });
                            if let Some(hit) = hit {
                                view.state.focus = Some(hit);
                                view.state.focus_visible = true;
                            }
                            view.state.focus_path = None;
                        }
                    }
                }
                PanelItem::ActionsHeading => {
                    if !panel.actions.is_empty() {
                        view.line(
                            (heading_x, y),
                            (heading_x + row_width, y),
                            view.pal.border,
                            1.0,
                        );
                        view.text(
                            RectF::new(heading_x, y + 8.0, row_width, 20.0),
                            "Actions",
                            TextStyle::new(TYPE_SECTION, 700),
                            view.pal.accent,
                            TextAlign::Left,
                        );
                    }
                }
                PanelItem::Action(name, index) => {
                    if let Some(action) = view.state.action(name).cloned() {
                        let action_height = panel_fields::action_card_height(&action);
                        panel_fields::draw_action_card(
                            view,
                            *index,
                            &action,
                            heading_x,
                            y,
                            row_width,
                            action_height,
                        );
                    }
                }
            }
            Self::clip_new_hits(view, before_hits, before_a11y, inner, item_rect);
            y += height;
        }
    }

    fn draw_summary(
        view: &mut View<'_>,
        dirty: &[filter::DirtyEntry],
        inner: RectF,
        x: f32,
        width: f32,
        mut y: f32,
    ) -> f32 {
        if dirty.is_empty() && view.state.settings_undo.is_none() {
            return 0.0;
        }
        let start = y;
        view.text(
            RectF::new(x, y, width, 20.0),
            if dirty.is_empty() {
                "Last change"
            } else {
                "Unsaved drafts"
            },
            TextStyle::new(TYPE_SECTION, 700),
            view.pal.accent,
            TextAlign::Left,
        );
        y += 24.0;
        for (index, entry) in dirty.iter().enumerate() {
            let row = RectF::new(x, y + 2.0, width, 26.0);
            view.fill_round(row, RADIUS_CONTROL, view.pal.subtle);
            let reset_w = 54.0;
            let focus_w = 54.0;
            let buttons_x = x + width - reset_w - focus_w - 10.0;
            view.text(
                RectF::new(x + 8.0, y + 7.0, buttons_x - x - 12.0, 18.0),
                &format!("{} = {}", entry.label, entry.draft),
                TextStyle::new(TYPE_BODY, 550),
                view.pal.text,
                TextAlign::Left,
            );
            view.button(
                Hit::DirtyFocus(index),
                RectF::new(buttons_x, y + 3.0, focus_w, 24.0),
                "Show",
                false,
            );
            view.button(
                Hit::DirtyReset(index),
                RectF::new(buttons_x + focus_w + 6.0, y + 3.0, reset_w, 24.0),
                "Reset",
                false,
            );
            y += 30.0;
        }
        if let Some(undo) = view.state.settings_undo.clone() {
            let label = format!(
                "Undo {} (restore {})",
                undo.label,
                crate::binding::format_json_value(&undo.previous)
            );
            view.text(
                RectF::new(x, y + 6.0, width - 180.0, 18.0),
                &crate::model::abbreviate(&label, 66),
                TextStyle::new(10.5, 500),
                view.pal.muted,
                TextAlign::Left,
            );
            view.button(
                Hit::UndoLastChange,
                RectF::new(x + width - 160.0, y + 1.0, 160.0, 26.0),
                "Undo last change",
                false,
            );
            y += 32.0;
        }
        let height = y - start + 10.0;
        view.line((x, y + 4.0), (x + width, y + 4.0), view.pal.border, 1.0);
        let _ = inner;
        height
    }

    fn draw_empty_state(
        view: &mut View<'_>,
        panel: &PanelData,
        filtered: &FilteredPanel,
        area: RectF,
        filters_active: bool,
    ) {
        let (x, y, width) = (area.x, area.y, area.w);
        if !filters_active {
            let message = if panel.settings.is_empty() && panel.actions.is_empty() {
                match panel.kind {
                    PanelKind::Overview => "Overview actions are available on the overview screen.",
                    PanelKind::Preview => {
                        "Preview controls are available on the Live Preview screen."
                    }
                    _ => "This panel has no described settings or actions.",
                }
            } else {
                "Nothing to show."
            };
            view.text(
                RectF::new(x, y + 8.0, width, 20.0),
                message,
                TextStyle::new(11.5, 500),
                view.pal.muted,
                TextAlign::Left,
            );
            return;
        }
        let mut details = Vec::new();
        if !view.state.settings_query.trim().is_empty() {
            details.push(format!("query \"{}\"", view.state.settings_query));
        }
        if !view.state.settings_scope_all {
            details.push("Common scope".into());
        }
        if view.state.settings_modified_only {
            details.push("modified only".into());
        }
        let message = format!("No settings or actions match {}.", details.join(", "));
        view.text(
            RectF::new(x, y + 4.0, width, 20.0),
            &message,
            TextStyle::new(11.5, 600),
            view.pal.text,
            TextAlign::Left,
        );
        let mut counts = Vec::new();
        if filtered.hidden_by_query > 0 {
            counts.push(format!("{} hidden by search", filtered.hidden_by_query));
        }
        if filtered.hidden_by_common > 0 {
            counts.push(format!("{} hidden by Common", filtered.hidden_by_common));
        }
        if filtered.hidden_by_modified > 0 {
            counts.push(format!(
                "{} hidden by modified filter",
                filtered.hidden_by_modified
            ));
        }
        if !counts.is_empty() {
            view.text(
                RectF::new(x, y + 24.0, width, 18.0),
                &counts.join(" · "),
                TextStyle::new(10.0, 450),
                view.pal.muted,
                TextAlign::Left,
            );
        }
        let mut cx = x;
        let clear = RectF::new(cx, y + 46.0, 110.0, 28.0);
        view.button(Hit::SettingsClear, clear, "Clear filters", false);
        cx += 116.0;
        if !view.state.settings_scope_all && filtered.hidden_by_common > 0 {
            let show_all = RectF::new(cx, y + 46.0, 140.0, 28.0);
            view.button(Hit::SettingsScopeAll, show_all, "Show all settings", true);
        }
    }

    fn clip_new_hits(
        view: &mut View<'_>,
        before_hits: usize,
        before_a11y: usize,
        clip: RectF,
        item_rect: RectF,
    ) {
        let clip_rect = |rect: RectF| -> Option<RectF> {
            let x1 = rect.x.max(clip.x);
            let y1 = rect.y.max(clip.y);
            let x2 = (rect.x + rect.w).min(clip.x + clip.w);
            let y2 = (rect.y + rect.h).min(clip.y + clip.h);
            if x2 <= x1 || y2 <= y1 {
                None
            } else {
                Some(RectF::new(x1, y1, x2 - x1, y2 - y1))
            }
        };
        let hits = &mut view.state.hits;
        let new_hits: Vec<(Hit, RectF)> = hits
            .drain(before_hits..)
            .filter_map(|(hit, rect)| clip_rect(rect).map(|clipped| (hit, clipped)))
            .collect();
        hits.extend(new_hits);
        let a11y = &mut view.state.a11y_hits;
        let new_a11y: Vec<(Hit, RectF, bool)> = a11y
            .drain(before_a11y..)
            .filter_map(|(hit, rect, disabled)| {
                clip_rect(rect).map(|clipped| (hit, clipped, disabled))
            })
            .collect();
        a11y.extend(new_a11y);
        let _ = item_rect;
    }

    fn scroll_bar(view: &mut View<'_>, card: RectF, inner: RectF) {
        if view.state.scroll_max <= 0.0 {
            return;
        }
        let track = RectF::new(card.x + card.w - 10.0, inner.y, 4.0, inner.h);
        view.fill_round(track, RADIUS_CONTROL, view.pal.subtle);
        let ratio = (inner.h / (inner.h + view.state.scroll_max)).clamp(0.1, 1.0);
        let thumb_h = (inner.h * ratio).max(24.0);
        let progress = if view.state.scroll_max > 0.0 {
            (view.state.scroll / view.state.scroll_max).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_y = inner.y + (inner.h - thumb_h) * progress;
        view.fill_round(
            RectF::new(track.x, thumb_y, 4.0, thumb_h),
            RADIUS_CONTROL,
            view.pal.accent,
        );
    }
}
