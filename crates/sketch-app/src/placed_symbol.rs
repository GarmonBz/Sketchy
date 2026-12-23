//! Placed symbol instances on the canvas (Screen 8).
//!
//! Mirrors the browser's `state.symbols` array: position, rotation, scale,
//! wall-snap metadata, and flip state. The save format uses camelCase; the
//! Rust model uses snake_case and converts at the boundaries.

use serde::{Deserialize, Serialize};
use sketch_core::geometry::Pt;
use sketch_core::model::{Polygon, SketchLine, WallType};
use sketch_core::symbols::WallSnap;

/// One placed symbol instance (`state.symbols[]`), camelCase for the save
/// model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedSymbol {
    pub id: i64,
    pub symbol_type: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default)]
    pub flip_h: bool,
    /// The host wall's id, when wall-snapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<i64>,
    #[serde(default)]
    pub wall_snap: WallSnap,
    /// Gap width in feet (definition inches / 12).
    #[serde(default)]
    pub wall_gap_width: f64,
    /// Shift in feet along the symbol's local X axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_gap_offset: Option<f64>,
    /// Along-wall position 0..1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_fraction: Option<f64>,
    /// Which side of the wall the symbol faces.
    #[serde(default)]
    pub wall_side_flip: bool,
    /// True when the side was explicitly chosen (not inherited).
    #[serde(default)]
    pub wall_side_explicit: bool,
    // NOTE: numeric in this port; `build_save_model` maps it to the named
    // layer id the original stores (and `apply_model` maps back).
    #[serde(default)]
    pub layer_id: i64,
    /// Keys this build does not model (Sketchy residue such as `sketchy_id`
    /// or `sketchy_other`), kept so a save writes them back unchanged.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

fn default_scale() -> f64 {
    1.0
}

/// Hosted openings passed to the shared wall-solid renderer and exporters.
pub fn openings(symbols: &[PlacedSymbol]) -> Vec<sketch_core::solids::Opening> {
    symbols
        .iter()
        .filter_map(|s| {
            Some(sketch_core::solids::Opening {
                wall_id: s.wall_id?,
                x: s.x,
                y: s.y,
                gap_width: s.wall_gap_width,
                snap: s.wall_snap.into(),
                gap_offset: s.wall_gap_offset.unwrap_or_default(),
                flip_h: s.flip_h,
                side_flip: s.wall_side_flip,
            })
        })
        .collect()
}

impl PlacedSymbol {
    /// Swap hinge hands about the opening's centre, keeping the wall gap fixed.
    pub fn flip_handedness(&mut self, lines: &[SketchLine]) {
        if let Some(line) = lines.iter().find(|line| Some(line.id) == self.wall_id) {
            let (dx, dy) = (line.end.x - line.start.x, line.end.y - line.start.y);
            let length = dx.hypot(dy);
            if length > 1e-6 {
                let (a, b) = OpeningSpec::from(&*self).offsets(self.wall_side_flip);
                self.x += (a + b) * dx / length;
                self.y += (a + b) * dy / length;
                self.wall_fraction = Some(
                    ((self.x - line.start.x) * dx + (self.y - line.start.y) * dy)
                        / (length * length),
                );
            }
        }
        self.flip_h = !self.flip_h;
        self.wall_side_explicit = true;
    }

    /// Reflect across the wall without moving the hinge or opening.
    pub fn flip_wall_side(&mut self, lines: &[SketchLine]) {
        self.flip_h = !self.flip_h;
        self.wall_side_flip = !self.wall_side_flip;
        self.wall_side_explicit = true;
        self.rotation = lines
            .iter()
            .find(|line| Some(line.id) == self.wall_id)
            .map_or_else(
                || (self.rotation + 180.).rem_euclid(360.),
                |line| {
                    -(line.end.y - line.start.y)
                        .atan2(line.end.x - line.start.x)
                        .to_degrees()
                        + if self.wall_side_flip { 180. } else { 0. }
                },
            );
    }

    /// Forget the Sketchy id: a copy of this symbol is a new element.
    pub fn forget_sketchy_id(&mut self) {
        self.extra.remove(sketch_core::model::SKETCHY_ID_KEY);
    }

    /// Keep the hosted opening in step with geometry, including repeated drags.
    pub fn set_scale(&mut self, scale: f64) {
        if !scale.is_finite() || scale <= 0.0 {
            return;
        }
        let previous = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        };
        let ratio = scale / previous;
        self.wall_gap_width *= ratio;
        if let Some(offset) = &mut self.wall_gap_offset {
            *offset *= ratio;
        }
        self.scale = scale;
    }
    /// `ensurePageModel`'s one-time hosted-opening migration recomputes the
    /// side flip (and rotation) of a saved pre-explicit symbol from its host
    /// wall (sketch-app.js:4461).
    pub fn migrate_saved_swing(&mut self, line: &SketchLine, polygons: &[Polygon]) {
        if self.wall_side_explicit {
            return;
        }
        self.wall_side_explicit = true;
        if self.wall_snap != WallSnap::Side || line.kind != WallType::Exterior {
            return;
        }
        let flip = exterior_swing_flip(line, polygons);
        self.wall_side_flip = flip;
        let dx = line.end.x - line.start.x;
        let dy = line.end.y - line.start.y;
        if dx.hypot(dy) > 1e-6 {
            self.rotation =
                -dy.atan2(dx) * 180.0 / std::f64::consts::PI + if flip { 180.0 } else { 0.0 };
        }
    }
}

/// The opening interval about a symbol's pivot, in feet.
#[derive(Debug, Clone, Copy, Default)]
pub struct OpeningSpec {
    pub snap: WallSnap,
    pub width: f64,
    pub offset: f64,
    pub flip_h: bool,
}

impl OpeningSpec {
    fn offsets(self, side_flip: bool) -> (f64, f64) {
        sketch_core::solids::WallSnap::from(self.snap).gap_offsets(
            self.width,
            self.offset,
            side_flip ^ self.flip_h,
        )
    }
}

impl From<&sketch_core::symbols::Symbol> for OpeningSpec {
    fn from(symbol: &sketch_core::symbols::Symbol) -> Self {
        Self {
            snap: symbol.wall_snap,
            width: symbol.wall_gap_width / 12.,
            offset: symbol.wall_gap_alignment / 12.,
            flip_h: false,
        }
    }
}

impl From<&PlacedSymbol> for OpeningSpec {
    fn from(symbol: &PlacedSymbol) -> Self {
        Self {
            snap: symbol.wall_snap,
            width: symbol.wall_gap_width,
            offset: symbol.wall_gap_offset.unwrap_or_default(),
            flip_h: symbol.flip_h,
        }
    }
}

/// Result of `resolve_symbol_placement` (browser's `resolveSymbolPlacement`).
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolPlacement {
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
    pub wall_id: Option<i64>,
    pub wall_snap: WallSnap,
    pub wall_gap_width: f64,
    pub wall_fraction: Option<f64>,
    pub wall_side_flip: bool,
}

// (constructor inlined at call sites; kept as documentation of defaults)

fn points_equal(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() <= 1e-4 && (a.y - b.y).abs() <= 1e-4
}

fn exterior_swing_flip(line: &SketchLine, polygons: &[Polygon]) -> bool {
    // Find a polygon that has this line as an edge.
    let poly = polygons.iter().find(|p| {
        let pts = &p.points;
        if pts.len() < 3 {
            return false;
        }
        for i in 0..pts.len() {
            let next = pts[(i + 1) % pts.len()];
            if (points_equal(pts[i], line.start) && points_equal(next, line.end))
                || (points_equal(pts[i], line.end) && points_equal(next, line.start))
            {
                return true;
            }
        }
        false
    });
    let poly = match poly {
        Some(p) => p,
        None => return false,
    };
    let pts = &poly.points;
    // signed area (shoelace), world coords.
    let mut area = 0.0;
    for i in 0..pts.len() {
        let next = pts[(i + 1) % pts.len()];
        area += pts[i].x * next.y - next.x * pts[i].y;
    }
    let signed_area = area / 2.0;

    let mut follows_path = true;
    for i in 0..pts.len() {
        let next = &pts[(i + 1) % pts.len()];
        if points_equal(pts[i], line.start) && points_equal(*next, line.end) {
            follows_path = true;
            break;
        }
        if points_equal(pts[i], line.end) && points_equal(*next, line.start) {
            follows_path = false;
            break;
        }
    }

    let mut exterior_on_swing = signed_area < 0.0;
    if !follows_path {
        exterior_on_swing = !exterior_on_swing;
    }
    exterior_on_swing
}

/// Port of the browser's `resolveSymbolPlacement`.
pub fn resolve_symbol_placement(
    world: Pt,
    opening: OpeningSpec,
    lines: &[SketchLine],
    polygons: &[Polygon],
    current_side_flip: Option<bool>,
    zoom: f64,
) -> SymbolPlacement {
    let mut placement = SymbolPlacement {
        x: world.x,
        y: world.y,
        rotation: 0.0,
        wall_id: None,
        wall_snap: opening.snap,
        wall_gap_width: opening.width,
        wall_fraction: None,
        wall_side_flip: false,
    };

    if opening.snap == WallSnap::None {
        return placement;
    }

    let tolerance = (28.0 / (sketch_core::geometry::PIXELS_PER_FOOT * zoom.max(1e-9))).max(1.5);

    let mut nearest: Option<(usize, Pt, f64, f64, f64)> = None; // (index, point, dist, angle, t)
    for (idx, line) in lines.iter().enumerate() {
        if line.bow_angle.abs() > 0.001 || line.arc_height.abs() > 0.001 {
            continue;
        }
        let dx = line.end.x - line.start.x;
        let dy = line.end.y - line.start.y;
        let length_sq = dx * dx + dy * dy;
        if length_sq < 1e-8 {
            continue;
        }
        let t = (((world.x - line.start.x) * dx + (world.y - line.start.y) * dy) / length_sq)
            .clamp(0.0, 1.0);
        let point = Pt {
            x: line.start.x + dx * t,
            y: line.start.y + dy * t,
        };
        let distance = ((world.x - point.x).powi(2) + (world.y - point.y).powi(2)).sqrt();
        if distance <= tolerance {
            let better = match &nearest {
                None => true,
                Some(n) => distance < n.2,
            };
            if better {
                let angle = dy.atan2(dx);
                nearest = Some((idx, point, distance, angle, t));
            }
        }
    }

    if let Some((idx, _point, _dist, angle, t)) = nearest {
        let line = &lines[idx];
        let wall_length =
            ((line.end.x - line.start.x).powi(2) + (line.end.y - line.start.y).powi(2)).sqrt();
        let offset = if wall_length > 0.0 {
            ((line.end.x - line.start.x) * (world.y - line.start.y)
                - (line.end.y - line.start.y) * (world.x - line.start.x))
                / wall_length
        } else {
            0.0
        };

        let mut side_flip = false;
        if opening.snap == WallSnap::Side && offset.abs() > 0.05 {
            side_flip = offset < 0.0;
        } else if opening.snap == WallSnap::Side && current_side_flip.is_some() {
            side_flip = current_side_flip.unwrap();
        } else if line.kind == WallType::Exterior
            && opening.snap == WallSnap::Side
            && exterior_swing_flip(line, polygons)
        {
            side_flip = true;
        }

        let mut along = t * wall_length;
        if opening.width.is_finite() && opening.width > 0. {
            let (a, b) = opening.offsets(side_flip);
            let low = (-a).max(0.);
            let high = (wall_length - b).min(wall_length);
            along = if low <= high {
                along.clamp(low, high)
            } else {
                ((wall_length - a - b) / 2.).clamp(0., wall_length)
            };
        }
        let fraction = along / wall_length;
        placement.x = line.start.x + (line.end.x - line.start.x) * fraction;
        placement.y = line.start.y + (line.end.y - line.start.y) * fraction;
        placement.rotation = -angle.to_degrees() + if side_flip { 180. } else { 0. };
        placement.wall_id = Some(line.id);
        placement.wall_fraction = Some(fraction);
        placement.wall_side_flip = side_flip;
    }

    placement
}

/// Recompute a hosted symbol's position/rotation from its wall + stored fraction.
/// Returns true if updated.
pub fn reposition_hosted_symbol(sym: &mut PlacedSymbol, lines: &[SketchLine]) -> bool {
    let wall_id = match sym.wall_id {
        Some(id) => id,
        None => return false,
    };
    let frac = match sym.wall_fraction {
        Some(f) => f,
        None => return false,
    };
    let line = match lines.iter().find(|l| l.id == wall_id) {
        Some(l) => l,
        None => return false,
    };
    let dx = line.end.x - line.start.x;
    let dy = line.end.y - line.start.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return false;
    }
    let t = frac.clamp(0.0, 1.0);
    sym.x = line.start.x + dx * t;
    sym.y = line.start.y + dy * t;
    let base = -dy.atan2(dx) * 180.0 / std::f64::consts::PI;
    sym.rotation = base + if sym.wall_side_flip { 180.0 } else { 0.0 };
    true
}

/// Hit-test a placed symbol (rotated local bounds, 6 px pad) — P4.
pub fn point_in_symbol(
    sym: &PlacedSymbol,
    def_bounds: Option<(f64, f64, f64, f64)>, // (min_x, min_y, max_x, max_y)
    world: sketch_core::geometry::Pt,
    zoom: f64,
) -> bool {
    let (min_x, min_y, max_x, max_y) = def_bounds.unwrap_or((-6.0, -6.0, 6.0, 6.0));
    let bw = (max_x - min_x).max(1.0) * sym.scale / 12.0;
    let bh = (max_y - min_y).max(1.0) * sym.scale / 12.0;
    let cx = (min_x + max_x) / 2.0 * sym.scale / 12.0;
    let cy = (min_y + max_y) / 2.0 * sym.scale / 12.0;

    let dx = world.x - sym.x;
    let dy = world.y - sym.y;
    // `pointInSymbol`: the offset into the symbol's own frame turns by
    // `+rotation` (rotation is degrees clockwise on screen, like `ctx.rotate`).
    let rad = sym.rotation * std::f64::consts::PI / 180.0;
    let lx0 = dx * rad.cos() - dy * rad.sin();
    let ly0 = dx * rad.sin() + dy * rad.cos();
    let lx = if sym.flip_h { -lx0 } else { lx0 };
    let lx = lx - cx;
    let ly = ly0 - cy;

    let pad = 6.0 / (sketch_core::geometry::PIXELS_PER_FOOT * zoom.max(1e-9));
    (lx.abs() <= bw / 2.0 + pad) && (ly.abs() <= bh / 2.0 + pad)
}

/// Follow-along: keep non-selected hosted openings glued to their walls.
pub fn refresh_hosted_symbols(
    symbols: &mut [PlacedSymbol],
    selected: &std::collections::HashSet<i64>,
    lines: &[SketchLine],
) {
    for sym in symbols.iter_mut() {
        if sym.wall_id.is_some() && sym.wall_fraction.is_some() && !selected.contains(&sym.id) {
            reposition_hosted_symbol(sym, lines);
        }
    }
}

/// Swap the selected wall-hosted openings' hinge hands about their centres.
#[allow(dead_code)]
pub fn flip_opening(
    symbols: &mut [PlacedSymbol],
    selected: &std::collections::HashSet<i64>,
    lines: &[SketchLine],
) {
    for sym in symbols.iter_mut() {
        if selected.contains(&sym.id) && sym.wall_id.is_some() {
            sym.flip_handedness(lines);
        }
    }
}

/// Per-instance opening width: grow/shrink the gap cut in the host wall.
#[allow(dead_code)]
pub fn adjust_opening_width(
    symbols: &mut [PlacedSymbol],
    selected: &std::collections::HashSet<i64>,
    delta_feet: f64,
) {
    for sym in symbols.iter_mut() {
        if selected.contains(&sym.id) && sym.wall_id.is_some() {
            let cur = sym.wall_gap_width;
            sym.wall_gap_width = (cur + delta_feet).max(0.0);
        }
    }
}

/// Resnap selected symbols (uses resolve_symbol_placement with current geometry).
pub fn resnap_selected_symbols(
    symbols: &mut [PlacedSymbol],
    selected: &std::collections::HashSet<i64>,
    lines: &[SketchLine],
    polygons: &[Polygon],
    zoom: f64,
) {
    for sym in symbols.iter_mut() {
        if !selected.contains(&sym.id) || sym.wall_snap == WallSnap::None {
            continue;
        }
        let current_side_flip = if sym.wall_id.is_some() {
            Some(sym.wall_side_flip)
        } else {
            None
        };
        let placement = resolve_symbol_placement(
            Pt { x: sym.x, y: sym.y },
            OpeningSpec::from(&*sym),
            lines,
            polygons,
            current_side_flip,
            zoom,
        );
        sym.x = placement.x;
        sym.y = placement.y;
        sym.wall_id = placement.wall_id;
        if placement.wall_id.is_some() {
            sym.rotation = placement.rotation;
        }
        sym.wall_fraction = placement.wall_fraction;
        sym.wall_side_flip = placement.wall_side_flip;
        sym.wall_side_explicit = placement.wall_id.is_some();
    }
}
