use crate::context_menu::Action;
use crate::{exporter, App, Message};
use sketch_core::geometry::Pt;

fn room_wall(start: Pt, end: Pt) -> App {
    let (mut app, _) = App::boot(1.0);
    app.drawing.lines.push(
        serde_json::from_value(serde_json::json!({
            "id": 20, "start": start, "end": end, "type": "exterior"
        }))
        .unwrap(),
    );
    app
}

fn visible_runs(app: &App) -> Vec<(f64, f64)> {
    exporter::build_export_page(&app.drawing, 0., &[]).lines[0]
        .openings
        .clone()
}

fn cut_width(app: &App) -> f64 {
    let wall = &app.drawing.lines[0];
    let length = (wall.end.x - wall.start.x).hypot(wall.end.y - wall.start.y);
    let runs = visible_runs(app);
    if runs.is_empty() {
        return 0.;
    }
    length * (1. - runs.iter().map(|(a, b)| b - a).sum::<f64>())
}

#[test]
fn door_cutouts_fit_at_both_wall_ends_and_on_both_sides() {
    for (start, end) in [
        (Pt::new(0., 0.), Pt::new(10., 0.)),
        (Pt::new(10., 0.), Pt::new(0., 0.)),
        (Pt::new(0., 0.), Pt::new(0., 10.)),
        (Pt::new(0., 10.), Pt::new(0., 0.)),
        (Pt::new(0., 0.), Pt::new(6., 8.)),
    ] {
        let (dx, dy) = ((end.x - start.x) / 10., (end.y - start.y) / 10.);
        for point in [start, end] {
            for side in [-0.1, 0.1] {
                for kind in ["custom/door-swing-36-left", "custom/door-swing-36-right"] {
                    let mut app = room_wall(start, end);
                    app.place_symbol_at(
                        Pt::new(point.x - dy * side, point.y + dx * side),
                        kind.into(),
                    );
                    assert_eq!(app.drawing.symbols[0].wall_id, Some(20));
                    assert!(
                        (cut_width(&app) - 3.).abs() < 1e-8,
                        "{kind} at {point:?}, side {side}: cut {}, runs {:?}",
                        cut_width(&app),
                        visible_runs(&app)
                    );
                }
            }
        }
    }
}

#[test]
fn door_cutouts_stay_in_place_when_handing_or_swing_is_flipped() {
    for (start, end) in [
        (Pt::new(0., 0.), Pt::new(10., 0.)),
        (Pt::new(10., 0.), Pt::new(0., 0.)),
        (Pt::new(0., 0.), Pt::new(0., 10.)),
    ] {
        for action in [Action::FlipHorz, Action::FlipVert] {
            let mut app = room_wall(start, end);
            app.place_symbol_at(
                Pt::new((start.x + end.x) / 2., (start.y + end.y) / 2.),
                "custom/door-swing-36-left".into(),
            );
            let before = visible_runs(&app);
            let _ = app.update(Message::ContextAction(action));
            assert_eq!(
                visible_runs(&app),
                before,
                "{action:?} moved the wall opening"
            );
            let _ = app.update(Message::Undo);
            assert_eq!(visible_runs(&app), before);
            let _ = app.update(Message::FlipOpening);
            assert_eq!(
                visible_runs(&app),
                before,
                "Inspector flip moved the wall opening"
            );
        }
    }
}

#[test]
fn door_cutouts_remain_full_width_after_dragging_a_flipped_door_to_an_end() {
    for x in [0., 10.] {
        let mut app = room_wall(Pt::new(0., 0.), Pt::new(10., 0.));
        app.place_symbol_at(Pt::new(5., 0.), "custom/door-swing-36-left".into());
        let _ = app.update(Message::ContextAction(Action::FlipHorz));
        let symbol = &app.drawing.symbols[0];
        let from = crate::view_state::World {
            x: symbol.x,
            y: symbol.y,
        };
        let (sx, sy) = crate::handles::to_screen(Pt::new(x, 0.), app.view.pan, app.view.zoom);
        app.view.drag_start_move(from, from);
        let _ = app.update(Message::CanvasDrag(sx as f32, sy as f32, false));
        let _ = app.update(Message::CanvasDragEnd);
        assert!(
            (cut_width(&app) - 3.).abs() < 1e-8,
            "Dragging to {x} left cut {}",
            cut_width(&app)
        );
        let saved = app.build_save_model();
        let (mut reopened, _) = App::boot(1.);
        let _ = reopened.apply_model(&saved, "Door cutout");
        assert!((cut_width(&reopened) - 3.).abs() < 1e-8);
    }
}

#[test]
fn door_cutouts_are_not_painted_over_by_the_area_outline() {
    let mut app = room_wall(Pt::new(0., 0.), Pt::new(10., 0.));
    app.place_symbol_at(Pt::new(4., 0.), "custom/door-swing-36-left".into());
    app.drawing.polygons.push(serde_json::from_value(serde_json::json!({
        "id": 30, "type": "GLA", "fillOpacity": 0., "lineColor": "#000000", "lineThickness": 2.,
        "points": [{"x": 0., "y": 0.}, {"x": 10., "y": 0.}, {"x": 10., "y": 8.}, {"x": 0., "y": 8.}],
        "edges": [{"lineId": 20}, {}, {}, {}]
    })).unwrap());
    let size = crate::e2e_support::VIEWPORT;
    let _ = app.update(Message::WindowResized(size));
    app.view.grid = false;
    app.view.rulers = false;
    app.view.dimensions = false;
    app.view.filters[5] = false;
    app.view.zoom = 2.;
    app.view.pan = (120., 350.);
    app.selection.clear();
    app.ui.start.open = false;
    crate::canvas_theme::set(crate::canvas_theme::CanvasTheme::Light);
    let rect = app.canvas_rect();
    let (x, y) = crate::handles::to_screen(Pt::new(5.5, 0.), app.view.pan, app.view.zoom);
    let (x, y) = ((rect.x + x as f32) as u32, (rect.y + y as f32) as u32);
    let initial = std::sync::Mutex::new(Some(app));
    let program = iced::application(
        move || (initial.lock().unwrap().take().unwrap(), iced::Task::none()),
        App::update,
        App::view,
    )
    .theme(|_: &App| iced::Theme::Dark);
    let mut h = crate::e2e_support::Harness::boot_at_size(program, size);
    let path = h.screenshot_in("door-cutouts", "defined-area-opening");
    let shot = image::open(path).unwrap().to_rgba8();
    let pixel = shot.get_pixel(x, y).0;
    assert!(
        pixel[..3].iter().all(|v| *v > 245),
        "An area outline crosses the opening at ({x},{y}): {pixel:?}"
    );
}

#[test]
fn retired_generic_swing_doors_reopen_with_the_same_geometry_and_gap() {
    for width in [26, 28, 30, 32, 36] {
        let mut app = room_wall(Pt::new(0., 0.), Pt::new(10., 0.));
        let replacement = format!("custom/door-swing-{width}-left");
        app.place_symbol_at(Pt::new(4., 0.), replacement.clone());
        let before = app.drawing.symbols[0].clone();
        let runs = visible_runs(&app);
        app.drawing.symbols[0].symbol_type = format!("caddillo/door-swing-{width}");
        app.symbol_favorites = Some(vec![
            format!("caddillo/door-swing-{width}"),
            replacement.clone(),
        ]);
        let saved = app.build_save_model();
        let (mut reopened, _) = App::boot(1.);
        let _ = reopened.apply_model(&saved, "Legacy swing door");
        assert_eq!(reopened.drawing.symbols[0], before);
        assert_eq!(visible_runs(&reopened), runs);
        assert_eq!(reopened.favorite_types(), vec![replacement]);
    }
}
