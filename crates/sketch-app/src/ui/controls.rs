//! Floating drawing controls (zoom, snap/grid/pitch/angle/show/dimensions,
//! north, underlay, mini-map, and Touch Pad/Laser buttons) for `Shell::Next`
//! (`01-design-spec.md` §5.7, P9).
//!
//! In Wide + Comfortable, zoom sits bottom-left and snapping/display sits
//! bottom-right flanking the tray; North sits top-right (Underlay top-left).
//! In Medium, Compact, or Touch density, zoom moves to top-left and
//! snapping/display + North move to top-right.

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{
    button, checkbox, column, container, image, opaque, row, scrollable, slider, text, text_input,
    Column, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::disto::DistoMsg;
use crate::icons;
use crate::statusbar::{PitchOption, StatusMsg};
use crate::ui::fonts::{BARLOW, BARLOW_MEDIUM, BARLOW_SEMIBOLD, BSC_SEMIBOLD};
use crate::ui::kit;
use crate::ui::layout::{
    DrawingChrome, SizeClass, CHROME_GAP, CHROME_INSET, CONTROL_LANE_W, VIEW_ROW_H,
};
use crate::ui::tokens::{
    self, Density, FOCUS_RING_WIDTH, RADIUS_CONTROL, RADIUS_DIALOG, SPACE_1, SPACE_2, TEXT_11,
    TEXT_12, TEXT_13,
};
use crate::ui::{ControlsPopover, Msg as UiMsg};
use crate::view_state::{DimensionPlacement, FILTERS, PITCHES};
use crate::{App, Message};

const ANGLE_STEPS: &[f64] = &[0.0, 5.0, 15.0, 45.0, 90.0];

struct TopLayoutMetrics {
    ruler_inset: f32,
    single_row: bool,
    snap_shares_r2: bool,
}

fn top_layout_metrics(app: &App, show_underlay: bool) -> TopLayoutMetrics {
    let ruler_inset = if app.view.rulers {
        crate::sketch_canvas::RULER_THICKNESS
    } else {
        0.0
    };
    let row_available =
        (crate::ui::layout::canvas_rect(app).width - CHROME_INSET * 2.0 - ruler_inset).max(1.0);
    // Zoom (~217) + optional Underlay (~130) + Snap (~400) + North (~76) + gaps.
    let single_row = row_available >= if show_underlay { 885.0 } else { 765.0 };
    let snap_shares_r2 = row_available >= if show_underlay { 765.0 } else { 665.0 };
    TopLayoutMetrics {
        ruler_inset,
        single_row,
        snap_shares_r2,
    }
}

#[cfg(test)]
pub(crate) fn zoom_row(app: &App) -> usize {
    let show_underlay = shows_underlay(app);
    if top_layout_metrics(app, show_underlay).single_row {
        1
    } else {
        2
    }
}

/// The underlay control shows once there is a page to lay under this one.
pub fn shows_underlay(app: &App) -> bool {
    app.pages.len() > 1 || app.pages.underlay_label() != "Underlay: None"
}

/// A view switch drawn as its icon, with an optional short value beside it.
fn icon_switch<'a>(
    icon: &'static str,
    value: Option<String>,
    tip: String,
    active: bool,
    on_press: Message,
    d: Density,
) -> Element<'a, Message> {
    let fg = if active {
        tokens::accent()
    } else {
        tokens::text()
    };
    let mut face = row![if active {
        icons::mono(icon, 16.0, tokens::link())
    } else {
        icons::tinted(icon, false, 16.0, fg)
    }]
    .spacing(SPACE_1)
    .align_y(Alignment::Center);
    if let Some(value) = value {
        face = face.push(
            text(value)
                .font(BARLOW_MEDIUM)
                .size(TEXT_12)
                .color(if active {
                    tokens::link()
                } else {
                    tokens::text()
                }),
        );
    }
    let btn = button(
        container(face)
            .height(Length::Fixed(d.min_target()))
            .padding([0, 5])
            .align_y(Alignment::Center),
    )
    .padding(0)
    .on_press(on_press)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if active {
                tokens::accent_soft()
            } else if hovered {
                tokens::hover()
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                color: if active {
                    tokens::accent()
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: RADIUS_CONTROL.into(),
            },
            ..button::Style::default()
        }
    });
    kit::tooltip(btn, tip, iced::widget::tooltip::Position::Bottom)
}

/// The view row's controls as icons, for the one bar of a docked window.
/// Zoom to rectangle is in the Pan tool's menu.
pub fn slim_controls<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let popover = |p| Message::Ui(UiMsg::ToggleControlsPopover(p));
    let open = |p| app.ui.controls_popover == Some(p);
    let underlay = shows_underlay(app).then(|| {
        let label = app.pages.underlay_label();
        kit::with_id(
            "underlay-trigger",
            icon_switch(
                "files",
                None,
                label.to_string(),
                label != "Underlay: None" || open(ControlsPopover::Underlay),
                popover(ControlsPopover::Underlay),
                d,
            ),
        )
    });
    let dims = if !app.view.dimensions {
        "Off"
    } else if app.view.dimension_placement == DimensionPlacement::Out {
        "Out"
    } else {
        "In"
    };
    row![
        compact_icon_btn("minus", false, Message::Status(StatusMsg::ZoomOut), d),
        kit::with_id(
            "zoom-trigger",
            chip_toggle(
                format!("{}%", app.view.zoom_percent()),
                None,
                open(ControlsPopover::Zoom),
                popover(ControlsPopover::Zoom),
                d,
            )
        ),
        compact_icon_btn("plus", false, Message::Status(StatusMsg::ZoomIn), d),
        icon_switch(
            "arrows-out",
            None,
            "Fit".to_owned(),
            false,
            Message::Status(StatusMsg::CenterFit),
            d,
        ),
        kit::v_divider(18.0),
    ]
    .push(underlay)
    .push(icon_switch(
        "grid-four",
        None,
        "Grid".to_owned(),
        app.view.grid,
        Message::Status(StatusMsg::ToggleGrid),
        d,
    ))
    .push(kit::with_id(
        "rulers",
        icon_switch(
            "ruler",
            None,
            "Ruler".to_owned(),
            app.view.rulers,
            Message::Ui(UiMsg::ToggleRulers),
            d,
        ),
    ))
    .push(icon_switch(
        "magnet",
        None,
        "Snap".to_owned(),
        app.view.snap,
        Message::Status(StatusMsg::ToggleSnap),
        d,
    ))
    .push(kit::with_id(
        "pitch-trigger",
        kit::tooltip(
            chip_toggle(
                app.view.pitch_label(),
                None,
                open(ControlsPopover::Snap) || app.view.area_snap,
                popover(ControlsPopover::Snap),
                d,
            ),
            "Snap distance and angle",
            iced::widget::tooltip::Position::Bottom,
        ),
    ))
    .push(kit::with_id(
        "display-trigger",
        icon_switch(
            "funnel",
            None,
            "Display".to_owned(),
            app.view.filter_open,
            Message::Status(StatusMsg::ToggleFilter),
            d,
        ),
    ))
    .push(icon_switch(
        "arrows-horizontal",
        Some(dims.to_owned()),
        format!("Dimensions: {dims}"),
        app.view.dimensions,
        Message::Status(StatusMsg::CycleDimensions),
        d,
    ))
    .push(north_chip(app, d))
    .spacing(2)
    .align_y(Alignment::Center)
    .into()
}

/// Fixed Wide view row: zoom and Fit on the left, display/snap controls on
/// the right, sitting between the document bar and the canvas/right panel.
pub fn view_row<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let chrome = DrawingChrome::for_app(app);
    let show_underlay = shows_underlay(app);
    let show_underlay_chip = show_underlay && app.window_size.width >= 1160.0;

    let mut left = row![bounded_pill(
        zoom_group(app, d, true),
        chrome.zoom_width.max(300.0),
        "drawing-zoom"
    )]
    .spacing(SPACE_1)
    .align_y(Alignment::Center);
    if show_underlay_chip {
        left = left.push(bounded_pill(
            underlay_chip(app, d),
            CONTROL_LANE_W.min(220.0),
            "drawing-underlay",
        ));
    }

    // The options scroll where the row is too narrow, so that what follows
    // them stays in view.
    let others = match d {
        Density::Comfortable | Density::Slim => 290.0,
        Density::Touch => 425.0,
    };
    let ledger = if app.symbol_edit_session.is_some() {
        0.0
    } else {
        crate::ui::layout::areas_width(app)
    };
    let snap_w = (app.window_size.width - ledger - others).clamp(120.0, 520.0);
    let mut right = row![
        bounded_pill(snap_group(app, d, true), snap_w, "drawing-snap"),
        pill_surface(north_chip(app, d)),
    ]
    .spacing(SPACE_1)
    .align_y(Alignment::Center);
    if matches!(d, Density::Touch) {
        let pad_btn = chip_toggle(
            "Pad",
            None,
            app.touch_panel_open,
            Message::TouchPanelToggle,
            d,
        );
        let laser_btn = chip_toggle(
            "Laser",
            Some("bluetooth"),
            app.disto.phase != crate::disto::Phase::Idle || app.disto.connected.is_some(),
            Message::Disto(crate::disto::DistoMsg::Connect),
            d,
        );
        right = right.push(pill_surface(
            row![pad_btn, laser_btn].spacing(SPACE_1).into(),
        ));
    }

    container(
        row![left, Space::new().width(Length::Fill), right]
            .spacing(CHROME_GAP)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(VIEW_ROW_H))
    .padding([0.0, CHROME_INSET])
    .align_y(Alignment::Center)
    .style(|_| container::Style {
        background: Some(Background::Color(tokens::bar())),
        border: Border {
            color: tokens::rule(),
            width: 1.0,
            ..Border::default()
        },
        ..container::Style::default()
    })
    .into()
}

/// Contextual guidance and page/area information for the existing tool dock.
pub fn dock_status(app: &App) -> (String, String) {
    let selected =
        if app.view.mode == crate::view_state::Mode::Select && app.selection.polys.len() == 1 {
            app.drawing
                .polygons
                .iter()
                .find(|p| app.selection.polys.contains(&p.id))
        } else {
            None
        };
    let guidance = selected.map_or_else(
        || super::tape::guidance(app),
        |p| {
            let label = if p.name.is_empty() {
                p.kind.as_str()
            } else {
                p.name.as_str()
            };
            format!("{label} selected")
        },
    );
    let right = selected.map_or_else(
        || {
            format!(
                "{} · {}%",
                app.pages.page_name(app.pages.current),
                app.view.zoom_percent()
            )
        },
        |p| format!("Net area {}", app.drawing.options.units.area(p.area)),
    );
    (guidance, right)
}

/// Drawing overlays inside the canvas stack. Wide places the fixed view row
/// and bottom dock in the outer layout, so only canvas-local overlays remain.
pub fn bars_layer<'a>(app: &'a App) -> Element<'a, Message> {
    let sc = SizeClass::of(app.window_size.width);
    let d = app.ui.density;
    let chrome = DrawingChrome::for_app(app);
    let corners_at_top = chrome.controls_at_top;
    if sc == SizeClass::Wide {
        let ruler_inset = if app.view.rulers {
            crate::sketch_canvas::RULER_THICKNESS
        } else {
            0.0
        };
        let minimap_el: Option<Element<'a, Message>> = app.mini_map.as_ref().map(|handle| {
            row![Space::new().width(Length::Fill), minimap_card(handle, sc)]
                .width(Length::Fill)
                .into()
        });
        let select_mode = matches!(
            app.view.mode,
            crate::view_state::Mode::Select
                | crate::view_state::Mode::Fence
                | crate::view_state::Mode::Lasso
        );
        let mut col = column![].spacing(SPACE_2).width(Length::Fill);
        let touch_select = (select_mode && matches!(d, Density::Touch)).then(|| {
            pill_surface(chip_toggle(
                "Select more",
                Some("selection-all"),
                app.ui.select_more,
                Message::Ui(UiMsg::ToggleSelectMore),
                d,
            ))
        });
        match (touch_select, minimap_el) {
            (Some(pill), Some(mm)) => {
                col = col.push(
                    row![
                        Space::new().width(Length::Fill),
                        pill,
                        Space::new().width(Length::Fill),
                        mm,
                    ]
                    .align_y(Alignment::Start)
                    .width(Length::Fill),
                );
            }
            (Some(pill), None) => {
                col = col.push(
                    container(pill)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                );
            }
            (None, Some(mm)) => col = col.push(mm),
            (None, None) => {}
        }
        return container(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: CHROME_INSET + ruler_inset,
                right: CHROME_INSET,
                bottom: CHROME_INSET,
                left: CHROME_INSET + ruler_inset,
            })
            .into();
    }
    let show_underlay = shows_underlay(app);
    let metrics = top_layout_metrics(app, show_underlay);
    let ruler_inset = metrics.ruler_inset;

    let mk_zoom = || {
        bounded_pill(
            zoom_group(app, d, corners_at_top),
            chrome.zoom_width,
            "drawing-zoom",
        )
    };
    let mk_snap = || bounded_pill(snap_group(app, d, false), chrome.snap_width, "drawing-snap");
    let north = pill_surface(north_chip(app, d));
    let underlay = show_underlay.then(|| {
        bounded_pill(
            underlay_chip(app, d),
            CONTROL_LANE_W.min(chrome.snap_width),
            "drawing-underlay",
        )
    });

    let top_area: Element<'a, Message> = if corners_at_top {
        let mut left_controls = row![mk_zoom()].spacing(SPACE_1).align_y(Alignment::Center);
        if let Some(u) = underlay {
            left_controls = left_controls.push(u);
        }
        if metrics.single_row {
            let right_controls = row![mk_snap(), north]
                .spacing(SPACE_1)
                .align_y(Alignment::Center);
            row![
                left_controls,
                Space::new().width(Length::Fill),
                right_controls,
            ]
            .spacing(CHROME_GAP)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into()
        } else {
            let r1 = row![Space::new().width(Length::Fill), north].align_y(Alignment::Center);
            let mut col = column![r1].spacing(SPACE_1).width(Length::Fill);
            if metrics.snap_shares_r2 {
                let r2 = row![left_controls, Space::new().width(Length::Fill), mk_snap(),]
                    .spacing(CHROME_GAP)
                    .align_y(Alignment::Center);
                col = col.push(r2);
            } else {
                let r2 = row![left_controls].align_y(Alignment::Center);
                let r3 =
                    row![Space::new().width(Length::Fill), mk_snap()].align_y(Alignment::Center);
                col = col.push(r2).push(r3);
            }
            col.into()
        }
    } else {
        let mut r = row![].align_y(Alignment::Center).width(Length::Fill);
        if let Some(u) = underlay {
            r = r.push(u);
        }
        r = r.push(Space::new().width(Length::Fill));
        r = r.push(north);
        r.into()
    };

    let minimap_el: Option<Element<'a, Message>> = app.mini_map.as_ref().map(|handle| {
        row![Space::new().width(Length::Fill), minimap_card(handle, sc)]
            .width(Length::Fill)
            .into()
    });

    let touch_extras: Option<Element<'a, Message>> = matches!(d, Density::Touch).then(|| {
        let pad_btn = chip_toggle(
            "Pad",
            None,
            app.touch_panel_open,
            Message::TouchPanelToggle,
            d,
        );
        let laser_btn = chip_toggle(
            "Laser",
            Some("bluetooth"),
            app.disto.phase != crate::disto::Phase::Idle || app.disto.connected.is_some(),
            Message::Disto(DistoMsg::Connect),
            d,
        );
        pill_surface(row![pad_btn, laser_btn].spacing(SPACE_1).into())
    });

    let bottom_row: Element<'a, Message> = if !corners_at_top {
        row![
            container(mk_zoom())
                .width(Length::Fill)
                .align_x(Alignment::Start),
            super::tray::dock_card(app, d),
            container(mk_snap())
                .width(Length::Fill)
                .align_x(Alignment::End),
        ]
        .spacing(CHROME_GAP)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    } else {
        let mut footer = column![].spacing(SPACE_2).width(Length::Fill);
        if let Some(extras) = touch_extras {
            footer = footer.push(
                container(extras)
                    .width(Length::Fill)
                    .align_x(Alignment::End),
            );
        }
        if sc != SizeClass::Compact {
            if super::tray::uses_more_menu(app) {
                footer = footer.push(
                    container(super::tray::more_button(app, d))
                        .width(Length::Fill)
                        .align_x(Alignment::End),
                );
            }
            footer = footer.push(
                container(super::tray::dock_card(app, d))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            );
        }
        footer.into()
    };

    let mut stack_col = column![top_area].spacing(SPACE_2).width(Length::Fill);
    let select_mode = matches!(
        app.view.mode,
        crate::view_state::Mode::Select
            | crate::view_state::Mode::Fence
            | crate::view_state::Mode::Lasso
    );
    // "Select more" stands in for holding Ctrl, so it is only on screen for
    // touch; with a mouse it is in the Select tool's menu.
    if select_mode && matches!(d, Density::Touch) {
        let select_more_pill = pill_surface(chip_toggle(
            "Select more",
            Some("selection-all"),
            app.ui.select_more,
            Message::Ui(UiMsg::ToggleSelectMore),
            d,
        ));
        if let Some(mm) = minimap_el {
            stack_col = stack_col.push(
                row![
                    Space::new().width(Length::Fill),
                    select_more_pill,
                    Space::new().width(Length::Fill),
                    mm,
                ]
                .align_y(Alignment::Start)
                .width(Length::Fill),
            );
        } else {
            stack_col = stack_col.push(
                container(select_more_pill)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            );
        }
    } else if let Some(mm) = minimap_el {
        stack_col = stack_col.push(mm);
    }
    stack_col = stack_col.push(Space::new().height(Length::Fill));
    stack_col = stack_col.push(bottom_row);

    container(stack_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: CHROME_INSET + ruler_inset,
            right: CHROME_INSET,
            bottom: CHROME_INSET,
            left: CHROME_INSET + ruler_inset,
        })
        .into()
}

/// Use window coordinates for both the trigger and the menu, even when
/// the toolbar is outside the drawing canvas.
pub fn with_popover<'a>(app: &'a App, chrome: Element<'a, Message>) -> Element<'a, Message> {
    let d = app.ui.density;
    let (trigger, card) = if app.view.filter_open {
        ("display-trigger", show_popover(app, d))
    } else {
        match app.ui.controls_popover {
            Some(ControlsPopover::Zoom) => ("zoom-trigger", zoom_popover(app, d)),
            Some(ControlsPopover::Snap) => ("pitch-trigger", snap_popover(app, d)),
            Some(ControlsPopover::North) => ("north-trigger", north_popover(app, d)),
            Some(ControlsPopover::Underlay) => ("underlay-trigger", underlay_popover(app, d)),
            None => {
                return iced::widget::stack![kit::isolate_operate(chrome)]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            }
        }
    };
    kit::dropdown(chrome, trigger, card, Message::Ui(UiMsg::CloseOverlays))
}

// ---------------------------------------------------------------------------
// Trigger bars
// ---------------------------------------------------------------------------

fn zoom_group<'a>(app: &'a App, d: Density, at_top: bool) -> Element<'a, Message> {
    let pct = format!("{}%", app.view.zoom_percent());
    let zoom_open = app.ui.controls_popover == Some(ControlsPopover::Zoom);

    let zoom_fence = kit::tooltip(
        compact_icon_btn(
            "magnifying-glass",
            app.view.mode == crate::view_state::Mode::ZoomFence,
            Message::Status(StatusMsg::ZoomFence),
            d,
        ),
        "Zoom to rectangle. Drag on the canvas.",
        if at_top {
            iced::widget::tooltip::Position::Bottom
        } else {
            iced::widget::tooltip::Position::Top
        },
    );
    row![
        compact_icon_btn("minus", false, Message::Status(StatusMsg::ZoomOut), d),
        kit::with_id(
            "zoom-trigger",
            chip_toggle(
                pct,
                None,
                zoom_open,
                Message::Ui(UiMsg::ToggleControlsPopover(ControlsPopover::Zoom)),
                d,
            )
        ),
        compact_icon_btn("plus", false, Message::Status(StatusMsg::ZoomIn), d),
        zoom_fence,
        chip_toggle(
            "Fit",
            Some("arrows-out"),
            false,
            Message::Status(StatusMsg::CenterFit),
            d,
        ),
    ]
    .spacing(SPACE_1)
    .align_y(Alignment::Center)
    .into()
}

fn snap_group<'a>(app: &'a App, d: Density, wide_display: bool) -> Element<'a, Message> {
    let pitch_open = app.ui.controls_popover == Some(ControlsPopover::Snap);
    let show_open = app.view.filter_open;
    let dim_label = if !app.view.dimensions {
        "Dims: Off"
    } else if app.view.dimension_placement == DimensionPlacement::Out {
        "Dims: Out"
    } else {
        "Dims: In"
    };

    row![
        chip_toggle(
            "Grid",
            Some("grid-four"),
            app.view.grid,
            Message::Status(StatusMsg::ToggleGrid),
            d,
        ),
        kit::with_id(
            "rulers",
            chip_toggle(
                "Ruler",
                Some("ruler"),
                app.view.rulers,
                Message::Ui(UiMsg::ToggleRulers),
                d,
            ),
        ),
        chip_toggle(
            "Snap",
            Some("magnet"),
            app.view.snap,
            Message::Status(StatusMsg::ToggleSnap),
            d,
        ),
        kit::with_id(
            "pitch-trigger",
            chip_toggle(
                app.view.pitch_label(),
                None,
                pitch_open || app.view.area_snap,
                Message::Ui(UiMsg::ToggleControlsPopover(ControlsPopover::Snap)),
                d,
            )
        ),
        kit::with_id(
            "display-trigger",
            chip_toggle(
                if wide_display { "Display" } else { "Show" },
                Some("funnel"),
                show_open,
                Message::Status(StatusMsg::ToggleFilter),
                d,
            )
        ),
        chip_toggle(
            dim_label,
            None,
            app.view.dimensions,
            Message::Status(StatusMsg::CycleDimensions),
            d,
        ),
    ]
    .spacing(SPACE_1)
    .align_y(Alignment::Center)
    .into()
}

fn north_chip<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let deg = format!("{}°", app.pages.page().north_angle.round() as i64);
    let open = app.ui.controls_popover == Some(ControlsPopover::North);
    kit::with_id(
        "north-trigger",
        chip_toggle(
            deg,
            Some("compass"),
            open,
            Message::Ui(UiMsg::ToggleControlsPopover(ControlsPopover::North)),
            d,
        ),
    )
}

fn underlay_chip<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let label = app.pages.underlay_label();
    let active = label != "Underlay: None";
    let open = app.ui.controls_popover == Some(ControlsPopover::Underlay);
    kit::with_id(
        "underlay-trigger",
        chip_toggle(
            label,
            Some("files"),
            active || open,
            Message::Ui(UiMsg::ToggleControlsPopover(ControlsPopover::Underlay)),
            d,
        ),
    )
}

// ---------------------------------------------------------------------------
// Popovers
// ---------------------------------------------------------------------------

fn zoom_popover<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let pct = (app.view.zoom_percent() as f64).clamp(10.0, 500.0);
    let scale_val = app
        .scale_edit
        .clone()
        .unwrap_or_else(|| crate::view_state::js_number(app.view.drawing_scale));

    let slider_row = row![
        text("10%")
            .font(BARLOW)
            .size(TEXT_11)
            .color(tokens::muted()),
        slider(10.0..=500.0, pct, |v| {
            Message::Status(StatusMsg::ZoomSlider(v))
        })
        .style(kit::slider_style)
        .width(Length::Fill),
        text("500%")
            .font(BARLOW)
            .size(TEXT_11)
            .color(tokens::muted()),
    ]
    .spacing(SPACE_1)
    .align_y(Alignment::Center);

    let scale_input = text_input("10", &scale_val)
        .on_input(|s| Message::Status(StatusMsg::ScaleEdit(s)))
        .on_submit(Message::Status(StatusMsg::ScaleSubmit))
        .size(TEXT_12)
        .font(BARLOW_MEDIUM)
        .padding([4, 8])
        .width(Length::Fixed(64.0))
        .style(input_style);

    let scale_row = row![
        text("Scale  1 :")
            .font(BARLOW_MEDIUM)
            .size(TEXT_12)
            .color(tokens::text()),
        scale_input,
        kit::text_button("Apply", Some(Message::Status(StatusMsg::ScaleSubmit)), d),
    ]
    .spacing(SPACE_1)
    .align_y(Alignment::Center);

    let body = column![
        row![
            text("Zoom & Scale")
                .font(BARLOW_SEMIBOLD)
                .size(TEXT_13)
                .color(tokens::text()),
            Space::new().width(Length::Fill),
            text(format!("{}%", app.view.zoom_percent()))
                .font(BSC_SEMIBOLD)
                .size(TEXT_13)
                .color(tokens::accent()),
        ]
        .align_y(Alignment::Center),
        slider_row,
        kit::divider(),
        scale_row,
    ]
    .spacing(SPACE_2)
    .width(Length::Fixed(240.0));

    kit::popover(body, RADIUS_DIALOG)
}

fn snap_popover<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let mut pitches = row![].spacing(SPACE_1);
    for (label, value) in PITCHES {
        let active = (app.view.area_snap_size - value).abs() < 1e-6;
        pitches = pitches.push(kit::chip(
            label,
            active,
            Some(Message::Status(StatusMsg::Pitch(PitchOption {
                label,
                value,
            }))),
            d,
        ));
    }

    let area_snap = checkbox(app.view.area_snap)
        .label("Area snap")
        .on_toggle(|_| Message::Status(StatusMsg::ToggleAreaSnap))
        .size(16)
        .text_size(TEXT_12);

    let current_angle = app.drawing.options.ortho_angle;
    let mut angles = row![].spacing(SPACE_1);
    for &deg in ANGLE_STEPS {
        let label = if deg == 0.0 {
            "Off".to_string()
        } else {
            format!("{}°", deg as i64)
        };
        let active = (current_angle - deg).abs() < 0.01;
        angles = angles.push(kit::chip(
            label,
            active,
            Some(Message::Ui(UiMsg::SetAngleStep(deg))),
            d,
        ));
    }

    let body = column![
        text("Snap Pitch")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_12)
            .color(tokens::muted()),
        pitches,
        area_snap,
        kit::divider(),
        text("Angle Step")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_12)
            .color(tokens::muted()),
        angles,
    ]
    .spacing(SPACE_2)
    .width(Length::Fixed(250.0));

    kit::popover(body, RADIUS_DIALOG)
}

fn show_popover<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let mut list = Column::new().spacing(SPACE_1);
    for (i, &(_, label)) in FILTERS.iter().enumerate() {
        list = list.push(
            checkbox(app.view.filters[i])
                .label(label)
                .on_toggle(move |_| Message::Status(StatusMsg::Filter(i)))
                .size(16)
                .text_size(TEXT_12),
        );
    }

    let units = &app.drawing.options.units;
    let formats = kit::segmented(
        [("Decimal feet", false), ("Feet and inches", true)]
            .into_iter()
            .map(|(label, feet_and_inches)| kit::Segment {
                label,
                selected: !units.metric && units.feet_and_inches == feet_and_inches,
                focused: false,
                on_press: Some(Message::Status(StatusMsg::LengthFormat { feet_and_inches })),
            })
            .collect(),
        d,
    );
    let mut body = column![
        text("Show in sketch")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_13)
            .color(tokens::text()),
        kit::divider(),
        list,
        kit::divider(),
        text("Length format")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_13)
            .color(tokens::text()),
        formats,
    ]
    .spacing(SPACE_2)
    .width(Length::Fixed(224.0));

    if app.pages.len() > 1 {
        let current = app.pages.underlay_label();
        let mut underlay = Column::new().spacing(SPACE_1);
        for (idx, label) in app.pages.underlay_options() {
            underlay = underlay.push(kit::list_row_owned(
                kit::OwnedListRowProps {
                    swatch: None,
                    title: label.clone(),
                    value: None,
                    selected: current == label,
                    flagged: false,
                    focused: false,
                    on_press: Some(Message::Status(StatusMsg::Underlay(idx))),
                },
                d,
            ));
        }
        body = body
            .push(kit::divider())
            .push(
                text("Underlay page")
                    .font(BARLOW_SEMIBOLD)
                    .size(TEXT_13)
                    .color(tokens::text()),
            )
            .push(underlay);
    }

    kit::popover(body, RADIUS_DIALOG)
}

fn north_popover<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let input = text_input("0", &app.ui.north_draft)
        .id("north-angle-input")
        .on_input(|s| Message::Ui(UiMsg::NorthEdit(s)))
        .on_submit(Message::Ui(UiMsg::NorthSubmit))
        .size(TEXT_12)
        .font(BARLOW_MEDIUM)
        .padding([4, 8])
        .width(Length::Fixed(72.0))
        .style(input_style);

    let body = column![
        text("North angle (°)")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_12)
            .color(tokens::text()),
        row![
            input,
            kit::primary_button("Set", Some(Message::Ui(UiMsg::NorthSubmit)), d),
        ]
        .spacing(SPACE_1)
        .align_y(Alignment::Center),
    ]
    .spacing(SPACE_2)
    .width(Length::Fixed(164.0));

    kit::popover(body, RADIUS_DIALOG)
}

fn underlay_popover<'a>(app: &'a App, d: Density) -> Element<'a, Message> {
    let current = app.pages.underlay_label();
    let options = app.pages.underlay_options();
    // Leave room for the row padding and scrollbar. Grow only for extra page digits.
    let extra_digits = app.pages.len().to_string().len().saturating_sub(1);
    let menu_width = 136.0 + 8.0 * extra_digits as f32;
    let mut col = Column::new().spacing(SPACE_1).width(Length::Fill);
    for (idx, label) in options {
        let selected = current == label;
        col = col.push(kit::list_row_owned(
            kit::OwnedListRowProps {
                swatch: None,
                title: label,
                value: None,
                selected,
                flagged: false,
                focused: false,
                on_press: Some(Message::Status(StatusMsg::Underlay(idx))),
            },
            d,
        ));
    }

    let scroll = scrollable(container(col).padding(Padding {
        right: 10.0,
        ..Padding::ZERO
    }))
    .direction(Direction::Vertical(
        Scrollbar::new().width(5).scroller_width(5),
    ))
    .height(Length::Shrink);

    let body = column![
        text("Underlay page")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_12)
            .color(tokens::text()),
        scroll,
    ]
    .spacing(SPACE_2)
    .width(Length::Fixed(menu_width));

    kit::popover(body, RADIUS_DIALOG)
}

fn minimap_card<'a>(handle: &image::Handle, sc: SizeClass) -> Element<'a, Message> {
    let w = if matches!(sc, SizeClass::Compact) {
        156.0
    } else {
        220.0
    };
    let close = button(
        container(icons::mono("x", 12.0, tokens::on_accent()))
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .padding(0)
    .on_press(Message::MiniMapClose)
    .style(|_, _| button::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.65))),
        border: Border {
            radius: RADIUS_CONTROL.into(),
            ..Border::default()
        },
        ..button::Style::default()
    });

    let card = container(iced::widget::stack![
        image(handle.clone())
            .width(Length::Fill)
            .content_fit(iced::ContentFit::Contain),
        container(close)
            .width(Length::Fill)
            .align_x(Alignment::End)
            .padding(2),
    ])
    .width(Length::Fixed(w))
    .padding(SPACE_1)
    .style(|_| container::Style {
        background: Some(Background::Color(tokens::panel())),
        border: Border {
            color: tokens::rule(),
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        shadow: tokens::floating_shadow(),
        ..container::Style::default()
    });

    opaque(card)
}

// ---------------------------------------------------------------------------
// Shared chrome widgets
// ---------------------------------------------------------------------------

fn pill_surface<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    opaque(
        container(content)
            .padding(Padding {
                top: 3.0,
                right: 4.0,
                bottom: 3.0,
                left: 4.0,
            })
            .style(|_| container::Style {
                background: Some(Background::Color(tokens::bar())),
                border: Border {
                    color: tokens::rule(),
                    width: 1.0,
                    radius: RADIUS_DIALOG.into(),
                },
                shadow: tokens::floating_shadow(),
                ..container::Style::default()
            }),
    )
}

/// A long zoom percentage, pitch, or underlay name may scroll within its own
/// lane, but can never grow into an adjacent control or the tool tray.
fn bounded_pill<'a>(
    content: Element<'a, Message>,
    max_width: f32,
    id: &'static str,
) -> Element<'a, Message> {
    pill_surface(
        container(
            scrollable(content)
                .id(id)
                .direction(Direction::Horizontal(
                    Scrollbar::new().width(0).scroller_width(0),
                ))
                .width(Length::Shrink),
        )
        .max_width((max_width - 8.0).max(1.0))
        .into(),
    )
}

fn chip_toggle<'a>(
    label: impl Into<String>,
    icon_name: Option<&str>,
    active: bool,
    on_press: Message,
    d: Density,
) -> Element<'a, Message> {
    let fg = if active {
        tokens::accent()
    } else {
        tokens::text()
    };
    let h = if matches!(d, Density::Touch) {
        32.0
    } else {
        26.0
    };
    let mut r = row![].spacing(SPACE_1).align_y(Alignment::Center);
    if let Some(icon) = icon_name {
        r = r.push(if active {
            icons::mono(icon, 13.0, fg)
        } else {
            icons::tinted(icon, false, 13.0, fg)
        });
    }
    r = r.push(
        text(label.into())
            .font(if active {
                BARLOW_SEMIBOLD
            } else {
                BARLOW_MEDIUM
            })
            .size(TEXT_12)
            .color(fg),
    );
    button(
        container(r)
            .height(Length::Fixed(h))
            .padding([0, 7])
            .align_y(Alignment::Center)
            .align_x(Alignment::Center),
    )
    .padding(0)
    .on_press(on_press)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if active {
                tokens::accent_soft()
            } else if hovered {
                tokens::hover()
            } else {
                Color::TRANSPARENT
            })),
            text_color: fg,
            border: Border {
                color: if active {
                    tokens::accent()
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: RADIUS_CONTROL.into(),
            },
            ..button::Style::default()
        }
    })
    .into()
}

fn compact_icon_btn<'a>(
    icon_name: &str,
    active: bool,
    on_press: Message,
    d: Density,
) -> Element<'a, Message> {
    let fg = if active {
        tokens::accent()
    } else {
        tokens::text()
    };
    let size = if matches!(d, Density::Touch) {
        32.0
    } else {
        26.0
    };
    button(
        container(if active {
            icons::mono(icon_name, 16.0, fg)
        } else {
            icons::tinted(icon_name, false, 16.0, fg)
        })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .padding(0)
    .on_press(on_press)
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if active {
                tokens::accent_soft()
            } else if hovered {
                tokens::hover()
            } else {
                Color::TRANSPARENT
            })),
            border: Border {
                radius: RADIUS_CONTROL.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    })
    .into()
}

fn input_style(_: &iced::Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(tokens::input_bg()),
        border: Border {
            color: if focused {
                tokens::accent()
            } else {
                tokens::rule()
            },
            width: if focused { FOCUS_RING_WIDTH } else { 1.0 },
            radius: RADIUS_CONTROL.into(),
        },
        icon: tokens::muted(),
        placeholder: tokens::muted(),
        value: tokens::text(),
        selection: tokens::accent_soft(),
    }
}
