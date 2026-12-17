use crate::input::KeyCmd;
use crate::view_state::Mode;
use crate::Message;

#[test]
fn drawn_wraparound_garage_detaches_without_changing_first_floor() {
    use crate::area_workflow::Msg as AreaMsg;
    use sketch_core::geometry::Pt;

    fn walls(app: &mut crate::App, mode: Mode, pts: &[(f64, f64)]) {
        let _ = app.set_mode(mode);
        let ctx = crate::drawing::DrawCtx {
            snap: false,
            ..app.draw_ctx()
        };
        // Plan coordinates run down the page; the drawing's y runs up.
        app.drawing.pen_down_at(Pt::new(pts[0].0, -pts[0].1), ctx);
        for &(x, y) in &pts[1..] {
            let before = app.drawing.lines.last().map(|l| l.id);
            app.drawing.click(Pt::new(x, -y), ctx);
            app.finish_wall_commit(before);
        }
        let _ = app.update(Message::Key(KeyCmd::Escape));
    }

    let (mut app, _) = crate::App::boot(1.0);
    let mut ids = Vec::new();
    for (code, pts) in [
        (
            "GLA1",
            [(0., 0.), (50., 0.), (50., 40.), (0., 40.), (0., 0.)],
        ),
        // Close against the middle of the bottom wall, borrowing two sides.
        (
            "GAR",
            [(50., 10.), (80., 10.), (80., 50.), (30., 50.), (30., 40.)],
        ),
    ] {
        walls(&mut app, Mode::DrawExterior, &pts);
        let id = app
            .drawing
            .polygons
            .iter()
            .find(|p| !ids.contains(&p.id))
            .unwrap()
            .id;
        ids.push(id);
        app.selection.clear();
        app.selection.polys.insert(id);
        let _ = app.update(Message::AreaWorkflow(AreaMsg::AssignSelected(code.into())));
    }
    let _ = app.set_mode(Mode::Select);
    app.selection.clear();
    app.selection.polys.insert(ids[1]);
    let floor = app
        .drawing
        .polygons
        .iter()
        .find(|p| p.id == ids[0])
        .unwrap()
        .clone();
    for (dx, dy) in [(0., 0.), (12., 2.), (7., -7.)] {
        app.move_selection(dx, dy);
        let d = &mut app.drawing;
        assert_eq!(d.close_loops(1.), 0);
        assert_eq!(d.polygons.len(), 2);
        let by_id = d.lines.iter().map(|l| (l.id, l)).collect();
        for (id, area) in [(ids[0], 2000.), (ids[1], 1400.)] {
            let p = d.polygons.iter().find(|p| p.id == id).unwrap();
            assert_eq!(d.engine().calculate_area(&p.points, &p.edges), area);
            assert!(sketch_core::joins::is_polygon_boundary_intact(p, &by_id));
            if id == floor.id {
                assert_eq!(p.points, floor.points);
                assert_eq!(p.edges, floor.edges);
            }
        }
    }
}
