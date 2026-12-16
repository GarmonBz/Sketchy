//! Full-window recent sketch gallery with cached first-page previews.
use std::collections::HashMap;
use std::sync::Arc;
const GALLERY_ID: &str = "recent-sketch-gallery";

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, opaque, row, scrollable, text, Canvas, Space};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme,
};

use crate::recent::{display_time, RecentFile};
use crate::ui::fonts::{BARLOW, BARLOW_MEDIUM, BARLOW_SEMIBOLD};
use crate::ui::kit;
use crate::ui::layout::SizeClass;
use crate::ui::tokens::{
    self, Density, RADIUS_CONTROL, RADIUS_TILE, SPACE_1, SPACE_2, SPACE_4, TEXT_12, TEXT_13,
    TEXT_14, TEXT_16,
};
use crate::{App, Message};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReportStatus {
    #[default]
    Idle,
    Checking,
    Open(String),
    NoReport,
    Unavailable(String),
}

#[derive(Debug, Clone, Default)]
pub struct RecentThumb {
    pub lines: Vec<((f32, f32), (f32, f32))>,
    pub polys: Vec<Vec<(f32, f32)>>,
    pub living_sf: Option<f64>,
    pub has_geometry: bool,
    pub page_count: usize,
    span: (f32, f32),
    colors: Vec<Option<Color>>,
    labels: Vec<((f32, f32), String)>,
}

#[derive(Debug, Clone, Default)]
pub struct StartState {
    pub open: bool,
    /// "Show this screen when Sketchy starts" unticked (shown by default).
    pub hide_at_launch: bool,
    /// Case-insensitive filter over the recent list.
    pub search: String,
    pub report: ReportStatus,
    options: Option<usize>,
    thumbs: HashMap<String, Arc<RecentThumb>>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Open,
    Close,
    NewSketch,
    OpenFile,
    ImportCad,
    FromPhoto,
    OpenRecent(usize),
    Search(String),
    Options(Option<usize>),
    Remove(usize),
    #[cfg(test)]
    SampleFiles(Vec<RecentFile>),
    ClearRecent,
    CheckReport,
    ReportChecked(ReportStatus),
    #[cfg(windows)]
    ComReportChecked(Result<crate::appraise_it::ReportStatus, String>),
    DrawForReport,
    ShowAtLaunch(bool),
}

/// `%APPDATA%\SketchRust\start-screen.json`.
const PREFS_FILE: &str = "start-screen.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct StartPrefs {
    #[serde(rename = "showAtLaunch")]
    show_at_launch: bool,
}

/// The stored choice; a missing or unreadable file means "show it".
pub fn load_hide_at_launch() -> bool {
    crate::persist::read_json::<StartPrefs>(PREFS_FILE).is_some_and(|p| !p.show_at_launch)
}

fn m(msg: Msg) -> Message {
    Message::Ui(crate::ui::Msg::Start(msg))
}

impl StartState {
    pub fn sync_thumbs(&mut self, recent: &[RecentFile]) {
        let mut keep = HashMap::new();
        for rec in recent {
            let key = cache_key(rec);
            let thumb = self
                .thumbs
                .remove(&key)
                .unwrap_or_else(|| Arc::new(parse_thumb(&rec.data)));
            keep.insert(key, thumb);
        }
        self.thumbs = keep;
    }

    pub fn thumb_for(&self, rec: &RecentFile) -> Arc<RecentThumb> {
        self.thumbs
            .get(&cache_key(rec))
            .cloned()
            .unwrap_or_default()
    }
}

fn cache_key(rec: &RecentFile) -> String {
    format!(
        "{:?}\0{}\0{}\0{}",
        rec.path,
        rec.name,
        rec.last_opened,
        rec.data.len()
    )
}

fn parse_thumb(raw: &str) -> RecentThumb {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return RecentThumb::default();
    };
    let page_count = val
        .get("pages")
        .and_then(|p| p.as_array())
        .map_or(1, |a| a.len().max(1));
    let page = val
        .get("pages")
        .and_then(|p| p.as_array())
        .and_then(|a| a.first())
        .unwrap_or(&val);

    let mut raw_lines: Vec<((f64, f64), (f64, f64))> = Vec::new();
    if let Some(lines) = page.get("lines").and_then(|v| v.as_array()) {
        for l in lines {
            let x1 = l["start"]["x"].as_f64().or_else(|| l["x1"].as_f64());
            let y1 = l["start"]["y"].as_f64().or_else(|| l["y1"].as_f64());
            let x2 = l["end"]["x"].as_f64().or_else(|| l["x2"].as_f64());
            let y2 = l["end"]["y"].as_f64().or_else(|| l["y2"].as_f64());
            if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (x1, y1, x2, y2) {
                if x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite() {
                    raw_lines.push(((x1, y1), (x2, y2)));
                }
            }
        }
    }

    let mut colors = Vec::new();
    let mut raw_polys: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut living_sf = 0.0_f64;
    let mut has_gla_data = false;
    let codes = sketch_core::geometry::area_codes::default_area_codes();
    if let Some(polys) = page.get("polygons").and_then(|v| v.as_array()) {
        for p in polys {
            let mut ring = Vec::new();
            if let Some(pts) = p.get("points").and_then(|v| v.as_array()) {
                for pt in pts {
                    if let (Some(x), Some(y)) = (
                        pt.get("x").and_then(|v| v.as_f64()),
                        pt.get("y").and_then(|v| v.as_f64()),
                    ) {
                        if x.is_finite() && y.is_finite() {
                            ring.push((x, y));
                        }
                    }
                }
            }
            if ring.len() >= 3 {
                let kind = p
                    .get("type")
                    .or_else(|| p.get("kind"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let counts_gla = codes
                    .iter()
                    .find(|c| c.code == kind)
                    .is_some_and(|c| c.include_in_gla);
                let area = p
                    .get("area")
                    .or_else(|| p.get("netArea"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or_else(|| shoelace(&ring));
                if counts_gla && area > 0.0 {
                    living_sf += area;
                    has_gla_data = true;
                }
                colors.push(
                    codes
                        .iter()
                        .find(|c| c.code == kind)
                        .and_then(|c| crate::render::parse_hex(&c.color)),
                );
                raw_polys.push(ring);
            }
        }
    }

    if raw_lines.is_empty() && raw_polys.is_empty() {
        return RecentThumb {
            living_sf: has_gla_data.then_some(living_sf),
            page_count,
            ..RecentThumb::default()
        };
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &((x1, y1), (x2, y2)) in &raw_lines {
        min_x = min_x.min(x1).min(x2);
        max_x = max_x.max(x1).max(x2);
        min_y = min_y.min(y1).min(y2);
        max_y = max_y.max(y1).max(y2);
    }
    for ring in &raw_polys {
        for &(x, y) in ring {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }

    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    // Model coordinates are in feet with north up. Preserve the aspect ratio.
    let norm = |(x, y): (f64, f64)| ((x - min_x) as f32, (max_y - y) as f32);
    let labels = page["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let pt = norm((l["x"].as_f64()?, l["y"].as_f64()?));
            let label = l["text"].as_str()?.lines().next()?.trim();
            (!label.is_empty() && label.chars().count() <= 24).then(|| (pt, label.to_owned()))
        })
        .collect();
    RecentThumb {
        colors,
        labels,
        span: (span_x as f32, span_y as f32),
        lines: raw_lines
            .into_iter()
            .map(|(a, b)| (norm(a), norm(b)))
            .collect(),
        polys: raw_polys
            .into_iter()
            .map(|r| r.into_iter().map(norm).collect())
            .collect(),
        living_sf: has_gla_data.then_some(living_sf),
        has_geometry: true,
        page_count,
    }
}

/// Case-insensitive filter over name and available location, keeping each
/// entry's original index in the recent list.
pub fn filtered_recent<'a>(recent: &'a [RecentFile], query: &str) -> Vec<(usize, &'a RecentFile)> {
    let needle = query.trim().to_lowercase();
    recent
        .iter()
        .enumerate()
        .filter(|(_, rec)| {
            if needle.is_empty() {
                return true;
            }
            rec.name.to_lowercase().contains(&needle)
                || recent_location(rec)
                    .map(|loc| loc.to_lowercase().contains(&needle))
                    .unwrap_or(false)
        })
        .collect()
}

fn recent_location(rec: &RecentFile) -> Option<String> {
    rec.path
        .as_ref()
        .and_then(|path| path.parent())
        .map(|p| p.display().to_string())
        .filter(|s| !s.is_empty())
}

fn shoelace(pts: &[(f64, f64)]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % pts.len()];
        sum += x1 * y2 - x2 * y1;
    }
    (sum * 0.5).abs()
}

pub fn update(app: &mut App, msg: Msg) -> iced::Task<Message> {
    app.ui.start.options = None;
    match msg {
        #[cfg(test)]
        Msg::SampleFiles(files) => {
            app.recent = files;
            app.ui.start.sync_thumbs(&app.recent);
            iced::Task::none()
        }
        Msg::Options(index) => {
            app.ui.start.options = index;
            iced::Task::none()
        }
        Msg::Remove(index) => {
            if index < app.recent.len() {
                app.recent.remove(index);
                app.persist_recent();
                app.ui.start.sync_thumbs(&app.recent);
            }
            iced::Task::none()
        }
        Msg::Open => {
            app.ui.close_all();
            app.ui.start.sync_thumbs(&app.recent);
            app.ui.start.search.clear();
            app.ui.start.open = true;
            #[cfg(windows)]
            if std::env::var_os("SKETCH_PERSIST").is_some() {
                app.ui.start.report = ReportStatus::Checking;
                return check_report_task();
            }
            iced::Task::none()
        }
        Msg::NewSketch
            if app.current_file.is_some()
                || !app.drawing.lines.is_empty()
                || !app.drawing.polygons.is_empty()
                || app.pages.len() > 1 =>
        {
            app.ui.start.open = false;
            app.update(Message::New)
        }
        Msg::Close | Msg::NewSketch => {
            app.ui.start.open = false;
            iced::Task::none()
        }
        Msg::OpenFile => {
            app.ui.start.open = false;
            app.update(Message::OpenFile)
        }
        Msg::ImportCad => {
            app.ui.start.open = false;
            app.update(Message::ImportCad)
        }
        Msg::FromPhoto => {
            app.ui.start.open = false;
            app.update(Message::PhotoLoad)
        }
        Msg::OpenRecent(idx) => {
            // `idx` is the original recent-list index, never a filtered row.
            app.ui.start.open = false;
            app.update(Message::RecentOpen(idx))
        }
        Msg::Search(query) => {
            app.ui.start.search = query;
            iced::widget::operation::snap_to(
                GALLERY_ID,
                iced::widget::operation::RelativeOffset::START,
            )
        }
        Msg::ClearRecent => {
            let t = app.update(Message::RecentClear);
            app.ui.start.search.clear();
            app.ui.start.sync_thumbs(&app.recent);
            t
        }
        Msg::CheckReport => {
            app.ui.start.report = ReportStatus::Checking;
            #[cfg(windows)]
            {
                check_report_task()
            }
            #[cfg(not(windows))]
            {
                app.ui.start.report = ReportStatus::Unavailable(
                    "Appraise-It Pro report integration runs on Windows.".into(),
                );
                iced::Task::none()
            }
        }
        Msg::ReportChecked(status) => {
            app.ui.start.report = status;
            iced::Task::none()
        }
        #[cfg(windows)]
        Msg::ComReportChecked(result) => {
            app.ui.start.report = match result {
                Ok(crate::appraise_it::ReportStatus::Open(report, area_target)) => {
                    let summary = report.summary();
                    app.guide.set_checked_report(report, area_target);
                    ReportStatus::Open(summary)
                }
                Ok(crate::appraise_it::ReportStatus::NoReport) => ReportStatus::NoReport,
                Ok(crate::appraise_it::ReportStatus::Cancelled) => ReportStatus::Idle,
                Err(e) => ReportStatus::Unavailable(e),
            };
            iced::Task::none()
        }
        Msg::ShowAtLaunch(show) => {
            app.ui.start.hide_at_launch = !show;
            if crate::persist::write_json(
                PREFS_FILE,
                &StartPrefs {
                    show_at_launch: show,
                },
            ) == Some(false)
            {
                return app
                    .toasts
                    .show("Could not save the start screen setting.".to_string());
            }
            iced::Task::none()
        }
        Msg::DrawForReport => {
            app.ui.start.open = false;
            #[cfg(windows)]
            {
                app.update(Message::SubjectInfo(
                    crate::subject_info::SubjectMsg::AutoFill,
                ))
            }
            #[cfg(not(windows))]
            iced::Task::none()
        }
    }
}

#[cfg(windows)]
fn check_report_task() -> iced::Task<Message> {
    iced::Task::perform(crate::appraise_it::check_report(), |result| {
        m(Msg::ComReportChecked(result))
    })
}

struct ThumbCanvas {
    thumb: Arc<RecentThumb>,
    ink: Color,
    accent: Color,

    muted: Color,
}

impl canvas::Program<Message> for ThumbCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pad = 10.0;
        let w = (bounds.width - pad * 2.0).max(12.0);
        let h = (bounds.height - pad * 2.0).max(12.0);
        let size = w.min(h);
        let ox = (bounds.width - size) * 0.5;
        let oy = (bounds.height - size) * 0.5;

        if !self.thumb.has_geometry {
            // Clean architectural outline placeholder when no pages/geometry exist.
            let x = ox + size * 0.14;
            let y = oy + size * 0.2;
            let pw = size * 0.72;
            let ph = size * 0.6;
            let rect = Path::rectangle(Point::new(x, y), Size::new(pw, ph));
            frame.stroke(
                &rect,
                Stroke::default().with_width(1.2).with_color(Color {
                    a: 0.45,
                    ..self.muted
                }),
            );
            let notch = Path::line(
                Point::new(x + pw * 0.55, y),
                Point::new(x + pw * 0.55, y + ph * 0.55),
            );
            frame.stroke(
                &notch,
                Stroke::default().with_width(1.0).with_color(Color {
                    a: 0.35,
                    ..self.muted
                }),
            );
            return vec![frame.into_geometry()];
        }

        let (sx, sy) = self.thumb.span;
        let scale = ((w - 24.).max(1.) / sx).min((h - 22.).max(1.) / sy);
        let left = (bounds.width - sx * scale) * 0.5;
        let top = (bounds.height - sy * scale) * 0.5;
        let map = |(x, y): (f32, f32)| Point::new(left + x * scale, top + y * scale);
        let grid = Path::new(|b| {
            for x in (0..bounds.width as usize).step_by(12) {
                b.move_to(Point::new(x as f32, 0.));
                b.line_to(Point::new(x as f32, bounds.height));
            }
            for y in (0..bounds.height as usize).step_by(12) {
                b.move_to(Point::new(0., y as f32));
                b.line_to(Point::new(bounds.width, y as f32));
            }
        });
        frame.stroke(
            &grid,
            Stroke::default().with_width(0.65).with_color(Color {
                a: 0.10,
                ..self.muted
            }),
        );
        for (idx, poly) in self.thumb.polys.iter().enumerate() {
            let color = self.thumb.colors[idx].unwrap_or(self.accent);
            if poly.len() < 3 {
                continue;
            }
            let path = Path::new(|b| {
                b.move_to(map(poly[0]));
                for &p in &poly[1..] {
                    b.line_to(map(p));
                }
                b.close();
            });
            frame.fill(&path, Color { a: 0.22, ..color });
            frame.stroke(&path, Stroke::default().with_width(1.6).with_color(color));
        }
        for &(a, b) in &self.thumb.lines {
            frame.stroke(
                &Path::line(map(a), map(b)),
                Stroke::default().with_width(0.95).with_color(self.ink),
            );
        }
        let mut occupied = Vec::<Rectangle>::new();
        let mut label = |position: Point, content: String, color: Color| {
            let width = content.chars().count() as f32 * 5.8 + 6.;
            let rect = Rectangle::new(
                Point::new(position.x - width / 2., position.y - 7.),
                Size::new(width, 14.),
            );
            if rect.x < 0.
                || rect.y < 0.
                || rect.x + width > bounds.width
                || rect.y + 14. > bounds.height
                || occupied.iter().any(|other| other.intersects(&rect))
            {
                return;
            }
            occupied.push(rect);
            frame.fill_text(canvas::Text {
                content,
                position,
                color,
                font: BARLOW_MEDIUM,
                size: iced::Pixels(10.5),
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        };
        for (pt, name) in &self.thumb.labels {
            label(map(*pt), name.clone(), self.ink);
        }
        for &(a, b) in &self.thumb.lines {
            let length = (a.0 - b.0).hypot(a.1 - b.1);
            if length * scale < 64. || (a.1 - b.1).abs() > 0.01 {
                continue;
            }
            let mut pos = map(((a.0 + b.0) / 2., a.1));
            pos.y += if a.1 < sy / 2. { -8. } else { 8. };
            label(pos, format!("{length:.1}′"), self.muted);
        }
        vec![frame.into_geometry()]
    }
}

pub fn layer<'a>(app: &'a App, size_class: SizeClass, d: Density) -> Option<Element<'a, Message>> {
    if !app.ui.start.open {
        return None;
    }
    let compact = matches!(size_class, SizeClass::Compact);

    let width = app.window_size.width;
    let small = width < 900.;
    let gap = if compact { 8. } else { 12. };
    let padding = if compact { 10. } else { 18. };
    let cols = match width {
        w if w >= 1240. => 4,
        w if w >= 930. => 3,
        w if w >= 640. => 2,
        _ => 1,
    };
    let mut caption = row![
        crate::icons::qat_logo(),
        text(crate::identity::display_name())
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_16)
            .color(tokens::text()),
        Space::new().width(Length::Fill)
    ]
    .spacing(SPACE_2)
    .align_y(Alignment::Center);
    if super::topbar::shows_custom_window_controls() {
        caption = caption.push(super::topbar::window_controls(app, compact));
    }
    let caption = iced::widget::mouse_area(caption)
        .on_press(Message::TitleDrag)
        .on_double_click(Message::ToggleMaximize);
    let first = row![
        kit::with_id(
            "new-sketch",
            start_action_row("plus", "New sketch", m(Msg::NewSketch), d)
        ),
        start_action_row("folder-simple", "Open file", m(Msg::OpenFile), d)
    ]
    .spacing(SPACE_2);
    let second = row![
        start_action_row("layout", "Import CAD", m(Msg::ImportCad), d),
        start_action_row("image", "Photo or plan", m(Msg::FromPhoto), d)
    ]
    .spacing(SPACE_2);
    let report = row![
        text("Appraise-It Pro")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_14)
            .color(tokens::text()),
        kit::text_button("Check", Some(m(Msg::CheckReport)), d)
    ]
    .spacing(SPACE_2)
    .align_y(Alignment::Center);
    let actions: Element<'a, Message> = if compact {
        column![first, second, report].spacing(SPACE_1).into()
    } else {
        row![first, second, Space::new().width(Length::Fill), report]
            .spacing(SPACE_2)
            .align_y(Alignment::Center)
            .into()
    };
    let matches = filtered_recent(&app.recent, &app.ui.start.search);
    let total = app.recent.len();
    let count = if app.ui.start.search.trim().is_empty() {
        total.to_string()
    } else {
        format!("{} of {total}", matches.len())
    };
    let heading = row![
        text("Recent sketches")
            .font(BARLOW_SEMIBOLD)
            .size(if compact { 18. } else { 22. })
            .color(tokens::text()),
        text(count)
            .font(BARLOW_MEDIUM)
            .size(TEXT_14)
            .color(tokens::muted())
    ]
    .spacing(SPACE_2)
    .align_y(Alignment::Center);
    let clear = kit::text_button(
        "Clear recent",
        (!app.recent.is_empty()).then_some(m(Msg::ClearRecent)),
        d,
    );
    let search = kit::with_id(
        "recent-search",
        kit::field(
            kit::FieldProps {
                label: "",
                value: &app.ui.start.search,
                placeholder: "Search recent sketches",
                on_input: Some(Box::new(|s| m(Msg::Search(s)))),
                on_submit: None,
                focused: false,
            },
            d,
        ),
    );

    let tools: Element<'a, Message> = if compact {
        column![
            row![heading, Space::new().width(Length::Fill), clear].align_y(Alignment::Center),
            search
        ]
        .spacing(SPACE_1)
        .into()
    } else {
        row![
            heading,
            Space::new().width(Length::Fill),
            container(search).width(if small { 250. } else { 360. }),
            clear
        ]
        .spacing(SPACE_2)
        .align_y(Alignment::Center)
        .into()
    };
    let status = match &app.ui.start.report {
        ReportStatus::Checking => Some("Checking Appraise-It Pro…".to_owned()),
        ReportStatus::Open(summary) => Some(summary.clone()),
        ReportStatus::Unavailable(reason) => Some(reason.clone()),
        ReportStatus::NoReport => Some("No open Appraise-It Pro report detected.".into()),
        ReportStatus::Idle => None,
    };
    let mut top = column![caption, kit::divider(), actions].spacing(SPACE_2);
    // Vertical allowance for the header, actions, search, footer and spacing.
    let mut reserved = if d == Density::Touch { 258. } else { 200. };
    if let Some(status) = status {
        let info = text(status)
            .color(tokens::muted())
            .size(TEXT_13)
            .font(BARLOW)
            .width(Length::Fill)
            .wrapping(text::Wrapping::None);
        let cta = matches!(app.ui.start.report, ReportStatus::Open(_)).then(|| {
            kit::primary_button(
                "Draw the sketch for this report",
                Some(m(Msg::DrawForReport)),
                d,
            )
        });
        reserved += if cta.is_some() { 52. } else { 26. };
        if compact {
            top = top.push(column![info].extend(cta).spacing(SPACE_1));
        } else {
            top = top.push(
                row![info]
                    .extend(cta)
                    .spacing(SPACE_2)
                    .align_y(Alignment::Center),
            );
        }
    }
    let top = top.push(kit::divider()).push(tools);
    let preview_h = if compact {
        200.
    } else {
        ((app.window_size.height - reserved - gap) / 2. - 68.).clamp(130., 420.)
    };
    let cards: Element<'a, Message> = if app.recent.is_empty() {
        container(
            column![
                text("No recent sketches yet")
                    .font(BARLOW_MEDIUM)
                    .size(TEXT_14)
                    .color(tokens::text()),
                text("Create a new sketch, open a file, or drop a .skx or .sketchie file anywhere on this window.")
                    .font(BARLOW)
                    .size(TEXT_12)
                    .color(tokens::muted()),
            ]
            .spacing(SPACE_1),
        )
        .padding(SPACE_4)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tokens::panel())),
            border: Border {
                color: tokens::rule(),
                width: 1.0,
                radius: RADIUS_TILE.into(),
            },
            ..container::Style::default()
        })
        .into()
    } else if matches.is_empty() {
        container(
            column![
                text("No matching sketches")
                    .font(BARLOW_MEDIUM)
                    .size(TEXT_14)
                    .color(tokens::text()),
                text("Clear the search or open another file.")
                    .font(BARLOW)
                    .size(TEXT_12)
                    .color(tokens::muted()),
                row![
                    kit::text_button("Clear search", Some(m(Msg::Search(String::new()))), d),
                    kit::text_button("Open a file", Some(m(Msg::OpenFile)), d),
                ]
                .spacing(SPACE_2),
            ]
            .spacing(SPACE_1),
        )
        .padding(SPACE_4)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tokens::panel())),
            border: Border {
                color: tokens::rule(),
                width: 1.0,
                radius: RADIUS_TILE.into(),
            },
            ..container::Style::default()
        })
        .into()
    } else {
        let mut grid = column![].spacing(gap).width(Length::Fill);
        for chunk in matches.chunks(cols) {
            let mut line = row![].width(Length::Fill).spacing(gap);
            for &(index, rec) in chunk {
                line = line.push(recent_card(app, index, rec, preview_h, d));
            }
            for _ in chunk.len()..cols {
                line = line.push(Space::new().width(Length::Fill));
            }
            grid = grid.push(line);
        }
        grid.into()
    };
    let show = crate::ui::dialogs::check_row(
        "Show this screen when Sketchy starts",
        !app.ui.start.hide_at_launch,
        |show| m(Msg::ShowAtLaunch(show)),
        d,
    );
    let blank = kit::with_id(
        "blank-canvas",
        kit::text_button("Blank canvas", Some(m(Msg::Close)), d),
    );
    let footer: Element<'a, Message> = if compact {
        column![show, blank].into()
    } else {
        row![show, Space::new().width(Length::Fill), blank]
            .align_y(Alignment::Center)
            .into()
    };
    let cards = container(cards)
        .padding(iced::Padding {
            right: 16.,
            ..iced::Padding::ZERO
        })
        .width(Length::Fill);
    let content: Element<'a, Message> = if compact || app.window_size.height < 530. {
        scrollable(
            column![top, cards, kit::divider(), footer]
                .spacing(gap)
                .padding(padding)
                .width(Length::Fill),
        )
        .height(Length::Fill)
        .into()
    } else {
        column![
            top,
            scrollable(cards)
                .id(GALLERY_ID)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new().width(12).scroller_width(12)
                ))
                .height(Length::Fill),
            kit::divider(),
            footer
        ]
        .spacing(gap)
        .padding([8., padding])
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
    };
    let screen = container(opaque(content))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(tokens::canvas())),
            ..container::Style::default()
        });

    let base = screen.into();
    if let Some(idx) = app.ui.start.options.filter(|&i| i < app.recent.len()) {
        let rec = &app.recent[idx];
        let mut actions = column![text(&rec.name)
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_14)
            .color(tokens::text())]
        .spacing(SPACE_2)
        .width(220);
        if let Some(path) = recent_location(rec) {
            actions = actions.push(text(path).font(BARLOW).size(TEXT_12).color(tokens::muted()));
        }
        let body = actions
            .push(kit::text_button(
                "Open sketch",
                Some(m(Msg::OpenRecent(idx))),
                d,
            ))
            .push(kit::text_button(
                "Remove from recent",
                Some(m(Msg::Remove(idx))),
                d,
            ));
        Some(kit::dropdown(
            base,
            "recent-options",
            kit::popover(body, RADIUS_TILE),
            m(Msg::Options(None)),
        ))
    } else {
        Some(
            iced::widget::stack![kit::isolate_operate(base)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }
}

fn start_action_row<'a>(
    icon: &'static str,
    label: &'static str,
    msg: Message,
    d: Density,
) -> Element<'a, Message> {
    let primary = matches!(msg, Message::Ui(crate::ui::Msg::Start(Msg::NewSketch)));
    let fg = if primary {
        tokens::on_accent()
    } else {
        tokens::text()
    };
    let body = row![
        crate::icons::mono(icon, 15.0, fg),
        text(label).font(BARLOW_MEDIUM).size(TEXT_13).color(fg),
    ]
    .spacing(SPACE_2)
    .align_y(Alignment::Center);

    button(
        container(body)
            .height(Length::Fixed(d.min_target().max(40.0)))
            .padding([0, 12])
            .align_y(Alignment::Center)
            .width(Length::Shrink),
    )
    .padding(0)
    .width(Length::Shrink)
    .on_press(msg)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered if primary => {
                crate::theme::over(iced::Color::WHITE, 0.12, tokens::accent())
            }
            _ if primary => tokens::accent(),
            button::Status::Hovered => tokens::hover(),
            button::Status::Pressed => tokens::pressed(),
            _ => tokens::panel(),
        })),
        border: Border {
            color: tokens::rule(),
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        text_color: tokens::text(),
        ..button::Style::default()
    })
    .into()
}

fn recent_card<'a>(
    app: &'a App,
    index: usize,
    rec: &'a RecentFile,
    preview_h: f32,
    d: Density,
) -> Element<'a, Message> {
    let thumb = app.ui.start.thumb_for(rec);
    let count = thumb.page_count.max(1);
    let mut summary = if count == 1 {
        "1 page".to_string()
    } else {
        format!("{count} pages")
    };
    if let Some(sf) = thumb.living_sf {
        summary.push_str(&format!(
            " · {}~{sf:.0} sf",
            if count > 1 { "Page 1 " } else { "" }
        ));
    }
    let date = display_time(rec.last_opened.split('T').next().unwrap_or_default());
    let preview = container(
        Canvas::new(ThumbCanvas {
            thumb,
            ink: tokens::text(),
            accent: tokens::focus(),
            muted: tokens::muted(),
        })
        .width(Length::Fill)
        .height(preview_h),
    )
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(tokens::canvas().into()),
        border: Border {
            radius: RADIUS_TILE.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    let options = kit::tooltip(
        kit::icon_button("dots-three", false, Some(m(Msg::Options(Some(index)))), d),
        "Sketch options",
        iced::widget::tooltip::Position::Top,
    );
    let options = kit::with_id(
        if app.ui.start.options == Some(index) {
            "recent-options".to_owned()
        } else {
            format!("recent-options-{index}")
        },
        options,
    );
    let title = text(&rec.name)
        .font(BARLOW_SEMIBOLD)
        .size(TEXT_16)
        .color(tokens::text())
        .width(Length::Fill)
        .wrapping(text::Wrapping::None);
    let metadata = row![
        text(summary)
            .font(BARLOW)
            .size(TEXT_12)
            .color(tokens::muted())
            .width(Length::Fill),
        text(date).font(BARLOW).size(TEXT_12).color(tokens::muted())
    ]
    .spacing(SPACE_1);
    let caption = column![
        row![container(title).clip(true).width(Length::Fill), options].align_y(Alignment::Center),
        metadata
    ]
    .padding([4, 10])
    .spacing(1);
    let content = column![preview, kit::divider(), caption].width(Length::Fill);
    button(content)
        .width(Length::Fill)
        .padding(2)
        .on_press(m(Msg::OpenRecent(index)))
        .style(move |_, status| {
            let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hov {
                    tokens::hover()
                } else {
                    tokens::panel()
                })),
                border: Border {
                    color: if hov || index == 0 {
                        tokens::accent()
                    } else {
                        tokens::rule()
                    },
                    width: 1.0,
                    radius: RADIUS_TILE.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtered_recent_keeps_original_indices_and_matches_locations() {
        let mut first = RecentFile::new("plan.sketchy", "{}").unwrap();
        first.path = Some("C:/Work/Alpha/plan.sketchy".into());
        let mut second = RecentFile::new("plan.sketchy", "{}").unwrap();
        second.path = Some("C:/Work/Beta/plan.sketchy".into());
        let third = RecentFile::new("cedar.sketchie", "{}").unwrap();
        let recent = vec![first, second, third];

        let all = filtered_recent(&recent, "");
        assert_eq!(all.len(), 3);
        assert_eq!(all.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1, 2]);

        let beta = filtered_recent(&recent, "BETA");
        assert_eq!(beta.len(), 1);
        assert_eq!(beta[0].0, 1, "filtered row keeps its original index");
        assert_eq!(beta[0].1.name, "plan.sketchy");

        let cedar = filtered_recent(&recent, "cedar");
        assert_eq!(cedar[0].0, 2);

        let none = filtered_recent(&recent, "missing");
        assert!(none.is_empty());
    }

    #[test]
    fn show_at_launch_defaults_on_and_the_untick_is_remembered() {
        crate::persist::with_temp_store(|| {
            assert!(!load_hide_at_launch(), "shown by default");
            let (mut app, _) = crate::App::boot(1.0);
            assert!(!app.ui.start.hide_at_launch);
            let _ = update(&mut app, Msg::ShowAtLaunch(false));
            assert!(app.ui.start.hide_at_launch);
            assert!(load_hide_at_launch(), "the untick persists");
            let (reopened, _) = crate::App::boot(1.0);
            assert!(reopened.ui.start.hide_at_launch);
            assert!(!reopened.ui.start.open, "hidden at the next launch");
            let _ = update(&mut app, Msg::ShowAtLaunch(true));
            assert!(!load_hide_at_launch());
        });
    }
}
