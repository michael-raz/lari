use crate::prelude::*;

use js_sys::Promise;
use lari::{Vec2, vec2, vec2_cast};
use std::cell::{Ref, RefCell};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
pub use web_sys::CanvasRenderingContext2d;
use web_sys::{Element, HtmlCanvasElement};

use crate::ui::js::*;
use crate::ui::pass_ref;

pub struct Button(Element);
pass_ref!(Button => Element);
impl Button {
    pub fn new(parent: &impl INode, text: impl AsRef<str>) -> Self {
        let out = Self(from_tag("button").unwrap());

        out.set(text);
        parent.append_child(&out);

        out
    }

    pub fn set(&self, text: impl AsRef<str>) {
        self.set_attr("innerText", JsString::from(text.as_ref()));
    }
}

pub struct Slider(Element);
pass_ref!(Slider => Element);
impl Slider {
    pub fn new(parent: &impl INode) -> Self {
        let out = Self(from_tag("input").unwrap());

        out.set_attr("type", JsString::from("range"));
        parent.append_child(&out);

        out
    }

    pub fn get(&self) -> String {
        self.get_attr::<JsString>("value").unwrap().into()
    }
    pub fn set(&self, text: impl AsRef<str>) {
        self.set_attr("value", JsString::from(text.as_ref()))
            .unwrap();
    }

    pub fn step(&self, num: i32) {
        self.set_attr("step", JsString::from(num.to_string()))
            .unwrap();
    }
    pub fn min(&self, num: i32) {
        self.set_attr("min", JsString::from(num.to_string()))
            .unwrap();
    }
    pub fn max(&self, num: i32) {
        self.set_attr("max", JsString::from(num.to_string()))
            .unwrap();
    }
}

pub struct Text(Element);
pass_ref!(Text => Element);
impl Text {
    pub fn new(parent: &impl INode, text: impl AsRef<str>) -> Self {
        let out = Self(from_tag("p").unwrap());
        out.set(text);

        parent.append_child(&out);

        out
    }

    pub fn get(&self) -> String {
        self.get_attr::<JsString>("innerText").unwrap().into()
    }
    pub fn set(&self, text: impl AsRef<str>) {
        self.set_attr("innerText", JsString::from(text.as_ref()));
    }
}

pub struct TextInput(Element);
pass_ref!(TextInput => Element);
impl TextInput {
    pub fn new(parent: &impl INode, text: impl AsRef<str>) -> Self {
        let out = Self(from_tag("input").unwrap());
        out.set(text);
        out.set_attr("type", JsString::from("text"));

        parent.append_child(&out);

        out
    }

    pub fn get(&self) -> String {
        self.get_attr::<JsString>("value").unwrap().into()
    }
    pub fn set(&self, text: impl AsRef<str>) {
        self.set_attr("value", JsString::from(text.as_ref()));
    }
}

pub struct Div(Element);
pass_ref!(Div => Element);
impl Div {
    pub fn new(parent: &impl INode) -> Self {
        let out = Self::new_orphan();

        parent.append_child(&out);

        out
    }

    pub fn new_orphan() -> Self {
        Self(from_tag("div").unwrap())
    }
}

pub struct CanvasContext(CanvasRenderingContext2d);
pass_ref!(CanvasContext => CanvasRenderingContext2d);
pub enum FillRule {
    NonZero,
    EvenOdd,
}
impl CanvasContext {
    pub fn begin(&self) {
        self.0.begin_path();
    }
    pub fn end(&self) {
        self.0.close_path();
    }

    pub fn move_to(&self, to: Vec2<f64>) {
        self.0.move_to(to.x, to.y);
    }
    pub fn line_to(&self, to: Vec2<f64>) {
        self.0.line_to(to.x, to.y);
    }

    pub fn fill_rect(&self, aabb: (Vec2<f64>, Vec2<f64>)) {
        let pos = aabb.0;
        let dim = aabb.1 - aabb.0;
        self.0.fill_rect(pos.x, pos.y, dim.x, dim.y);
    }
    pub fn stroke_rect(&self, aabb: (Vec2<f64>, Vec2<f64>)) {
        let pos = aabb.0;
        let dim = aabb.1 - aabb.0;
        self.0.stroke_rect(pos.x, pos.y, dim.x, dim.y);
    }

    pub fn set_fill_color(&self, color: &str) {
        self.0.set_fill_style_str(color);
    }
    pub fn set_stroke_color(&self, color: &str) {
        self.0.set_stroke_style_str(color);
    }
    pub fn set_stroke_width(&self, width: f64) {
        self.0.set_line_width(width)
    }

    pub fn fill(&self) {
        self.0.fill();
    }
    pub fn fill_with_rule(&self, rule: FillRule) {
        use js_sys::Function;
        let fill: Function = self.get_attr("fill").unwrap();
        fill.call(
            self.as_ref(),
            (&(match rule {
                FillRule::NonZero => "nonzero",
                FillRule::EvenOdd => "evenodd",
            })
            .into(),),
        )
        .expect("fill call to be infallible");
    }
    pub fn stroke(&self) {
        self.0.stroke();
    }
}
pub struct Canvas {
    dim: RefCell<Vec2<f64>>,
    inner: HtmlCanvasElement,
}
pass_ref!(Canvas => HtmlCanvasElement | inner);
impl Canvas {
    pub fn new(parent: &impl INode) -> Rc<Self> {
        let canvas = from_tag("canvas").unwrap();
        let canvas = HtmlCanvasElement::unchecked_from_js(canvas.into());

        let out = Self {
            dim: Default::default(),
            inner: canvas,
        };
        parent.append_child(&out);

        let out = Rc::new(out);

        out.on_resize(cfc!(clone out in |e| {
            out.update_dim();

            let dim = out.dim.borrow();
            out.inner.set_width(dim.x as u32);
            out.inner.set_height(dim.y as u32);
        }));

        out
    }

    pub fn dim(&self) -> Vec2<f64> {
        *self.dim.borrow()
    }
    fn update_dim(&self) {
        let width = self.inner.client_width() as u32;
        let height = self.inner.client_height() as u32;

        *self.dim.borrow_mut() = vec2![width as f64, height as f64];
    }

    pub fn resized(&self) -> Promise {
        // We use a promise here so that the caller can determine when the resize event
        // actually gets dispatached. Sometimes the caller wants it immediately, other
        // times they want it later (i.e., on another event loop iteration).
        let mut callback = |_: JsValue| {
            let res = window()
                .dispatch_event(&web_sys::Event::new("resize").unwrap())
                .unwrap();
        };
        let callback = ::wasm_bindgen::closure::ScopedClosure::wrap(Box::new(callback));
        let out = next_tick().then(&callback);
        callback.forget();

        out
    }

    pub fn ctx(&self) -> CanvasContext {
        match self.inner.get_context("2d") {
            Ok(Some(out)) => CanvasContext(JsCast::unchecked_from_js(out.into())),
            _ => panic!("expected `getContext(\"2d\")` to be infallible"),
        }
    }

    pub fn on_resize<F: 'static + FnMut(web_sys::Event)>(&self, mut callback: F) {
        window()
            .listen("resize", move |event| {
                callback(JsCast::unchecked_from_js(event))
            })
            .unwrap();
    }
}

/// Viewer of a 2 dimensional canvas,
/// providing pan and zoom.
struct Camera {
    cursor_pin: Option<Vec2<f64>>,
    pos: Vec2<f64>,
    scale: f64,
}
pub struct Viewer2 {
    canvas: Rc<Canvas>,
    ctx: CanvasContext,
    dirty: RefCell<bool>,

    camera: RefCell<Camera>,
}
impl Viewer2 {
    pub fn new_static<F: 'static + FnMut(&Self)>(canvas: Rc<Canvas>, draw_func: F) -> Rc<Self> {
        Self::new(canvas, draw_func, false)
    }
    pub fn new_playable<F: 'static + FnMut(&Self)>(canvas: Rc<Canvas>, draw_func: F) -> Rc<Self> {
        Self::new(canvas, draw_func, true)
    }

    pub fn new<F: 'static + FnMut(&Self)>(
        canvas: Rc<Canvas>,
        mut draw_func: F,
        interactive: bool,
    ) -> Rc<Self> {
        let ctx = canvas.ctx();
        let out = Self {
            canvas: canvas.clone(),
            ctx,
            dirty: RefCell::new(true),
            camera: RefCell::new(Camera {
                cursor_pin: None,
                pos: vec2![0.0, 0.0],
                scale: 1.0,
            }),
        };

        let out = Rc::new(out);

        use wasm_bindgen::closure::Closure;
        use web_sys::EventTarget;

        use std::cell::OnceCell;
        let mut jsfunc = Rc::new(OnceCell::new());
        let callback = Closure::wrap(Box::new(cfc!(clone out, jsfunc in || {
            if out.is_dirty() {
                draw_func(&out);

                *out.dirty.borrow_mut() = false;
            }
            window().request_animation_frame(jsfunc.get().unwrap());
        })));
        jsfunc.set(Function::from_closure(callback));

        // drawing
        window().request_animation_frame(jsfunc.get().unwrap());

        canvas.on_resize(cfc!(clone out in |_| {
            out.set_dirty();
        }));

        canvas
            .listen("contextmenu", |e| {
                let e: web_sys::Event = JsCast::unchecked_from_js(e);
                e.prevent_default();
            })
            .unwrap();

        if !interactive {
            return out;
        }

        // camera pannning
        canvas.on_mousemove(cfc!(clone out in |e| {
            let mut camera = out.camera.borrow_mut();

            let mpos: Vec2<f64> = (e.offset_x() as f64, e.offset_y() as f64).into();

            let lmb = (e.buttons() & 1) > 0;
            let rmb = (e.buttons() & 2) > 0;
            let shift = e.shift_key();

            let pan = rmb && !shift;
            if camera.cursor_pin.is_none() && pan {
                camera.cursor_pin = Some(mpos + camera.pos);
            } else if !pan {
                camera.cursor_pin = None;
            }

            if let Some(pinpoint) = camera.cursor_pin {
                camera.pos = pinpoint - mpos;
                *out.dirty.borrow_mut() = true;
            }
        }));

        // camera zoom
        canvas.on_mousewheel(cfc!(clone out in |e| {
            let mut camera = out.camera.borrow_mut();

            let mpos: Vec2<f64> = (e.offset_x() as f64, e.offset_y() as f64).into();

            let prev = camera.scale;
            let delta = camera.scale * -0.1 * (e.delta_y()).signum();
            camera.scale += delta;

            let before = camera.pos;
            camera.pos = (mpos + camera.pos) * (camera.scale / prev) - mpos;
            *out.dirty.borrow_mut() = true;

            if let Some(mut tmp) = camera.cursor_pin {
                tmp -= before - camera.pos;

                camera.cursor_pin = Some(tmp);
            }
        }));

        out
    }

    /// The bounds of the viewport in world space coordinates.
    pub fn viewport_aabb(&self) -> (Vec2<f64>, Vec2<f64>) {
        (
            self.canvas_to_world(vec2![0.0, 0.0]),
            self.canvas_to_world(*self.canvas.dim.borrow()),
        )
    }

    /// Transform world coordinates into canvas coordinates.
    pub fn world_to_canvas(&self, pos: Vec2<f64>) -> Vec2<f64> {
        let camera = self.camera.borrow();
        pos * camera.scale - camera.pos
    }
    /// Transform canvas coordinates into world coordinates.
    pub fn canvas_to_world(&self, pos: Vec2<f64>) -> Vec2<f64> {
        let camera = self.camera.borrow();
        (pos + camera.pos) / camera.scale
    }

    pub fn is_dirty(&self) -> bool {
        *self.dirty.borrow()
    }
    pub fn set_dirty(&self) {
        *self.dirty.borrow_mut() = true;
    }

    pub fn canvas(&self) -> &Canvas {
        self.canvas.as_ref()
    }
    pub fn ctx(&self) -> &CanvasContext {
        &self.ctx
    }

    pub fn get_scale(&self) -> f64 {
        self.camera.borrow().scale
    }
    pub fn set_scale(&self, scale: f64) {
        let mut camera = self.camera.borrow_mut();
        *self.dirty.borrow_mut() |= camera.scale != scale;
        camera.scale = scale;
    }

    pub fn get_cpos(&self) -> Vec2<f64> {
        self.camera.borrow().pos
    }
    pub fn set_cpos(&self, pos: Vec2<f64>) {
        let mut camera = self.camera.borrow_mut();
        *self.dirty.borrow_mut() |= camera.pos != pos;
        camera.pos = pos;
    }
}
