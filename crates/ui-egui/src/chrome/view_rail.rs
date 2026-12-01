//! The view rail: the end slot's column of view controls (dock side, page display, rotation, fit, zoom, page
//! stepping, history and the page box) for the active document.

use craft::behavior::kurbo::Size;
use craft::behavior::{DockSide, IconId};
use craft::pages::PageDisplay;
use craft::theme::TypeRole;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Bind, PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::display::Text;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::{env::Env, focus};
use craft::ui::text::{TextField, ZoomField, ZoomScale};
use egui::Ui;

use crate::PdfCraftApp;

/// Shows the rail's view cluster; nothing without an active document or a current page to view.
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let page_count = doc.info.pages.len();
    let labels: Vec<String> = doc.info.pages.iter().map(|p| p.label.clone()).collect();
    let rail_on_right = app.rail_side == DockSide::End;
    let Some(view) = app.views.get_mut(index) else { return };
    let current = view.current();
    // Without a current page there is nothing to view or zoom.
    let Some(page) = doc.info.pages.get(current) else { return };
    let page_size = Size::new(f64::from(page.width.max(1.0)), f64::from(page.height.max(1.0)));

    let field_size = {
        let env = Env::of(ui);
        egui::vec2(env.tokens.size.rail.button, env.tokens.size.control.md)
    };
    // Taken once, in the pass that shows the field, also while the field is not focused.
    let reselect = std::mem::take(&mut view.page_input_reselect);
    let input_id = view.page_input_id();
    let (field_rect, _) = ui.allocate_exact_size(field_size, egui::Sense::hover());
    let edit = TextField::new("Current page", Bind::bound(&mut view.page_input))
        .id(input_id)
        .select_on_focus()
        .select_all(reselect)
        .submits()
        .show_at(ui, field_rect);
    if !edit.events.is_empty() {
        view.page_input_draft = true;
    }
    if edit.submitted {
        let typed = view.page_input.clone();
        view.go_to_typed(&typed, &labels);
        view.page_input_draft = false;
    }
    if edit.escaped {
        view.page_input_draft = false;
    }
    // Navigation updates the box, never text being typed into it: the field keeps the focus after Enter, and its
    // focus is on its text part, which counts as the field.
    if !(view.page_input_draft && focus::is_focused(ui.ctx(), edit.response.id)) {
        view.page_input_draft = false;
        view.page_input = view.current_page_label(labels.get(view.current()).map(String::as_str));
    }

    let label = labels.get(current).map_or("", String::as_str);
    // Out of range (an empty document) reads "Page 0 of 0", never past the end.
    let shown = if current < page_count { current + 1 } else { page_count };
    let of = crate::i18n::fmt(crate::i18n::t("Page {p} of {n}"), &[("p", &shown.to_string()), ("n", &page_count.to_string())]);
    Text::new(super::page_position(current, page_count, label)).role(TypeRole::Caption).tooltip(of).show(ui);

    let compact = ui.ctx().content_rect().height() < 650.0;
    for pair in [
        [("chevron_left", "view.previous_view"), ("chevron_right", "view.next_view")],
        [("chevron_up", "view.previous_page"), ("chevron_down", "view.next_page")],
    ] {
        if compact {
            // Reserve room for the panel list above this fixed footer in short windows.
            let side = ui.available_width() / 2.0;
            let (row, _) = ui.allocate_exact_size(egui::vec2(side * 2.0, side), egui::Sense::hover());
            for (i, (icon, command)) in pair.into_iter().enumerate() {
                let min = row.min + egui::vec2(i as f32 * side, 0.0);
                let rect = egui::Rect::from_min_size(min, egui::vec2(side, side));
                IconButton::command(IconId::new(icon), command).show_at(ui, rect);
            }
        } else {
            for (icon, command) in pair {
                IconButton::command(IconId::new(icon), command).show(ui);
            }
        }
    }

    // The percent suffix and three digits need the rail's full width, not an icon button's width.
    let zoom_size = egui::vec2(ui.available_width(), field_size.y);
    let (zoom_rect, _) = ui.allocate_exact_size(zoom_size, egui::Sense::hover());
    let field = ZoomField::new("Zoom", view.canvas_view(), page_size).scale(ZoomScale::Points).show_at(ui, zoom_rect);
    if let Some(edited) = field.view.committed() {
        view.apply_canvas_view(edited);
    }

    IconButton::command(IconId::new("zoom_in"), "view.zoom.in").show(ui);
    IconButton::command(IconId::new("zoom_out"), "view.zoom.out").show(ui);
    IconButton::command(IconId::new("maximize_2"), "view.fit_toggle").show(ui);
    IconButton::command(IconId::new("rotate_cw"), "view.rotate.cw").show(ui);

    // The rows' marks come from the commands' checked state (the catalog), not from here.
    let (layout_icon, layout_tip, layout_command) = if view.view.display == PageDisplay::Single {
        ("file-text", tl!("Two-page view"), "view.layout.two_up")
    } else {
        ("columns-2", tl!("Single page"), "view.layout.single")
    };
    let (scroll_icon, scroll_tip) = if view.view.continuous {
        ("scroll-continuous", tl!("Turn off continuous scrolling"))
    } else {
        ("scroll-normal", tl!("Turn on continuous scrolling"))
    };
    let layout_clicked = IconButton::new(IconId::new(layout_icon)).label(layout_tip).tooltip(layout_tip).show(ui).clicked();
    let scroll_clicked = IconButton::new(IconId::new(scroll_icon)).label(scroll_tip).tooltip(scroll_tip).show(ui).clicked();
    let display = IconButton::new(IconId::new("settings")).label(tl!("Page display")).popup(PopupKind::Menu).show(ui);
    Menu::new("Page display").opened_by(&display.response, Trigger::Press).show(ui, |ui, _| {
        for command in [
            "view.layout.single",
            "view.layout.two_up",
            "view.continuous",
            "view.page_gaps",
            "view.layout.cover",
            "view.fit_width_scrolling",
            "view.fit_one_page",
            "view.zoom.actual_size",
            "view.zoom.page_level",
            "view.fit_visible",
            "view.read_mode",
            "view.full_screen",
        ] {
            MenuItem::command(command).show(ui);
        }
    });

    if rail_on_right {
        IconButton::command(IconId::new("panel_left"), "view.rail.left").show(ui);
    } else {
        IconButton::command(IconId::new("panel_right"), "view.rail.right").show(ui);
    }
    if layout_clicked {
        app.execute(ui.ctx(), layout_command);
    }
    if scroll_clicked {
        app.execute(ui.ctx(), "view.continuous");
    }
}
