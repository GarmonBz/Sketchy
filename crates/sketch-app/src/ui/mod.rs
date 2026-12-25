//! Next-generation Sketch Rust interface shell (`SKETCH_UI=next`).

pub mod chooser;
pub mod commands;
pub mod controls;
pub mod dialogs;
pub mod fonts;
pub mod gallery;
pub mod insert;
pub mod inspector;
pub mod kit;
pub mod layout;
pub mod ledger;
pub mod menu;
pub mod pad;
#[cfg(windows)]
pub mod report_review;
pub mod start;
pub mod symbol_library;
pub mod tape;
pub mod tokens;
pub mod topbar;
pub mod tray;
pub mod type_editor;

use iced::widget::Stack;
use iced::{Element, Length, Point};
use sketch_core::model::WallType;

use crate::drawing::WallShape;
use crate::ui::layout::SizeClass;
use crate::ui::ledger::LedgerView;
use crate::ui::menu::MenuSub;
use crate::ui::tokens::Density;
use crate::ui::tray::{DrawerTab, TrayTool};
use crate::view_state::CurveMode;
use crate::{App, Message};

/// Presentational messages specific to the Next shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsPopover {
    Zoom,
    Snap,
    North,
    Underlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadPopover {
    Diagonals,
    More,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Noop,
    SetDensity(Density),
    SetGallery(bool),
    GalleryInput(String),
    ToggleLedger,
    ToggleInspector,
    ToggleRulers,
    OpenLedger(bool),
    OpenInspector(bool),
    CloseOverlays,
    TouchDetected,
    ToggleMenu,
    CloseMenu,
    OpenSelectByType,
    MenuSub(Option<MenuSub>),
    MenuQuery(String),
    MenuMove(i32),
    /// Left (-1) closes an open fly-out; Right (+1) opens the focused row's.
    MenuSwitchGroup(i32),
    MenuEnter,
    MenuRunId(&'static str),
    MenuRunRecent(usize),
    MenuClearRecent,
    PromptRenameDocument,
    PromptRenamePage(usize),
    TogglePageMenu(Option<usize>),
    PageMoveFirst(usize),
    PageMoveLast(usize),
    ToggleExportMenu,
    TogglePreferExportPrimary,
    ToggleTrayFlyout(Option<TrayTool>),
    /// Narrow-Window labeled More overflow menu (700..823 px).
    ToggleOverflowMenu,
    OverflowTool(TrayTool),
    TrayScrolled(f32),
    TrayWallShape(WallType, WallShape),
    OpenDrawer(Option<DrawerTab>),
    ToggleDrawerPin,
    ToggleControlsPopover(ControlsPopover),
    NorthEdit(String),
    NorthSubmit,
    SetAngleStep(f64),
    MeasureFinish,
    MeasureClose,
    MeasureUndo,
    MeasureClear,
    MeasureCopy,
    SetLedgerView(LedgerView),
    /// Opens / folds the Layers section under the area rows.
    ToggleLedgerLayers,
    ToggleLedgerMenu,
    TypeFilterChanged(String),
    LedgerResizeStart,
    LedgerResizeReset,
    LedgerHandleHover(bool),
    InspectorAdjustImage,
    SetWallLineStyle(&'static str),
    SetWallCurveMode(CurveMode),
    WallBowStep(f64),
    ToggleSelectedDimensions,
    SetAreaSubtractTarget(Option<i64>),
    SelectWall(i64),
    ChainSideFlip,
    ChainOffsetStep(f64),
    ChainToggleOverall,
    TouchTooltip(String),
    ToggleSelectMore,
    PadArrow(u8),
    PadTurn(bool),
    PadPen,
    PadLaser,
    PadPopover(Option<PadPopover>),
    PadDragStart,
    HardwareKeyPressed,
    TypeEditor(type_editor::Msg),
    SymbolLibrary(symbol_library::Msg),
    Start(start::Msg),
}

/// Presentational state for the Next shell.
#[derive(Debug)]
pub struct UiState {
    pub density: Density,
    /// The window sits inside another program's window.
    pub docked: bool,
    /// A second look at whether it does is on its way.
    pub docked_check_waits: bool,
    pub gallery: bool,
    pub gallery_input: String,
    pub ledger_open: bool,
    pub ledger_view: LedgerView,
    /// The Layers section under the area rows starts folded: only layers
    /// holding no area are listed there, so the areas stay the list.
    pub ledger_layers_open: bool,
    pub ledger_width: Option<f32>,
    pub ledger_resizing: bool,
    pub ledger_handle_hover: bool,
    pub ledger_menu: bool,
    pub type_filter: String,
    pub inspector_open: bool,
    pub inspector_image_adjust: bool,
    pub inspector_area_id: Option<i64>,
    pub touch_seen: bool,
    pub menu_open: bool,
    pub menu_sub: Option<MenuSub>,
    /// The Menu's search text; non-empty lists matching commands instead.
    pub menu_query: String,
    pub menu_row: usize,
    pub page_menu: Option<usize>,
    pub export_menu: bool,
    pub prefer_export_primary: bool,
    pub tray_flyout: Option<TrayTool>,
    pub overflow_menu: bool,
    pub tray_scroll_x: f32,
    pub drawer: Option<DrawerTab>,
    pub drawer_pinned: bool,
    pub controls_popover: Option<ControlsPopover>,
    pub north_draft: String,
    pub select_more: bool,
    pub pad_pos: Option<Point>,
    pub pad_dragging: bool,
    pub pad_drag_last: Option<Point>,
    pub pad_popover: Option<PadPopover>,
    pub pad_user_hidden: bool,
    pub pad_hidden_by_key: bool,
    pub pad_manual: bool,
    pub type_editor: type_editor::TypeEditor,
    pub symbol_library: symbol_library::SymbolLibraryState,
    pub start: start::StartState,
}

impl Default for UiState {
    fn default() -> Self {
        let gallery = std::env::var("SKETCH_UI_GALLERY")
            .map(|v| matches!(v.trim(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);
        Self {
            density: Density::Comfortable,
            docked: false,
            docked_check_waits: false,
            gallery,
            gallery_input: "24'-6\"".to_owned(),
            ledger_open: false,
            ledger_view: LedgerView::Drawn,
            ledger_layers_open: false,
            ledger_width: None,
            ledger_resizing: false,
            ledger_handle_hover: false,
            ledger_menu: false,
            type_filter: String::new(),
            inspector_open: false,
            inspector_image_adjust: false,
            inspector_area_id: None,
            touch_seen: false,
            menu_open: false,
            menu_sub: None,
            menu_query: String::new(),
            menu_row: 0,
            page_menu: None,
            export_menu: false,
            prefer_export_primary: false,
            tray_flyout: None,
            overflow_menu: false,
            tray_scroll_x: 0.0,
            drawer: None,
            drawer_pinned: false,
            controls_popover: None,
            north_draft: String::new(),
            select_more: false,
            pad_pos: None,
            pad_dragging: false,
            pad_drag_last: None,
            pad_popover: None,
            pad_user_hidden: false,
            pad_hidden_by_key: false,
            pad_manual: false,
            type_editor: type_editor::TypeEditor::default(),
            symbol_library: symbol_library::SymbolLibraryState::default(),
            start: start::StartState::default(),
        }
    }
}

impl UiState {
    /// True when any Next shell overlay (menu, slide-over, or sheet) is open.
    pub fn has_open_overlays(&self) -> bool {
        self.ledger_open
            || self.ledger_menu
            || self.inspector_open
            || self.menu_open
            || self.page_menu.is_some()
            || self.export_menu
            || self.tray_flyout.is_some()
            || self.overflow_menu
            || (self.drawer.is_some() && !self.drawer_pinned)
            || self.controls_popover.is_some()
            || self.pad_popover.is_some()
            || self.type_editor.open
            || self.symbol_library.open
            || self.start.open
    }

    /// Closes all transient Next shell overlays (menus, popovers, sheets, modals).
    pub fn close_all(&mut self) {
        self.ledger_open = false;
        self.ledger_menu = false;
        self.inspector_open = false;
        self.inspector_image_adjust = false;
        self.menu_open = false;
        self.menu_sub = None;
        self.page_menu = None;
        self.export_menu = false;
        self.tray_flyout = None;
        self.overflow_menu = false;
        self.close_unpinned_drawer();
        self.controls_popover = None;
        self.pad_popover = None;
        self.type_editor.close();
        self.symbol_library.open = false;
        self.symbol_library.medium_editor_open = false;
        self.start.open = false;
    }

    /// Closes the Insert drawer on the user's behalf. A pinned one stays until
    /// they close it themselves.
    pub fn close_unpinned_drawer(&mut self) {
        if !self.drawer_pinned {
            self.drawer = None;
        }
    }

    /// True when the bottom sheet adds height in Compact (`< 700px`).
    pub fn compact_bottom_open(&self) -> bool {
        self.ledger_open || self.inspector_open
    }
}

fn drawing_overlays<'a>(app: &'a App) -> Vec<Element<'a, Message>> {
    let mut out = Vec::new();
    if let Some(viewing) = &app.viewing_revision {
        let read_only = app.current_file.as_ref().is_some_and(|f| f.read_only);
        out.push(crate::versions::banner(viewing, read_only));
    }
    if app.dock.open && app.dock.active == crate::dock::DockTab::Versions {
        if let Some(rows) = &app.dock.versions {
            let viewing = app.viewing_revision.as_ref().map(|v| v.id.as_str());
            let panel = iced::widget::container(crate::versions::panel(rows, viewing))
                .width(280)
                .height(iced::Length::Fill)
                .padding(10)
                .style(|_| iced::widget::container::Style {
                    background: Some(crate::theme::bg_panel().into()),
                    border: iced::Border {
                        color: crate::theme::border(),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..iced::widget::container::Style::default()
                });
            out.push(
                iced::widget::row![
                    iced::widget::Space::new().width(iced::Length::Fill),
                    iced::widget::container(panel)
                        .padding(12)
                        .height(iced::Length::Fill),
                ]
                .width(iced::Length::Fill)
                .height(iced::Length::Fill)
                .into(),
            );
        }
    }
    out.push(controls::bars_layer(app));
    if let Some(strip) = tape::layer(app) {
        out.push(strip);
    }
    out
}

/// Root view for `Shell::Next`.
pub fn view(app: &App) -> Element<'_, Message> {
    if app.ui.gallery {
        return gallery::view(app);
    }

    let size_class = SizeClass::of(app.window_size.width);
    // Dialogs and menus over the workspace keep the chosen size.
    let chosen = app.ui.density;
    let d = layout::density(app);
    let has_inspector = inspector::is_available(app);

    let editing_symbol = app.symbol_edit_session.is_some();

    let chrome: Element<'_, Message> = match size_class {
        SizeClass::Wide => {
            let right_panel = if layout::pinned_insert_active(app) {
                insert::panel(app, d)
            } else if has_inspector {
                Some(inspector::panel(app, d, false))
            } else {
                None
            };
            let ledger_el = if editing_symbol {
                iced::widget::Space::new().width(0).height(0).into()
            } else {
                ledger::panel(app, size_class, d, false)
            };
            let resize_el = if editing_symbol {
                iced::widget::Space::new().width(0).height(0).into()
            } else {
                ledger::wide_resize_handle(app)
            };
            layout::wide_layout(
                topbar::top_bar(app, size_class, d, has_inspector),
                ledger_el,
                resize_el,
                if d == Density::Slim {
                    iced::widget::Space::new().into()
                } else {
                    controls::view_row(app, d)
                },
                layout::drawing_stack(app.canvas_element(), drawing_overlays(app)),
                right_panel,
                tray::dock_bar(app, d),
            )
        }
        SizeClass::Medium => {
            let ledger_slide = if app.ui.ledger_open && !editing_symbol {
                Some(ledger::panel(app, size_class, d, true))
            } else {
                None
            };
            let inspector_slide = if app.ui.inspector_open && has_inspector {
                Some(inspector::panel(app, d, true))
            } else {
                None
            };
            let tray_clearance = layout::DrawingChrome::for_app(app).tray_clearance();
            layout::medium_layout(
                topbar::top_bar(app, size_class, d, has_inspector),
                topbar::page_bar(app, size_class, d, has_inspector),
                layout::drawing_stack(app.canvas_element(), drawing_overlays(app)),
                ledger_slide,
                inspector_slide,
                tray_clearance,
            )
        }
        SizeClass::Compact => {
            let sheet = if app.ui.ledger_open && !editing_symbol {
                Some(ledger::panel(app, size_class, d, true))
            } else if app.ui.inspector_open && has_inspector {
                Some(inspector::panel(app, d, true))
            } else if app.touch_panel_open {
                Some(pad::compact_sheet(app))
            } else {
                None
            };
            layout::compact_layout(
                topbar::top_bar(app, size_class, d, has_inspector),
                topbar::page_bar(app, size_class, d, has_inspector),
                layout::drawing_stack(app.canvas_element(), drawing_overlays(app)),
                tray::compact_bar(app, d),
                sheet,
            )
        }
    };

    let root: Element<'_, Message> = Stack::with_children(
        std::iter::once(controls::with_popover(app, chrome))
            .chain(menu::layer(app).map(kit::isolate_operate))
            .chain(topbar::layer(app).map(kit::isolate_operate))
            .chain(ledger::layer(app).map(kit::isolate_operate))
            .chain(tray::layer(app).map(kit::isolate_operate))
            .chain(pad::layer(app).map(kit::isolate_operate))
            .chain(insert::layer(app).map(kit::isolate_operate))
            .chain(
                type_editor::layer(&app.ui.type_editor, app.window_size, size_class, chosen)
                    .map(kit::isolate_operate),
            )
            .chain(symbol_library::layer(app, size_class, chosen).map(kit::isolate_operate))
            .chain(start::layer(app, size_class, chosen).map(kit::isolate_operate))
            .chain(
                dialogs::layers(app, size_class, chosen)
                    .into_iter()
                    .map(kit::isolate_operate),
            )
            .chain(app.overlay_layers().into_iter().map(kit::isolate_operate)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into();

    app.wrap_event_tap(root)
}
