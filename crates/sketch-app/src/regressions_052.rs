use crate::context_menu::Action;
use crate::placed_symbol::PlacedSymbol;
use crate::ui::layout::{canvas_rect, DOCK_H};
use crate::{App, Message};

fn symbol(id: i64, rotation: f64) -> PlacedSymbol {
    serde_json::from_value(serde_json::json!({
        "id": id, "symbolType": "custom/door-swing-36-left",
        "x": 5.0, "y": 8.0, "rotation": rotation
    }))
    .unwrap()
}

#[test]
fn symbol_context_flips_mirror_rotated_geometry_and_undo() {
    use sketch_core::symbols::{world_corners, Bounds};
    let bounds = Bounds {
        min_x: 0.,
        min_y: 0.,
        max_x: 36.,
        max_y: 24.,
    };
    for action in [Action::FlipHorz, Action::FlipVert] {
        for rotation in [0., 37., 90., 180., 270.] {
            let (mut app, _) = App::boot(1.0);
            let original = symbol(1, rotation);
            app.drawing.symbols = vec![original.clone(), symbol(2, 17.)];
            app.selection.symbols.insert(1);
            let before = world_corners(bounds, original.x, original.y, rotation, 1., false);
            let _ = app.update(Message::ContextAction(action));
            let flipped = app.drawing.symbols[0].clone();
            let after = world_corners(
                bounds,
                flipped.x,
                flipped.y,
                flipped.rotation,
                1.,
                flipped.flip_h,
            );
            for (a, b) in before.into_iter().zip(after) {
                let (x, y) = match action {
                    Action::FlipHorz => (2. * original.x - a.x, a.y),
                    _ => (a.x, 2. * original.y - a.y),
                };
                assert!((b.x - x).abs() < 1e-9 && (b.y - y).abs() < 1e-9);
            }
            assert_eq!(app.drawing.symbols[1], symbol(2, 17.));
            let saved = app.build_save_model();
            let (mut reopened, _) = App::boot(1.0);
            let _ = reopened.apply_model(&saved, "Flipped symbol");
            assert_eq!(reopened.drawing.symbols[0], flipped);
            let _ = app.update(Message::Undo);
            assert_eq!(app.drawing.symbols[0], original);
        }
    }
}

#[test]
fn hosted_symbol_flips_keep_the_wall_attachment_and_chosen_side() {
    for action in [Action::FlipHorz, Action::FlipVert] {
        let (mut app, _) = App::boot(1.0);
        let mut placed = symbol(1, 37.);
        placed.wall_id = Some(8);
        placed.wall_fraction = Some(0.4);
        placed.wall_snap = sketch_core::symbols::WallSnap::Side;
        placed.wall_gap_width = 3.;
        placed.wall_side_explicit = true;
        app.drawing.lines.push(
            serde_json::from_value(serde_json::json!({
                "id": 8, "start": {"x": 1., "y": 9.},
                "end": {"x": 11., "y": 9. - 10. * 37_f64.to_radians().tan()}
            }))
            .unwrap(),
        );
        let wall = &app.drawing.lines[0];
        placed.x = wall.start.x + (wall.end.x - wall.start.x) * 0.4;
        placed.y = wall.start.y + (wall.end.y - wall.start.y) * 0.4;
        app.drawing.symbols.push(placed.clone());
        app.selection.symbols.insert(1);
        let _ = app.update(Message::ContextAction(action));
        let flipped = &app.drawing.symbols[0];
        assert!(flipped.flip_h);
        assert_eq!(flipped.wall_id, placed.wall_id);
        let wall = &app.drawing.lines[0];
        let (dx, dy) = (wall.end.x - wall.start.x, wall.end.y - wall.start.y);
        let fraction = ((flipped.x - wall.start.x) * dx + (flipped.y - wall.start.y) * dy)
            / (dx * dx + dy * dy);
        assert!((flipped.wall_fraction.unwrap() - fraction).abs() < 1e-9);
        assert_eq!(flipped.wall_gap_width, placed.wall_gap_width);
        assert_eq!(flipped.wall_side_flip, action == Action::FlipVert);
        assert!(flipped.wall_side_explicit);
        let rotation = flipped.rotation;
        crate::placed_symbol::refresh_hosted_symbols(
            &mut app.drawing.symbols,
            &Default::default(),
            &app.drawing.lines,
        );
        assert!((app.drawing.symbols[0].rotation - rotation).abs() < 1e-9);
        let _ = app.update(Message::Undo);
        assert_eq!(app.drawing.symbols[0], placed);
    }
}

#[test]
fn wide_canvas_reaches_the_tool_dock_without_a_status_row() {
    for density in [
        crate::ui::tokens::Density::Comfortable,
        crate::ui::tokens::Density::Touch,
    ] {
        let (mut app, _) = App::boot(1.0);
        app.window_size = iced::Size::new(1400., 860.);
        app.ui.density = density;
        let rect = canvas_rect(&app);
        assert_eq!(rect.y + rect.height, app.window_size.height - DOCK_H);
    }
}

#[test]
fn wide_dock_keeps_status_and_page_readable_without_using_canvas_height() {
    use crate::e2e_support::{harness_next_at, state, text_bounds};
    for (w, density) in [
        (1920., crate::ui::tokens::Density::Comfortable),
        (1100., crate::ui::tokens::Density::Touch),
    ] {
        let mut h = harness_next_at(iced::Size::new(w, 860.));
        h.send(Message::Ui(crate::ui::Msg::SetDensity(density)));
        h.screenshot_in("issues-24-25", &format!("dock-{w}-{density:?}"));
        let app = state(h);
        let dock_top = app.window_size.height - DOCK_H;
        let ready = text_bounds(&app, app.window_size, "Ready").expect("status remains visible");
        assert!(ready.y >= dock_top && ready.y + ready.height <= 860.);
        let page = text_bounds(&app, app.window_size, "Page 1 ·").expect("page remains visible");
        assert!(page.y >= dock_top && page.y + page.height <= 860.);
    }
}

#[test]
fn both_door_swings_are_available_in_the_insert_browser() {
    use crate::e2e_support::harness_next_at;
    let mut h = harness_next_at(iced::Size::new(1920., 1080.));
    h.send(Message::Ui(crate::ui::Msg::OpenDrawer(Some(
        crate::ui::tray::DrawerTab::Symbols,
    ))));
    h.send(Message::Dock(crate::dock::DockMsg::SymbolSearch(
        "Door 36".into(),
    )));
    assert!(h.shows("Door 36 Left Swing"));
    assert!(h.shows("Door 36 Right Swing"));
    h.screenshot_in("issues-24-25", "left-right-door-browser");
}

/// The Wide layout reaches down to 1000. Its top bar gives way in steps, and
/// the window buttons, Undo and the page switcher stay whatever the names are.
#[test]
fn the_wide_bars_keep_their_last_controls_down_to_1000() {
    use crate::e2e_support::harness_next_at;
    use crate::ui::tokens::Density;
    for w in [1000., 1024., 1094., 1100., 1160., 1280., 1366.] {
        for d in [Density::Comfortable, Density::Touch] {
            for long in [false, true] {
                let size = iced::Size::new(w, 536.);
                let mut h = harness_next_at(size);
                h.send(Message::Ui(crate::ui::Msg::SetDensity(d)));
                h.send(Message::Status(crate::statusbar::StatusMsg::PageAdd));
                h.screenshot_in("narrow", &format!("{w}-{d:?}-{long}"));
                let mut app = crate::e2e_support::state(h);
                if long {
                    app.file_name = "12345 Long Street Name Northwest, Unit 101".into();
                }
                let at = format!("{w} {d:?} long={long}");
                let bar = crate::e2e_support::id_bounds(&app, size, "window-controls").expect(&at);
                // Three buttons of 30 with gaps of 2.
                assert!(bar.width >= 94., "{at}: {bar:?}");
                assert!(bar.x + bar.width <= w, "{at}: {bar:?}");
            }
        }
    }
}

/// The Areas panel opens at its narrowest, where its rows leave the names room.
#[test]
fn the_areas_panel_opens_at_its_narrowest_and_still_reads() {
    use crate::e2e_support::{harness_next_at, state, text_bounds};
    use crate::ui::tokens::Density;
    let size = iced::Size::new(1094., 536.);
    for d in [Density::Comfortable, Density::Touch] {
        let mut h = harness_next_at(size);
        h.send(Message::Ui(crate::ui::Msg::SetDensity(d)));
        crate::e2e_next::draw_closed_square(&mut h);
        h.send(Message::LayerNewFolder);
        h.send(Message::LayerRenameCommit);
        let mut app = state(h);
        assert_eq!(
            crate::ui::layout::areas_width(&app),
            crate::ui::ledger::MIN_W
        );
        assert_eq!(canvas_rect(&app).x, crate::ui::ledger::MIN_W);
        let folder = app.layers.items.iter().find(|l| l.is_group).unwrap();
        let (id, name) = (folder.id.clone(), folder.name.clone());
        let area = app.layers.items.iter().find(|l| l.area_poly_id.is_some());
        let area = area.unwrap().id.clone();
        let _ = app.update(Message::LayerMoveTo(area, Some(id.clone())));
        let shown = text_bounds(&app, size, &name).unwrap();
        assert!(shown.width >= 36., "{d:?} {name}: {shown:?}");
        // A lock that is on shows, and takes its room.
        let _ = app.update(Message::LayerToggleLocked(id));
        let locked = text_bounds(&app, size, &name).unwrap();
        assert!(locked.width < shown.width, "{d:?}: {locked:?}");
    }
}

/// Docked in another program, the full layout keeps one bar, a slim tool dock
/// and narrower panels, and gives the rest to the drawing.
#[test]
fn a_docked_window_has_the_slim_layout() {
    use crate::e2e_support::{harness_next_at, id_bounds, state};
    use crate::ui::tokens::Density;
    let size = iced::Size::new(1094., 536.);
    let open = |size: iced::Size, docked: bool| {
        let mut h = harness_next_at(size);
        h.send(Message::FileDropped(crate::e2e_next::four_area_sketch()));
        h.send(Message::Docked(docked));
        h
    };
    let probe = state(open(size, true));
    let area = probe.drawing.polygons[0].id;
    for docked in [false, true] {
        let mut h = open(size, docked);
        h.screenshot_in("slim", &format!("plain-{docked}"));
        let mut h = open(size, docked);
        h.send(Message::CalcsArea(area));
        h.screenshot_in("slim", &format!("area-{docked}"));
    }

    let mut h = open(size, true);
    h.send(Message::CalcsArea(area));
    let mut app = state(h);
    let rect = canvas_rect(&app);
    assert_eq!((rect.x, rect.y), (200., 36.));
    assert_eq!((rect.width, rect.height), (662., 460.));
    app.ui.docked = false;
    let before = canvas_rect(&app);
    assert_eq!((before.width, before.height), (594., 354.));

    // Down to the narrowest full layout, with more pages and a long name, the
    // last control stays inside the bar.
    for w in [1000., 1094., 1280., 1920.] {
        for long in [false, true] {
            let size = iced::Size::new(w, 536.);
            let mut h = open(size, true);
            h.send(Message::Status(crate::statusbar::StatusMsg::PageAdd));
            let mut app = state(h);
            if long {
                app.file_name = "1200 Longest Possible Street Name Northwest.json".into();
            }
            for id in ["export", "north-trigger", "menu"] {
                let b = id_bounds(&app, size, id).unwrap_or_else(|| panic!("{id} at {w}"));
                assert!(b.x >= 0. && b.x + b.width <= w - 7., "{id} at {w}: {b:?}");
            }
            let pan = id_bounds(&app, size, "tool-pan").unwrap();
            assert!(pan.y >= 496. && pan.y + pan.height <= 536., "{pan:?}");
        }
    }

    // Touch keeps its large targets, and a small window its own layouts.
    let mut h = open(size, true);
    h.send(Message::Ui(crate::ui::Msg::SetDensity(Density::Touch)));
    assert_eq!(crate::ui::layout::density(&state(h)), Density::Touch);
    let small = state(open(iced::Size::new(900., 536.), true));
    assert_eq!(crate::ui::layout::density(&small), Density::Comfortable);
}

/// Editing a symbol's shape keeps its buttons beside a long name, and the
/// rest of the slim bar.
#[test]
fn the_slim_bar_keeps_the_symbol_shape_buttons() {
    use crate::e2e_support::{harness_next_at, id_bounds, state};
    use crate::ui::{symbol_library::Msg as SymMsg, Msg as UiMsg};
    let size = iced::Size::new(1000., 536.);
    crate::symlib::with_temp_library(|| {
        let mut h = harness_next_at(size);
        h.send(Message::FileDropped(crate::e2e_next::four_area_sketch()));
        h.send(Message::Docked(true));
        h.send(Message::SelectAll);
        for msg in [
            SymMsg::OpenMakeFromSelection,
            SymMsg::PromptText("Built-in desk with a very long name for the bar".into()),
            SymMsg::SubmitPrompt,
            SymMsg::EditShapeFocused,
        ] {
            h.send(Message::Ui(UiMsg::SymbolLibrary(msg)));
        }
        let app = state(h);
        assert!(app.symbol_edit_session.is_some());
        let save = id_bounds(&app, size, "symbol-shape-save").unwrap();
        let north = id_bounds(&app, size, "north-trigger").unwrap();
        assert!(
            save.width >= 70. && save.x + save.width < north.x,
            "{save:?}"
        );
        assert!(north.x + north.width <= 993., "{north:?}");
    });
}
