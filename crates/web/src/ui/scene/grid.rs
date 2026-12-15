use crate::prelude::*;

use std::cell::{OnceCell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use crate::ui::elements::{Canvas, FillRule, Viewer2};
use crate::ui::js::{IEventTarget, INode, IObject, cfc, css, pass_ref, window};
use crate::util::*;
use lari::{Vec2, vec2, vec2_cast};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlCanvasElement;

pub async fn to_clipboard(grid: &lari::Grid) -> Result<(), String> {
    let w = window();
    if !w.is_secure_context() {
        let msg = "unable to use clipboard functionality due to not being in a `Secure Context`\n\
            for more information see: \
            https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Secure_Contexts";
        eprintln!("{msg}");
        Err(msg)?
    }

    let mut text = vec![];
    grid.save(&mut text).unwrap();

    let out = bytes_to_text(text);

    let nav: js_sys::Object = w.get_attr("navigator")?;
    let clip: js_sys::Object = nav.get_attr("clipboard")?;
    let write: js_sys::Function = clip.get_attr("writeText")?;
    let write: js_sys::Promise = write
        .call(&clip, (&out.into(),))
        .unwrap()
        .dyn_into()
        .unwrap();

    let out = write.await;
    if out.is_ok() {
        Ok(())
    } else {
        let msg = "failed to write to clipboard";
        eprintln!("{msg}");
        Err(msg)?
    }
}
pub async fn from_clipboard() -> Result<lari::Grid, String> {
    let w = window();
    if !w.is_secure_context() {
        return Err(
            "unable to use clipboard functionality due to not being in a `Secure Context`\n\
            for more information see: \
            https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Secure_Contexts"
                .to_owned(),
        );
    }

    let nav: js_sys::Object = w.get_attr("navigator")?;
    let clip: js_sys::Object = nav.get_attr("clipboard")?;
    let read: js_sys::Function = clip.get_attr("readText")?;
    let text: js_sys::Promise = read.call(&clip, ()).unwrap().dyn_into().unwrap();

    let text = text.await.unwrap();

    use crate::util::ZBase64Error::*;
    let data = text_to_bytes(text.as_string().expect("text should always be a string")).map_err(
        |err| match err {
            Base64(_decode_error) => "invalid base64 string".to_owned(),
            Zlib(_error) => "successfully decoded base64, but was not in a zlib format".to_owned(),
        },
    )?;

    lari::Grid::load(&mut data.as_slice())
        .map_err(|_| "decoded text, but was not able to load it into a grid".to_owned())
}

#[derive(Debug)]
pub struct Grid {
    data: Rc<RefCell<lari::Grid>>,
    show_lines: bool,

    viewer: Rc<Viewer2>,

    stopped_sel: bool,
    rsel: Option<(Vec2<f64>, Vec2<f64>)>,

    action_log: VecDeque<Action>,
    action_idx: usize,
}
pass_ref!(Grid => HtmlCanvasElement | viewer.canvas());
impl Grid {
    pub const CELL_SIZE: f64 = 50.0;
    const LINE_WIDTH: f64 = 2.0;
    const DEAD_COLOR: &str = "#0f0f0f";
    const ALIVE_COLOR: &str = "#f0f0f0";
    const LINE_COLOR: &str = "#808080";

    const RSEL_WIDTH: f64 = 1.0;
    const RSEL_COLOR: &str = "#ff0000";

    pub fn new_static(parent: &impl INode, grid: lari::Grid) -> Rc<RefCell<Self>> {
        Self::new(parent, grid, false)
    }
    pub fn new_playable(parent: &impl INode, grid: lari::Grid) -> Rc<RefCell<Self>> {
        Self::new(parent, grid, true)
    }

    fn new(parent: &impl INode, grid: lari::Grid, interactive: bool) -> Rc<RefCell<Self>> {
        let canvas = Canvas::new(parent);

        css!(#(canvas.as_ref()) {
            "width": "100%";
            "height": "100%";
        });

        let grid = Rc::new(RefCell::new(grid));

        let out: Rc<OnceCell<Rc<RefCell<Self>>>> = Rc::default();

        let draw = cfc!(clone out, grid, canvas in |viewer: &Viewer2| {
            let aabb = viewer.viewport_aabb();
            let grid = grid.borrow();
            let out = out.get().unwrap().borrow();
            let show_lines = out.show_lines;

            let cells = grid.alive()
                .filter(|pos| {
                    let pos = vec2![pos.x as f64, pos.y as f64] * Self::CELL_SIZE;
                    let cell_aabb = (pos, pos + Self::CELL_SIZE);
                    in_aabb(aabb, pos) || aabb_intersect(aabb, cell_aabb)
                });

            let ctx = viewer.ctx();

            // draw all cells as dead
            ctx.set_fill_color(Self::DEAD_COLOR);
            ctx.fill_rect((vec2![0.0, 0.0], canvas.dim()));

            // the performance cost of drawing multiple cells as one
            // (can) increase as the scale gets smaller, but the effect
            // also becomes less noticeable.
            // so stop applying the effect once the scale gets
            // arbitrarily too small.
            ctx.set_fill_color(Self::ALIVE_COLOR);
            if show_lines || viewer.get_scale() < 0.04 {
                for pos in cells {
                    let pos = vec2![pos.x as f64, pos.y as f64] * Self::CELL_SIZE;
                    let (a, b) = (pos, pos + Self::CELL_SIZE);
                    let (a, b) = (viewer.world_to_canvas(a), viewer.world_to_canvas(b));
                    ctx.fill_rect((a, b));
                }
            } else {
                flood_fill_cells(cells.copied(), |mut lines| {
                    ctx.begin();
                    while let Some(line) = lines.pop() {
                        macro_rules! with_canvas_pos {
                            ($($func:tt).*($pos:expr)) => {
                                $($func).*(viewer.world_to_canvas(vec2_cast!($pos => f64) * Self::CELL_SIZE))
                            };
                        }

                        with_canvas_pos!(ctx.move_to(line.a));
                        with_canvas_pos!(ctx.line_to(line.b));

                        let mut prev = line.b;
                        loop {
                            let curr = lines
                                .extract_if(.., |other| other.a == prev || other.b == prev)
                                .next();
                            if let Some(curr) = curr {
                                let curr = if curr.a == prev { curr.b } else { curr.a };
                                with_canvas_pos!(ctx.line_to(curr));

                                prev = curr;
                            } else {
                                break;
                            }
                        }

                        with_canvas_pos!(ctx.line_to(line.a));
                    }
                    ctx.fill_with_rule(FillRule::EvenOdd);
                });
            }

            if show_lines {
                let (width, height) = canvas.dim().into();
                let delta = aabb.1 - aabb.0;
                let stride = Self::CELL_SIZE * viewer.get_scale();
                let line_width = Self::LINE_WIDTH * viewer.get_scale();

                if line_width > 0.10 {
                    ctx.set_stroke_color(Self::LINE_COLOR);
                    ctx.set_stroke_width(line_width);
                    ctx.begin();

                    let mut pos = vec2![aabb.0.x - aabb.0.x % Self::CELL_SIZE - Self::CELL_SIZE, 0.0];
                    pos = viewer.world_to_canvas(pos);
                    pos.y = 0.0;
                    for _ in 0..(delta.x / Self::CELL_SIZE + 1.0).ceil() as u64 {
                        pos.x += stride;

                        ctx.move_to(pos);
                        ctx.line_to(pos + vec2![0.0, height]);
                    }

                    let mut pos = vec2![0.0, aabb.0.y - aabb.0.y % Self::CELL_SIZE - Self::CELL_SIZE];
                    pos = viewer.world_to_canvas(pos);
                    pos.x = 0.0;
                    for _ in 0..(delta.y / Self::CELL_SIZE + 1.0).ceil() as u64 {
                        pos.y += stride;

                        ctx.move_to(pos);
                        ctx.line_to(pos + vec2![width, 0.0]);
                    }

                    ctx.stroke();
                }
            }

            // draw rectangle selection
            if let Some((start, end)) = out.get_selection() {
                let start = viewer.world_to_canvas(vec2_cast![start => f64] * Self::CELL_SIZE);
                let end = viewer.world_to_canvas(vec2_cast![end => f64] * Self::CELL_SIZE);

                ctx.set_stroke_color(Self::RSEL_COLOR);
                ctx.set_stroke_width(Self::RSEL_WIDTH);
                ctx.stroke_rect((start, end));
            }
        });

        let viewer = Viewer2::new(canvas.clone(), draw, interactive);
        out.set(Rc::new(RefCell::new(Self {
            data: grid.clone(),
            show_lines: false,
            viewer: viewer.clone(),
            action_log: Default::default(),
            action_idx: 0,
            stopped_sel: true,
            rsel: None,
        })))
        .unwrap();
        let out = out.get().unwrap().clone();

        canvas.set_attr("draggable", JsValue::from("true")).unwrap();
        canvas.listen(
            "dragstart",
            cfc!(clone out, viewer in |e| {
                let e: web_sys::DragEvent = JsCast::unchecked_from_js(e);
                if interactive {
                    e.prevent_default();
                    return;
                }

                // translate the grid so that it matches the visual drag
                let mpos: Vec2<f64> = (e.offset_x() as f64, e.offset_y() as f64).into();
                let pos = vec2_cast![viewer.canvas_to_world(mpos) / Self::CELL_SIZE => i64];
                let grid = lari::Grid::from_iter(out.borrow().inner().alive().copied().map(|p| p - pos));

                let mut raw = vec![];
                grid.save(&mut raw).unwrap();
                let text = bytes_to_text(&raw);

                let data_transfer = e.data_transfer().unwrap();
                data_transfer.set_data("text/plain", &text).unwrap();
            }),
        ).unwrap();

        if !interactive {
            return out;
        }

        // toggle cell on mouse click
        canvas.on_mousedown(cfc!(clone out, grid, viewer in |e| {
            let mut out = out.borrow_mut();

            let mpos: Vec2<f64> = (e.offset_x() as f64, e.offset_y() as f64).into();

            let lmb = (e.buttons() & 1) > 0;
            let shift = e.shift_key();

            if lmb && !shift {
                let pos = viewer.canvas_to_world(mpos) / Self::CELL_SIZE;
                let pos = (pos.x.floor() as i64, pos.y.floor() as i64).into();

                let alive = grid.borrow_mut().get(&pos);
                let action = Action::SetCell(pos, !alive);

                out.do_action(action);
            }
        }));

        // selection ui logic
        canvas.on_mousemove(cfc!(clone out, viewer in |e| {
            let mut out = out.borrow_mut();

            let mpos: Vec2<f64> = (e.offset_x() as f64, e.offset_y() as f64).into();

            let lmb = (e.buttons() & 1) > 0;
            let _rmb = (e.buttons() & 2) > 0;
            let shift = e.shift_key();

            let pos = viewer.canvas_to_world(mpos) / Self::CELL_SIZE;

            let rsel = lmb && shift;
            if (out.stopped_sel || out.rsel.is_none()) && rsel {
                out.rsel = Some((pos, pos));
                out.stopped_sel = false;
                viewer.set_dirty();
            } else if !rsel {
                if lmb {
                    out.rsel = None;
                }
                out.stopped_sel = true;
                viewer.set_dirty();
            } else if rsel && let Some(rsel) = out.rsel.as_mut() && rsel.1 != pos {
                rsel.1 = pos;
                viewer.set_dirty();
            }
        }));
        canvas.on_mousedown(cfc!(clone out, viewer in |e| {
            let mut out = out.borrow_mut();

            let lmb = (e.buttons() & 1) > 0;
            let _shift = e.shift_key();

            if lmb {
                out.rsel = None;
                out.stopped_sel = true;
                viewer.set_dirty();
            }
        }));

        canvas
            .listen("dragover", |e| {
                let e: web_sys::DragEvent = JsCast::unchecked_from_js(e);
                e.prevent_default();
            })
            .unwrap();
        canvas.listen("drop", cfc!(clone out, viewer in |e| {
            let e: web_sys::DragEvent = JsCast::unchecked_from_js(e);
            e.prevent_default();

            let data_transfer = e.data_transfer().unwrap();

            let text = data_transfer.get_data("text/plain").unwrap();

            if let Ok(Ok(grid)) =
                text_to_bytes(&text).map(|bytes| lari::Grid::load(&mut std::io::Cursor::new(bytes)))
            {
                let mut out = out.borrow_mut();
                let mut out_grid = out.inner_mut().clone();
                let before = out_grid.clone();

                // translate grid to be at the mouse cursor
                let mpos: Vec2<f64> = (e.offset_x() as f64, e.offset_y() as f64).into();
                let pos = vec2_cast![viewer.canvas_to_world(mpos) / Self::CELL_SIZE => i64];
                let grid = lari::Grid::from_iter(grid.alive().map(|&p| p + pos));

                // clear all cells that are in the grid's way
                let aabb = grid.aabb();
                for &pos in before.alive().filter(|&&pos| in_aabb(aabb, pos)) {
                    out_grid.set(pos, false);
                }
                for &pos in grid.alive() {
                    out_grid.set(pos, true);
                }

                let action = Action::SetGrid {
                    from: before.clone(),
                    to: out_grid,
                };
                drop(before);
                out.do_action(action);
            } else {
                eprintln!("unable to convert draggable data into a grid");
            }
        })).unwrap();

        window().on_keydown(cfc!(async clone out, grid in |e| {
            let key: String = e
                .get_attr::<js_sys::JsString>("key")
                .unwrap()
                .as_string()
                .unwrap();
            let ctrl: bool = e.get_attr::<js_sys::Boolean>("ctrlKey").unwrap().into();
            let _shift: bool = e.get_attr::<js_sys::Boolean>("shiftKey").unwrap().into();

            let copy = key == "c" && ctrl;
            let paste = key == "v" && ctrl;
            let cut = key == "x" && ctrl;
            let undo = key == "z" && ctrl;
            let redo = ctrl && (key == "Z" || key == "y");

            let selection = out.borrow().get_selection();

            // copy selection
            if (copy || cut)
                && let Some(sel) = selection
            {
                let grid = {
                    let x_bound = sel.0.x..sel.1.x;
                    let y_bound = sel.0.y..sel.1.y;

                    let sel = grid.borrow()
                        .alive()
                        .filter(|pos| x_bound.contains(&pos.x) && y_bound.contains(&pos.y))
                        .copied()
                        .collect::<HashSet<_>>();

                    if cut {
                        let action = Action::MultiSetCell(
                            sel.iter().map(|pos| (*pos, false)).collect(),
                        );
                        out.borrow_mut().do_action(action);
                    }

                    lari::Grid::from_iter(
                        sel.into_iter().map(|pos| {
                            (pos.x - x_bound.start, pos.y - y_bound.start).into()
                        }),
                    )
                };

                let _ = to_clipboard(&grid).await;
            }

            // paste
            if paste && let Ok(new_grid) = from_clipboard().await {
                let action = Action::SetGrid {
                    from: grid.borrow().clone(),
                    to: new_grid,
                };

                let mut out = out.borrow_mut();
                out.do_action(action);

                out.rsel = None;
            }

            if undo {
                out.borrow_mut().undo_action();
            }

            if redo {
                out.borrow_mut().redo_action();
            }
        }));

        out
    }

    pub fn step(&mut self, count: usize) {
        self.viewer.set_dirty();
        self.data.borrow_mut().step(count)
    }
    pub fn inner(&self) -> impl std::ops::Deref<Target = lari::Grid> {
        self.data.borrow()
    }
    pub fn inner_mut(&self) -> impl std::ops::DerefMut<Target = lari::Grid> {
        self.data.borrow_mut()
    }

    pub fn get_show_lines(&self) -> bool {
        self.show_lines
    }
    pub fn set_show_lines(&mut self, value: bool) {
        if self.show_lines != value {
            self.viewer.set_dirty();
        }
        self.show_lines = value;
    }

    pub fn viewer(&self) -> &Viewer2 {
        &self.viewer
    }

    fn get_selection(&self) -> Option<(Vec2<i64>, Vec2<i64>)> {
        self.rsel.map(|(start, end)| {
            (
                (
                    start.x.min(end.x).floor() as i64,
                    start.y.min(end.y).floor() as i64,
                )
                    .into(),
                (
                    start.x.max(end.x).ceil() as i64,
                    start.y.max(end.y).ceil() as i64,
                )
                    .into(),
            )
        })
    }

    fn apply_action(&mut self) {
        let mut grid = self.data.borrow_mut();

        match self.action_log[self.action_idx] {
            Action::SetCell(pos, value) => grid.set(pos, value),
            Action::MultiSetCell(ref delta) => {
                delta.iter().for_each(|&(pos, value)| grid.set(pos, value))
            }
            Action::SetGrid { ref to, .. } => *grid = to.clone(),
        }
        self.viewer.set_dirty();
        self.action_idx += 1;
    }
    fn unapply_action(&mut self) {
        let mut grid = self.data.borrow_mut();

        self.action_idx -= 1;
        match self.action_log[self.action_idx] {
            Action::SetCell(pos, value) => grid.set(pos, !value),
            Action::MultiSetCell(ref delta) => {
                delta.iter().for_each(|&(pos, value)| grid.set(pos, !value))
            }
            Action::SetGrid { ref from, .. } => *grid = from.clone(),
        }
        self.viewer.set_dirty();
    }

    const MAX_UNDOS: usize = 100;
    fn do_action(&mut self, action: Action) {
        self.action_log.drain(self.action_idx..);

        let next_len = self.action_log.len() + 1;
        let overflow = next_len - next_len.min(Self::MAX_UNDOS);
        self.action_log.drain(..overflow);
        self.action_idx -= overflow;

        self.action_log.push_back(action);
        self.apply_action();
    }
    fn undo_action(&mut self) {
        if self.action_idx == 0 {
            // we're already at the start of the undo list
            // so do nothing
            return;
        }

        self.unapply_action();
    }
    fn redo_action(&mut self) {
        if self.action_idx >= self.action_log.len() {
            // we're already at the end of the undo list
            // so do nothing
            return;
        }

        self.apply_action();
    }
}

#[derive(Debug)]
enum Action {
    SetCell(Vec2, bool),
    MultiSetCell(Vec<(Vec2, bool)>),
    SetGrid { from: lari::Grid, to: lari::Grid },
}

#[derive(Clone)]
struct Line {
    a: Vec2,
    b: Vec2,
}
impl Line {
    fn new(a: Vec2, b: Vec2) -> Self {
        Self { a, b }
    }

    fn parallel(&self, other: &Self) -> bool {
        (self.a.x == self.b.x && other.a.x == other.b.x)
            || (self.a.y == self.b.y && other.a.y == other.b.y)
    }

    fn joint(&self, other: &Self) -> bool {
        self.a == other.a || self.a == other.b || self.b == other.a || self.b == other.b
    }

    fn join(&mut self, other: &Self) {
        if self.a == other.a {
            self.a = other.b;
        } else if self.a == other.b {
            self.a = other.a;
        } else if self.b == other.a {
            self.b = other.b;
        } else if self.b == other.b {
            self.b = other.a;
        } else {
            unreachable!();
        }
    }
}
impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let a = self.a.min(self.b);
        let b = self.a.max(self.b);
        write!(f, "({}, {}) <-> ({}, {})", a.x, a.y, b.x, b.y)
    }
}
impl PartialEq for Line {
    fn eq(&self, other: &Self) -> bool {
        (self.a == other.a && self.b == other.b) || (self.a == other.b && self.b == other.a)
    }
}
impl Eq for Line {}
impl PartialOrd for Line {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Line {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.a
            .min(self.b)
            .cmp(&other.a.min(other.b))
            .then(self.a.max(self.b).cmp(&other.a.max(other.b)))
    }
}

fn merge_lines(lines: &mut Vec<Line>) {
    let mut i = 0;
    while i < lines.len() {
        let others = (i + 1..lines.len())
            .rev()
            .filter(|&j| lines[i].joint(&lines[j]) && lines[i].parallel(&lines[j]))
            .collect::<Vec<_>>();

        if others.is_empty() {
            i += 1;
        } else {
            for j in others {
                let other = lines.remove(j);
                lines[i].join(&other);
            }
        }
    }
}

fn exact_contour(lines: &mut Vec<Line>) {
    lines.sort_unstable();

    // only retain elements which are distinct
    // (which is not the same as Vec::dedup)
    let mut i = 0;
    while i + 1 < lines.len() {
        if lines[i] != lines[i + 1] {
            i += 1;
            continue;
        }

        let count = 2 + lines[i + 2..]
            .iter()
            .take_while(|&x| x == &lines[i])
            .count();
        lines.drain(i..i + count);
    }
}

fn aabb_corners<T: Copy>(aabb: (Vec2<T>, Vec2<T>)) -> [Vec2<T>; 4] {
    [
        aabb.0,
        vec2![aabb.1.x, aabb.0.y],
        aabb.1,
        vec2![aabb.0.x, aabb.1.y],
    ]
}

fn aabb_lines(aabb: (Vec2<i64>, Vec2<i64>)) -> [Line; 4] {
    let corners = aabb_corners(aabb);
    [
        Line::new(corners[0], corners[1]),
        Line::new(corners[1], corners[2]),
        Line::new(corners[2], corners[3]),
        Line::new(corners[3], corners[0]),
    ]
}

const EPSILON: f64 = 1e-20; // very abitrary
fn feq(lhs: f64, rhs: f64) -> bool {
    // far from a good solution, but good enough for our use case
    (lhs - rhs).abs() < EPSILON
}
fn veq(lhs: Vec2<f64>, rhs: Vec2<f64>) -> bool {
    feq(lhs.x, rhs.x) && feq(lhs.y, rhs.y)
}

fn mag2(vec: Vec2<f64>) -> f64 {
    vec.x.powi(2) + vec.y.powi(2)
}

/// Project `vec` onto `axis`.
///
/// Which is to say, `axis` and the returned [Vec2] will have the same normal vector.
fn project_onto(vec: Vec2<f64>, axis: Vec2<f64>) -> Vec2<f64> {
    let mag2 = axis.x.powi(2) + axis.y.powi(2);
    let dot = vec.x * axis.x + vec.y * axis.y;

    axis * (mag2 * dot)
}
fn point_on_line(mut point: Vec2<f64>, line: (Vec2<f64>, Vec2<f64>)) -> bool {
    point -= line.0;
    let line = line.1 - line.0;

    let p = project_onto(point, line);

    veq(p, point) && mag2(point) < 1.0
}
fn lines_intersect(a: (Vec2<f64>, Vec2<f64>), b: (Vec2<f64>, Vec2<f64>)) -> bool {
    // if we are given a line that's actually a point; only see if the 'point' is on the other line
    if veq(a.0, a.1) {
        return point_on_line(a.0, b);
    } else if veq(b.0, b.1) {
        return point_on_line(b.0, a);
    }

    // the math here is derived by setting the lerp of each line equal to each other
    // and solving for one of the "t" variables.

    let numerator = (a.1.x - a.0.x) * (b.0.y - a.0.y) - (b.0.x - a.0.x) * (a.1.y - a.0.y);
    let denominator = (b.1.x - b.0.x) * (a.1.y - a.0.y) - (a.1.x - a.0.x) * (b.1.y - b.0.y);

    // if the denominator is zero, then either
    // 1) one of the lines is actually a point
    // 2) the lines are parallel to each other
    // the first case is early returned, hence we know the lines must be parallel.
    // this means that the lines can only intersect if any of the end points lies on the other line.
    if feq(denominator, 0.0) {
        return point_on_line(a.0, b)
            || point_on_line(a.1, b)
            || point_on_line(b.0, a)
            || point_on_line(b.1, a);
    }

    let lerp_arg = numerator / denominator;
    if lerp_arg > 1.0 {
        return false;
    }

    let intersection = (b.1 - b.0) * lerp_arg + b.0;
    point_on_line(intersection, a)
}

fn aabb_intersect(a: (Vec2<f64>, Vec2<f64>), b: (Vec2<f64>, Vec2<f64>)) -> bool {
    let a_corners = aabb_corners(a);
    let a_lines = [
        (a_corners[0], a_corners[1]),
        (a_corners[1], a_corners[2]),
        (a_corners[2], a_corners[3]),
        (a_corners[3], a_corners[0]),
    ];

    let b_corners = aabb_corners(b);
    let b_lines = [
        (b_corners[0], b_corners[1]),
        (b_corners[1], b_corners[2]),
        (b_corners[2], b_corners[3]),
        (b_corners[3], b_corners[0]),
    ];

    for a in a_lines {
        for b in b_lines {
            if lines_intersect(a, b) {
                return true;
            }
        }
    }
    false
}

fn in_aabb<T: Copy + PartialOrd>(aabb: (Vec2<T>, Vec2<T>), pos: Vec2<T>) -> bool {
    pos.x >= aabb.0.x && pos.x <= aabb.1.x && pos.y >= aabb.0.y && pos.y <= aabb.1.y
}

fn flood_fill_cells(cells: impl Iterator<Item = Vec2>, mut callback: impl FnMut(Vec<Line>)) {
    use std::collections::HashSet;

    let mut unused = HashSet::<Vec2>::from_iter(cells);
    let iter = Vec::from_iter(unused.iter().copied());

    for pos in iter {
        // skip this `pos` if it has already been used
        if !unused.remove(&pos) {
            continue;
        }

        // flood fill via taxicab neighbors
        let mut taxi_group: Vec<Vec2> = vec![pos];
        let mut i = 0;
        while i < taxi_group.len() {
            let origin = taxi_group[i];

            taxi_group.extend(
                [vec2![-1, 0], vec2![1, 0], vec2![0, -1], vec2![0, 1]]
                    .into_iter()
                    .filter_map(|offset| unused.take(&(offset + origin))),
            );

            i += 1;
        }

        // transform group of cells into a group of reduced distinct lines
        let mut lines = taxi_group
            .into_iter()
            .map(|pos| (pos, pos + vec2![1, 1]))
            .flat_map(|aabb| aabb_lines(aabb).into_iter())
            .collect::<Vec<_>>();
        exact_contour(&mut lines);
        merge_lines(&mut lines);

        callback(lines);
    }
}
