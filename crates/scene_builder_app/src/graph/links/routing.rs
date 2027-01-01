//! Link routing and link geometry for the graph canvas.
//!
//! `connector-routing` finds the any-angle route around the cards (a straight line where nothing
//! is in the way), `kurbo` rounds its corners and answers distance / length questions.

use std::collections::HashMap;

use connector_routing::sleeve::SleeveRouter;
use connector_routing::{Point as GridPoint, Rect as GridRect, check};
use egui::{Pos2, Stroke, Vec2};
use kurbo::{BezPath, Line, ParamCurve, ParamCurveArclen, ParamCurveNearest, PathEl, Point};
use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::package::scene::Scene;

use crate::config::constants;
use crate::theme::sizing;

const ACCURACY: f64 = 0.1;

/// Routed paths per source stage, one entry per link in `dest` order. `None` where the
/// destination has no node.
pub(crate) type LinkRoutes = HashMap<NanoID, Vec<Option<Vec<Pos2>>>>;

/// How many clearance distances detoured links are spread over, so that two links going round
/// the same card do not lie on top of each other.
const LANES: usize = 3;

/// The side of a card a link leaves or enters.
#[derive(Clone, Copy)]
enum End {
    Left,
    Right,
    Top,
}

fn grid(p: Pos2) -> GridPoint {
    GridPoint::new(p.x.round() as i32, p.y.round() as i32)
}

fn world(p: GridPoint) -> Pos2 {
    Pos2::new(p.x as f32, p.y as f32)
}

/// The card at `pos`, grown by `by` on every side.
fn card(pos: Pos2, by: i32) -> Option<GridRect> {
    let min = grid(pos);
    GridRect::try_new(
        min.x - by,
        min.y - by,
        min.x + sizing::NODE_CARD_W as i32 + by,
        min.y + sizing::NODE_CARD_H as i32 + by,
    )
}

/// The point on the card's border, and the end of the short straight stub leading out of it.
/// The router works between stub ends, so arrowheads meet the card square on.
fn anchor(pos: Pos2, end: End) -> (GridPoint, GridPoint) {
    let p = grid(pos);
    let (w, h) = (sizing::NODE_CARD_W as i32, sizing::NODE_CARD_H as i32);
    let stub = sizing::LINK_PORT_STUB as i32;
    match end {
        End::Left => (
            GridPoint::new(p.x, p.y + h / 2),
            GridPoint::new(p.x - stub, p.y + h / 2),
        ),
        End::Right => (
            GridPoint::new(p.x + w, p.y + h / 2),
            GridPoint::new(p.x + w + stub, p.y + h / 2),
        ),
        End::Top => (
            GridPoint::new(p.x + w / 2, p.y),
            GridPoint::new(p.x + w / 2, p.y - stub),
        ),
    }
}

/// The cards grown by the lane's clearance. The router rejects overlapping obstacles, so cards
/// that close together are merged into one.
fn obstacles(nodes: &HashMap<NanoID, Pos2>, lane: usize) -> Vec<GridRect> {
    let by = (sizing::LINK_CLEARANCE + lane as f32 * sizing::LINK_LANE_GAP) as i32;
    let mut cards: Vec<GridRect> = nodes.values().filter_map(|p| card(*p, by)).collect();
    cards.sort();
    let mut merged: Vec<GridRect> = Vec::with_capacity(cards.len());
    for mut rect in cards {
        while let Some(i) = merged.iter().position(|m| m.interiors_overlap(&rect)) {
            rect = rect.union(&merged.swap_remove(i));
        }
        merged.push(rect);
    }
    merged
}

struct Request {
    from: NanoID,
    slot: usize,
    start: GridPoint,
    out: GridPoint,
    into: GridPoint,
    end: GridPoint,
}

/// A triangulation of the free space around one lane's obstacles.
fn lane_router(obstacles: &[GridRect], requests: &[Request]) -> Option<SleeveRouter> {
    let ends: Vec<GridPoint> = requests
        .iter()
        .flat_map(|r| [r.out, r.into])
        .filter(|p| !obstacles.iter().any(|o| o.interior_contains(*p)))
        .collect();
    SleeveRouter::new(obstacles, &ends, sizing::LINK_COLUMN_GAP as u32)
        .map_err(|e| log::warn!("link routing failed: {e:?}"))
        .ok()
}

/// A card a column or more to the right of another.
fn ahead(a: Pos2, b: Pos2) -> bool {
    b.x - a.x > sizing::NODE_CARD_W
}

/// The sides a link leaves and enters by.
fn sides(from: Pos2, to: Pos2, to_itself: bool) -> (End, End) {
    if to_itself {
        (End::Right, End::Top)
    } else if ahead(from, to) || ahead(to, from) {
        (End::Right, End::Left)
    } else {
        (End::Right, End::Right)
    }
}

/// A link drawn straight from stub to stub, ignoring the cards in between.
fn direct_link(from: Pos2, to: Pos2, to_itself: bool) -> Vec<Pos2> {
    let (leave, enter) = sides(from, to, to_itself);
    let ((start, out), (end, into)) = (anchor(from, leave), anchor(to, enter));
    let mut points = vec![start, out, into, end];
    points.dedup();
    let points: Vec<Pos2> = points.into_iter().map(world).collect();
    rounded(&points)
}

/// While a card is dragged, redraw only its own links, without obstacle avoidance. A full
/// `route_links` every frame is too slow; the caller runs it once the card is dropped.
pub(crate) fn drag_links(
    routes: &mut LinkRoutes,
    nodes: &HashMap<NanoID, Pos2>,
    scene: &Scene,
    dragged: &NanoID,
) {
    for (id, node) in &scene.graph {
        let Some(&from) = nodes.get(id) else {
            continue;
        };
        for (slot, dest) in node.dest.iter().enumerate() {
            if id != dragged && dest != dragged {
                continue;
            }
            let Some(&to) = nodes.get(dest) else {
                continue;
            };
            // Same rule as `route_links`: a backward link of a two-way pair shares the forward line.
            let two_way = scene.graph.get(dest).is_some_and(|n| n.dest.contains(id));
            let path = if two_way && ahead(to, from) {
                let mut path = direct_link(to, from, false);
                path.reverse();
                path
            } else {
                direct_link(from, to, id == dest)
            };
            if let Some(entry) = routes.get_mut(id).and_then(|row| row.get_mut(slot)) {
                *entry = Some(path);
            }
        }
    }
}

/// Route every link of the scene in world space. The result depends only on card positions and
/// links, not on pan or zoom, so callers cache it.
pub(crate) fn route_links(nodes: &HashMap<NanoID, Pos2>, scene: &Scene) -> LinkRoutes {
    let mut routes = LinkRoutes::new();
    let mut requests = Vec::new();
    // (backward link, the forward link whose line it shares)
    let mut mirrored: Vec<((NanoID, usize), (NanoID, NanoID))> = Vec::new();
    // Sorted, so the routes do not depend on `HashMap` iteration order.
    let mut sources: Vec<&NanoID> = scene.graph.keys().collect();
    sources.sort_by(|a, b| a.0.cmp(&b.0));
    for id in sources {
        let Some(node) = scene.graph.get(id) else {
            continue;
        };
        let Some(&from) = nodes.get(id) else {
            continue;
        };
        routes.insert(id.clone(), vec![None; node.dest.len()]);
        for (slot, dest) in node.dest.iter().enumerate() {
            let Some(&to) = nodes.get(dest) else {
                continue;
            };
            let two_way = scene.graph.get(dest).is_some_and(|n| n.dest.contains(id));
            if two_way && ahead(to, from) {
                mirrored.push(((id.clone(), slot), (dest.clone(), id.clone())));
                continue;
            }
            let (leave, enter) = sides(from, to, id == dest);
            let ((start, out), (end, into)) = (anchor(from, leave), anchor(to, enter));
            requests.push(Request {
                from: id.clone(),
                slot,
                start,
                out,
                into,
                end,
            });
        }
    }

    let lanes: Vec<Vec<GridRect>> = (0..LANES).map(|lane| obstacles(nodes, lane)).collect();
    // Built on first use: a scene of straight links needs none.
    let mut routers: Vec<Option<Option<SleeveRouter>>> = (0..LANES).map(|_| None).collect();
    let mut detours = 0;
    for request in &requests {
        let straight = vec![request.out, request.into];
        let middle = if check::polyline(&straight, &lanes[0]).is_ok() {
            straight
        } else {
            let lane = detours % LANES;
            detours += 1;
            // A wide lane can close a narrow passage; the tightest lane is the fallback.
            [lane, 0]
                .into_iter()
                .find_map(|l| {
                    routers[l]
                        .get_or_insert_with(|| lane_router(&lanes[l], &requests))
                        .as_ref()?
                        .route(request.out, request.into)
                })
                // Boxed in (cards on top of each other): straight, so the link stays usable.
                .unwrap_or(straight)
        };
        let mut points = vec![request.start];
        points.extend(middle);
        points.push(request.end);
        points.dedup();
        let points: Vec<Pos2> = points.into_iter().map(world).collect();
        if let Some(slot) = routes
            .get_mut(&request.from)
            .and_then(|row| row.get_mut(request.slot))
        {
            *slot = Some(rounded(&points));
        }
    }

    // Two-way pairs: the backward link is the forward line, walked the other way.
    for ((from, slot), (fwd_from, fwd_to)) in mirrored {
        let index = scene
            .graph
            .get(&fwd_from)
            .and_then(|n| n.dest.iter().position(|d| *d == fwd_to));
        let path = index
            .and_then(|i| routes.get(&fwd_from)?.get(i)?.clone())
            .map(|mut p| {
                p.reverse();
                p
            });
        if let Some(entry) = routes.get_mut(&from).and_then(|row| row.get_mut(slot)) {
            *entry = path;
        }
    }
    routes
}

fn kurbo_point(p: Pos2) -> Point {
    Point::new(f64::from(p.x), f64::from(p.y))
}

fn egui_point(p: Point) -> Pos2 {
    Pos2::new(p.x as f32, p.y as f32)
}

/// Round the corners of a polyline and flatten it for drawing and hit-testing.
fn rounded(points: &[Pos2]) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut path = BezPath::new();
    path.move_to(kurbo_point(points[0]));
    for w in points.windows(3) {
        let (prev, p, next) = (kurbo_point(w[0]), kurbo_point(w[1]), kurbo_point(w[2]));
        let (before, after) = (Line::new(p, prev), Line::new(p, next));
        let (in_len, out_len) = (before.arclen(ACCURACY), after.arclen(ACCURACY));
        let r = f64::from(sizing::LINK_CORNER_RADIUS)
            .min(in_len * 0.5)
            .min(out_len * 0.5);
        if r < 0.5 {
            path.line_to(p);
            continue;
        }
        path.line_to(before.eval(r / in_len));
        path.quad_to(p, after.eval(r / out_len));
    }
    path.line_to(kurbo_point(points[points.len() - 1]));

    let mut out = Vec::new();
    kurbo::flatten(path.iter(), 0.25, |el| {
        if let PathEl::MoveTo(p) | PathEl::LineTo(p) = el {
            out.push(egui_point(p));
        }
    });
    out
}

/// Where the rubber band starts while an arrowhead is dragged: the source card's side facing
/// the pointer.
pub(crate) fn rubber_band_start(pos: Pos2, pointer: Pos2) -> Pos2 {
    let x = if pointer.x >= pos.x + sizing::NODE_CARD_W * 0.5 {
        pos.x + sizing::NODE_CARD_W
    } else {
        pos.x
    };
    Pos2::new(x, pos.y + sizing::NODE_CARD_H * 0.5)
}

/// Zoom factor applied to the arrowhead size.
fn arrow_zoom(zoom: f32) -> f32 {
    zoom.min(constants::LINK_STROKE_ZOOM_MAX)
}

/// Draw a link with an arrowhead at the end.
pub(crate) fn draw_link_path(painter: &egui::Painter, path: &[Pos2], stroke: Stroke, zoom: f32) {
    if path.len() < 2 {
        return;
    }
    painter.add(egui::Shape::line(path.to_vec(), stroke));

    let tip = *path.last().unwrap();
    let prev = path[path.len() - 2];
    let dir = tip - prev;
    if dir.length_sq() > 0.0 {
        let dir = dir.normalized();
        let side = Vec2::new(-dir.y, dir.x);
        // Arrowhead size scales with zoom for a consistent look.
        let len = sizing::LINK_ARROW_LEN * arrow_zoom(zoom);
        let half_h = sizing::LINK_ARROW_HALF_H * arrow_zoom(zoom);
        let p1 = tip - dir * len + side * half_h;
        let p2 = tip - dir * len - side * half_h;
        painter.add(egui::Shape::convex_polygon(
            vec![tip, p1, p2],
            stroke.color,
            Stroke::NONE,
        ));
    }
}

/// The grab handle of a link's arrowhead in screen space: its centre and hit radius.
/// Used to select an arrowhead or drag it onto another node to re-route the link.
pub(crate) fn arrowhead_handle(path: &[Pos2], zoom: f32) -> Option<(Pos2, f32)> {
    if path.len() < 2 {
        return None;
    }
    let tip = *path.last().unwrap();
    let dir = tip - path[path.len() - 2];
    if dir.length_sq() <= 0.0 {
        return None;
    }
    let len = sizing::LINK_ARROW_LEN * arrow_zoom(zoom);
    let center = tip - dir.normalized() * len * 0.5;
    // Slightly larger than the drawn triangle, so it is easy to grab.
    Some((center, (len * 0.75).max(8.0)))
}

/// Minimum distance from `p` to the polyline `path`. Used for link hit-testing.
pub(crate) fn dist_to_polyline(p: Pos2, path: &[Pos2]) -> f32 {
    path.windows(2)
        .map(|w| {
            Line::new(kurbo_point(w[0]), kurbo_point(w[1]))
                .nearest(kurbo_point(p), ACCURACY)
                .distance_sq
        })
        .fold(f64::MAX, f64::min)
        .sqrt() as f32
}

/// Point at fraction `t` (0..=1) along the polyline, by length.
pub(crate) fn polyline_point_at(path: &[Pos2], t: f32) -> Option<Pos2> {
    let segments = || {
        path.windows(2)
            .map(|w| Line::new(kurbo_point(w[0]), kurbo_point(w[1])))
    };
    let total: f64 = segments().map(|l| l.arclen(ACCURACY)).sum();
    if path.len() < 2 || total <= 0.0 {
        return path.first().copied();
    }
    let mut remaining = total * f64::from(t.clamp(0.0, 1.0));
    for line in segments() {
        let len = line.arclen(ACCURACY);
        if remaining <= len && len > 0.0 {
            return Some(egui_point(line.eval(remaining / len)));
        }
        remaining -= len;
    }
    path.last().copied()
}
