//! Responsive size classes, window region builders, and canvas geometry
//! for the Next shell (`docs/ui-redesign/01-design-spec.md` §4 & `02-architecture.md` §7).

use iced::widget::{column, container, mouse_area, row, Space, Stack};
use iced::{Alignment, Background, Color, Element, Length, Rectangle};

use crate::ui::tokens::{self, Density, SPACE_1, SPACE_2, SPACE_3};
use crate::ui::Msg;
use crate::{App, Message};

pub const WIDE_MIN: f32 = 1000.0;
pub const MEDIUM_MIN: f32 = 700.0;

pub const PAGE_BAR_H: f32 = 44.0;
pub const SLIDE_OVER_W: f32 = 280.0;
pub const COMPACT_SHEET_H: f32 = 360.0;

/// Wide desktop workspace metrics in logical pixels (Sketchie 0.5).
pub const DOC_BAR_H: f32 = 56.0;
pub const VIEW_ROW_H: f32 = 48.0;
pub const DOCK_H: f32 = 78.0;

/// Height of the Wide document bar.
pub const fn doc_bar_h(d: Density) -> f32 {
    match d {
        Density::Slim => 36.0,
        _ => DOC_BAR_H,
    }
}

/// Height of the Wide view row. Slim has its controls in the document bar.
pub const fn view_row_h(d: Density) -> f32 {
    match d {
        Density::Slim => 0.0,
        _ => VIEW_ROW_H,
    }
}

/// Height of the Wide tool dock.
pub const fn dock_h(d: Density) -> f32 {
    match d {
        Density::Slim => 40.0,
        _ => DOCK_H,
    }
}

/// The size the workspace is drawn at: the chosen one, or Slim while the
/// window sits inside another program's and is wide enough for the full
/// layout. Touch keeps its large targets.
pub fn density(app: &App) -> Density {
    let slim = app.ui.docked
        && app.ui.density == Density::Comfortable
        && SizeClass::of(app.window_size.width) == SizeClass::Wide;
    if slim {
        Density::Slim
    } else {
        app.ui.density
    }
}

/// Width of the Wide docked Areas panel.
pub fn areas_width(app: &App) -> f32 {
    let least = density(app).ledger_w();
    app.ui.ledger_width.map_or(least, |w| w.max(least))
}
pub const PINNED_INSERT_W: f32 = 408.0;

/// Bounds shared by the tray, drawing controls, and their popovers. Side lanes
/// are capped (and scroll if necessary), so labels cannot spill into the tray.
pub const CHROME_INSET: f32 = SPACE_3;
pub const CHROME_GAP: f32 = SPACE_3;
pub const CONTROL_LANE_W: f32 = 320.0;
pub const SNAP_LANE_W: f32 = 420.0;
pub const TRAY_GAP: f32 = 4.0;
pub const TRAY_PAD: f32 = SPACE_1 + 2.0;

#[derive(Debug, Clone, Copy)]
pub struct DrawingChrome {
    pub controls_at_top: bool,
    pub tray_width: f32,
    pub tray_height: f32,
    pub zoom_width: f32,
    pub snap_width: f32,
    pub control_height: f32,
    pub touch_footer: bool,
}

impl DrawingChrome {
    pub fn for_app(app: &App) -> Self {
        Self::new(
            canvas_rect(app).width,
            SizeClass::of(app.window_size.width),
            density(app),
            super::tray::TrayTool::ALL.len(),
        )
    }

    pub fn new(canvas_width: f32, class: SizeClass, density: Density, tool_count: usize) -> Self {
        let available = (canvas_width - CHROME_INSET * 2.0).max(1.0);
        let (tile_w, tile_h) = density.tray_button();
        let natural = tool_count as f32 * tile_w
            + tool_count.saturating_sub(1) as f32 * TRAY_GAP
            + TRAY_PAD * 2.0
            + super::tray::active_extra(density);
        // Wide has a dedicated full-width tool dock under the workspace, so
        // controls never move between top and bottom depending on spare width.
        let controls_at_top = class != SizeClass::Wide;
        let tray_width = if class == SizeClass::Wide {
            natural
        } else {
            natural.min(available)
        };
        Self {
            controls_at_top,
            tray_width,
            tray_height: tile_h + TRAY_PAD * 2.0,
            // Leave a separate lane for North on the first top row.
            zoom_width: CONTROL_LANE_W.min((available - 76.0 - CHROME_GAP).max(1.0)),
            snap_width: if controls_at_top {
                SNAP_LANE_W.min(available)
            } else {
                CONTROL_LANE_W.min(available)
            },
            control_height: if density == Density::Touch {
                38.0
            } else {
                32.0
            },
            touch_footer: density == Density::Touch && class != SizeClass::Compact,
        }
    }

    pub fn tray_clearance(self) -> f32 {
        CHROME_INSET
            + self.tray_height
            + CHROME_GAP
            + if self.touch_footer {
                self.control_height + SPACE_2
            } else {
                0.0
            }
    }
}

/// Layout bucket selected on every window resize from logical window width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeClass {
    /// `>= 1000px`: desktop, landscape tablet, and beside the Appraisal
    /// Workbench's side menu on a 1280 px wide screen.
    Wide,
    /// `700..999px`: portrait tablet and narrow desktop window.
    Medium,
    /// `< 700px`: phone.
    Compact,
}

impl SizeClass {
    pub fn of(width: f32) -> Self {
        if width >= WIDE_MIN {
            SizeClass::Wide
        } else if width >= MEDIUM_MIN {
            SizeClass::Medium
        } else {
            SizeClass::Compact
        }
    }
}

/// True when the pinned Insert browser occupies the Wide right-panel slot.
pub fn pinned_insert_active(app: &App) -> bool {
    app.symbol_edit_session.is_none() && app.ui.drawer.is_some() && app.ui.drawer_pinned
}

/// Width of the Wide right-hand panel: pinned Insert, then Inspector, else 0.
pub fn wide_right_panel_width(app: &App) -> f32 {
    if app.symbol_edit_session.is_some() {
        return 0.0;
    }
    if pinned_insert_active(app) {
        PINNED_INSERT_W
    } else if super::inspector::is_available(app) {
        density(app).inspector_w()
    } else {
        0.0
    }
}

/// Logical window rectangle occupied by the drawing canvas widget.
pub fn canvas_rect(app: &App) -> Rectangle {
    canvas_rect_next_with_right(
        app.window_size.width,
        app.window_size.height,
        density(app),
        if app.symbol_edit_session.is_some() {
            0.0
        } else {
            areas_width(app)
        },
        wide_right_panel_width(app),
        (app.ui.compact_bottom_open() && app.symbol_edit_session.is_none()) || app.touch_panel_open,
    )
}

/// Canvas widget with an explicit Wide right-panel width.
pub fn canvas_rect_next_with_right(
    window_w: f32,
    window_h: f32,
    density: tokens::Density,
    ledger_w: f32,
    right_w: f32,
    compact_sheet_open: bool,
) -> Rectangle {
    let bar_h = density.bar_h();
    match SizeClass::of(window_w) {
        SizeClass::Wide => {
            let x = ledger_w.clamp(0.0, window_w.max(0.0));
            let y = doc_bar_h(density) + view_row_h(density);
            let dock_top = (window_h - dock_h(density)).max(y);
            let bottom = dock_top;
            let right = right_w.clamp(0.0, (window_w - x).max(0.0));
            Rectangle::new(
                iced::Point::new(x, y),
                iced::Size::new((window_w - x - right).max(0.0), (bottom - y).max(0.0)),
            )
        }
        SizeClass::Medium => {
            let y = bar_h + PAGE_BAR_H;
            Rectangle::new(
                iced::Point::new(0.0, y),
                iced::Size::new(window_w.max(0.0), (window_h - y).max(0.0)),
            )
        }
        SizeClass::Compact => {
            let top = bar_h + PAGE_BAR_H;
            let bottom = bar_h
                + if compact_sheet_open {
                    COMPACT_SHEET_H
                } else {
                    0.0
                };
            Rectangle::new(
                iced::Point::new(0.0, top),
                iced::Size::new(window_w.max(0.0), (window_h - top - bottom).max(0.0)),
            )
        }
    }
}

/// Pure geometric helper for Next canvas bounds (also unit-tested directly).
#[allow(dead_code)]
pub fn canvas_rect_next(
    window_w: f32,
    window_h: f32,
    density: tokens::Density,
    ledger_w: f32,
    inspector_visible: bool,
    compact_sheet_open: bool,
) -> Rectangle {
    let right = if inspector_visible {
        density.inspector_w()
    } else {
        0.0
    };
    canvas_rect_next_with_right(
        window_w,
        window_h,
        density,
        ledger_w,
        right,
        compact_sheet_open,
    )
}

/// Safe drawing area inside the canvas widget: rulers occupy the top and left
/// strips only, so the inset is subtracted once from the origin and once from
/// the usable width and height.
#[allow(dead_code)]
pub fn usable_drawing_rect(widget: Rectangle, rulers: bool) -> Rectangle {
    let inset = if rulers {
        crate::sketch_canvas::RULER_THICKNESS
    } else {
        0.0
    };
    Rectangle::new(
        iced::Point::new(widget.x + inset, widget.y + inset),
        iced::Size::new(
            (widget.width - inset).max(0.0),
            (widget.height - inset).max(0.0),
        ),
    )
}

#[allow(dead_code)]
pub fn usable_drawing(app: &App) -> Rectangle {
    usable_drawing_rect(canvas_rect(app), app.view.rulers)
}

/// Shared centre stack layering the canvas and floating drawing overlays (controls,
/// length strip, tool tray, Pad, insert drawer) without shrinking canvas coordinates.
pub fn drawing_stack<'a>(
    canvas: Element<'a, Message>,
    overlays: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    Stack::with_children(std::iter::once(canvas).chain(overlays))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Wide layout (`>= 1000px`): document bar over workspace (ledger, view row,
/// canvas, optional right panel) with a full-width tool dock.
pub fn wide_layout<'a>(
    topbar: Element<'a, Message>,
    ledger: Element<'a, Message>,
    ledger_resize: Element<'a, Message>,
    view_row: Element<'a, Message>,
    drawing: Element<'a, Message>,
    right_panel: Option<Element<'a, Message>>,
    dock: Element<'a, Message>,
) -> Element<'a, Message> {
    // Canvas text must obey the same boundary as the grid and walls.
    let drawing = container(drawing)
        .clip(true)
        .width(Length::Fill)
        .height(Length::Fill);
    let mut body = row![drawing].width(Length::Fill).height(Length::Fill);
    if let Some(panel) = right_panel {
        body = body.push(panel);
    }
    let main = column![view_row, body]
        .width(Length::Fill)
        .height(Length::Fill);
    let workspace_row = row![ledger, main].width(Length::Fill).height(Length::Fill);
    let workspace = Stack::with_children([workspace_row.into(), ledger_resize])
        .width(Length::Fill)
        .height(Length::Fill);
    column![topbar, workspace, dock]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Medium layout (`700..999px`): two-row header + full-width drawing with left/right slide-overs.
pub fn medium_layout<'a>(
    topbar: Element<'a, Message>,
    pagebar: Element<'a, Message>,
    drawing: Element<'a, Message>,
    ledger_slide: Option<Element<'a, Message>>,
    inspector_slide: Option<Element<'a, Message>>,
    tray_clearance: f32,
) -> Element<'a, Message> {
    let has_slide = ledger_slide.is_some() || inspector_slide.is_some();
    let mut layers: Vec<Element<'a, Message>> = vec![drawing];

    if has_slide {
        let scrim = mouse_area(
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.25))),
                    ..container::Style::default()
                }),
        )
        .on_press(Message::Ui(Msg::CloseOverlays));
        layers.push(scrim.into());
    }

    if ledger_slide.is_some() || inspector_slide.is_some() {
        let mut slide_row = row![]
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Alignment::Start);
        if let Some(left) = ledger_slide {
            slide_row = slide_row.push(
                container(left)
                    .width(Length::Fixed(SLIDE_OVER_W))
                    .height(Length::Fill),
            );
        }
        slide_row = slide_row.push(Space::new().width(Length::Fill));
        if let Some(right) = inspector_slide {
            slide_row = slide_row.push(
                container(right)
                    .width(Length::Fixed(SLIDE_OVER_W))
                    .height(Length::Fill),
            );
        }
        // Leave bottom clearance so slide-overs never cover the floating tool tray.
        layers.push(
            container(slide_row)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(iced::Padding {
                    top: SPACE_2,
                    right: SPACE_2,
                    bottom: tray_clearance,
                    left: SPACE_2,
                })
                .into(),
        );
    }

    column![
        topbar,
        pagebar,
        Stack::with_children(layers)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Compact layout (`< 700px`): two-row header, drawing, fixed bottom toolbar, optional bottom sheet.
pub fn compact_layout<'a>(
    topbar: Element<'a, Message>,
    pagebar: Element<'a, Message>,
    drawing: Element<'a, Message>,
    toolbar: Element<'a, Message>,
    sheet_or_pad: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut col = column![topbar, pagebar, drawing, toolbar]
        .width(Length::Fill)
        .height(Length::Fill);
    if let Some(sheet) = sheet_or_pad {
        let framed = container(sheet)
            .width(Length::Fill)
            .height(Length::Fixed(COMPACT_SHEET_H));
        col = col.push(framed);
    }
    col.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tokens::Density;

    #[test]
    fn drawing_chrome_requires_room_for_both_side_lanes_and_all_tools() {
        let d = Density::Comfortable;
        let tools = super::super::tray::TrayTool::ALL.len();
        let natural =
            tools as f32 * d.tray_button().0 + (tools - 1) as f32 * TRAY_GAP + TRAY_PAD * 2.0;
        assert_eq!(natural, 800.0, "12 tools fit the 800 px Weide dock group");
        // Wide always keeps its fixed view row and full-width dock: it never
        // flips controls between top and bottom based on spare width.
        for canvas_w in [300.0, 636.0, 1012.0, 1400.0] {
            let chrome = DrawingChrome::new(canvas_w, SizeClass::Wide, d, tools);
            assert!(!chrome.controls_at_top);
            assert_eq!(chrome.tray_width, natural);
        }
        let touch = DrawingChrome::new(300.0, SizeClass::Wide, Density::Touch, tools);
        assert!(!touch.controls_at_top);
        assert_eq!(touch.tray_width, 872.0, "12 touch tools need 872 px");
        // Medium and Compact keep their overlay-based layout.
        assert!(DrawingChrome::new(800.0, SizeClass::Medium, d, tools).controls_at_top);
        assert!(DrawingChrome::new(372.0, SizeClass::Compact, d, tools).controls_at_top);
    }

    #[test]
    fn size_class_switches_at_exact_thresholds() {
        assert_eq!(SizeClass::of(372.0), SizeClass::Compact);
        assert_eq!(SizeClass::of(699.0), SizeClass::Compact);
        assert_eq!(SizeClass::of(700.0), SizeClass::Medium);
        assert_eq!(SizeClass::of(800.0), SizeClass::Medium);
        assert_eq!(SizeClass::of(999.0), SizeClass::Medium);
        assert_eq!(SizeClass::of(1000.0), SizeClass::Wide);
        assert_eq!(SizeClass::of(1280.0), SizeClass::Wide);
        assert_eq!(SizeClass::of(1400.0), SizeClass::Wide);
    }

    #[test]
    fn canvas_rect_matches_all_size_classes() {
        let r_wide = canvas_rect_next(
            1400.0,
            860.0,
            Density::Comfortable,
            Density::Comfortable.ledger_w(),
            false,
            false,
        );
        assert_eq!(
            r_wide,
            Rectangle::new(
                iced::Point::new(220.0, 104.0),
                iced::Size::new(1180.0, 678.0)
            )
        );

        let r_wide_resized =
            canvas_rect_next(1400.0, 860.0, Density::Comfortable, 340.0, false, false);
        assert_eq!(
            r_wide_resized,
            Rectangle::new(
                iced::Point::new(340.0, 104.0),
                iced::Size::new(1060.0, 678.0)
            )
        );

        let r_wide_insp = canvas_rect_next(
            1400.0,
            860.0,
            Density::Comfortable,
            Density::Comfortable.ledger_w(),
            true,
            false,
        );
        assert_eq!(
            r_wide_insp,
            Rectangle::new(
                iced::Point::new(220.0, 104.0),
                iced::Size::new(900.0, 678.0)
            )
        );

        let r_wide_touch = canvas_rect_next(
            1280.0,
            800.0,
            Density::Touch,
            Density::Touch.ledger_w(),
            false,
            false,
        );
        assert_eq!(
            r_wide_touch,
            Rectangle::new(
                iced::Point::new(220.0, 104.0),
                iced::Size::new(1060.0, 618.0)
            )
        );

        let r_med = canvas_rect_next(800.0, 1280.0, Density::Touch, 300.0, true, false);
        assert_eq!(
            r_med,
            Rectangle::new(iced::Point::new(0.0, 100.0), iced::Size::new(800.0, 1180.0))
        );

        let r_cmp = canvas_rect_next(372.0, 800.0, Density::Touch, 300.0, false, false);
        assert_eq!(
            r_cmp,
            Rectangle::new(iced::Point::new(0.0, 100.0), iced::Size::new(372.0, 644.0))
        );

        let r_cmp_sheet = canvas_rect_next(372.0, 800.0, Density::Touch, 300.0, false, true);
        assert_eq!(
            r_cmp_sheet,
            Rectangle::new(iced::Point::new(0.0, 100.0), iced::Size::new(372.0, 284.0))
        );
    }

    #[test]
    fn sketchie_design_frames_match_widget_and_usable_drawing_rects() {
        let cases = [
            // (window_w, window_h, ledger_w, right_w, widget xywh, usable xywh)
            (
                1440.0,
                900.0,
                264.0,
                0.0,
                (264.0, 104.0, 1176.0, 718.0),
                (286.0, 126.0, 1154.0, 696.0),
            ),
            (
                1180.0,
                768.0,
                264.0,
                280.0,
                (264.0, 104.0, 636.0, 586.0),
                (286.0, 126.0, 614.0, 564.0),
            ),
            (
                1440.0,
                900.0,
                264.0,
                408.0,
                (264.0, 104.0, 768.0, 718.0),
                (286.0, 126.0, 746.0, 696.0),
            ),
        ];
        for (w, h, l, r, widget, usable) in cases {
            let rect = canvas_rect_next_with_right(w, h, Density::Comfortable, l, r, false);
            assert_eq!(
                rect,
                Rectangle::new(
                    iced::Point::new(widget.0, widget.1),
                    iced::Size::new(widget.2, widget.3)
                )
            );
            let safe = usable_drawing_rect(rect, true);
            assert_eq!(
                safe,
                Rectangle::new(
                    iced::Point::new(usable.0, usable.1),
                    iced::Size::new(usable.2, usable.3)
                )
            );
            // Ruler inset is subtracted once from the origin and once from
            // the usable size, never twice from the size.
            assert_eq!(safe.x + safe.width, rect.x + rect.width);
            assert_eq!(safe.y + safe.height, rect.y + rect.height);
        }
    }
}
