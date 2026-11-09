use crate::prelude::*;

use std::cell::{LazyCell, RefCell};
use std::rc::Rc;

use super::grid::Grid;
use crate::ui::elements::{Button, Div};
use crate::ui::js::{IEventTarget, INode, IObject, cfc, css};
use crate::ui::scene::grid::{from_clipboard, to_clipboard};
use crate::util::bytes_to_text;
use js_sys::{Function, JsString};
use lari::{vec2, vec2_cast};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Node;

macro_rules! foo {
    ($name:ident = $path:literal) => {
        thread_local! {
            pub static $name: std::cell::LazyCell<lari::Grid> = std::cell::LazyCell::new(|| {
                let data = include_str!($path);
                let mut cur = std::io::Cursor::new(data);
                let grid = lari::rle::to_grid(&mut cur).unwrap();

                grid
            });
        }
    };
}

foo!(LEAFBUG2 = "../../../../lib/tests/patterns/leafbug2.rle");
foo!(GLIDER = "../../../../lib/tests/patterns/glider.rle");
foo!(G = "../../../../lib/tests/patterns/g.rle");
foo!(CAP = "../../../../lib/tests/patterns/cap.rle");
foo!(TUB = "../../../../lib/tests/patterns/tub.rle");

pub struct Side {
    container: Rc<Div>,
    patterns: Rc<RefCell<Vec<Rc<RefCell<Grid>>>>>,
    visible: bool,
    main: Rc<RefCell<Grid>>,
}
impl Side {
    pub fn new(parent: &impl INode, grid: Rc<RefCell<Grid>>) -> Rc<RefCell<Self>> {
        let div = Div::new(parent);
        let width = "4em";
        css!(#div {
            "display": "flex";
            "flex-direction": "column";
            "width": width;
            "height": "100%";
            "background-color": "purple";
            "overflow": "scroll";
            "flex-shrink": "0";
        });

        let patterns = Button::new(&div, "Patterns");

        let save = Button::new(&div, "Save");
        let load = Button::new(&div, "Load");

        let lines = Button::new(&div, "Lines");
        lines.on_click(cfc!(clone grid in |e| {
            let mut grid = grid.borrow_mut();

            let prev = !grid.get_show_lines();
            grid.set_show_lines(prev);
        }));

        let mut out = Self {
            patterns: Rc::new(RefCell::new(vec![])),
            container: Rc::new(div),
            visible: false,
            main: grid.clone(),
        };
        // out.add_pattern(GLIDER.with(|g| LazyCell::force(g).clone()));
        out.add_pattern(lari::Grid::from_table(&[[1, 1]]));
        out.add_pattern(G.with(|g| LazyCell::force(g).clone()));
        out.add_pattern(CAP.with(|g| LazyCell::force(g).clone()));
        out.add_pattern(TUB.with(|g| LazyCell::force(g).clone()));
        out.add_pattern(GLIDER.with(|g| LazyCell::force(g).clone()));
        out.add_pattern(LEAFBUG2.with(|g| LazyCell::force(g).clone()));

        let out = Rc::new(RefCell::new(out));

        save.on_click(cfc!(clone out, grid in |_| {
            let grid = grid.borrow().inner().clone();

            out.borrow_mut().add_pattern(grid);
        }));
        load.on_click(cfc!(clone grid in |_| {
            let grid = grid.clone();
            let promise = js_sys::futures::future_to_promise(async move {
                let res = from_clipboard().await;

                match res {
                    Ok(new) => {
                        *grid.borrow_mut().inner_mut() = new;

                        Ok(wasm_bindgen::JsValue::NULL)
                    },
                    Err(err) => Err(JsValue::from(format!("failed to load grid from clipboard:\n{err}"))),
                }
            });

            let callback = |err: JsValue| {
                eprintln!("{}", err.as_string().expect("the promise rejects with a string"));
            };
            let callback = Box::new(callback);
            let callback = wasm_bindgen::closure::ScopedClosure::wrap(callback);
            promise.catch(&callback);
            callback.forget();
        }));

        patterns.on_click(cfc!(clone out, grid in |e| {
            let mut out = out.borrow_mut();

            out.visible = !out.visible;
            css!(#(out.container.as_ref()) {
                "width": if out.visible { "20%" } else { width };
            });

            css!(#lines {
                "visibility": if out.visible { "" } else { "collapse" };
            });

            for pat in out.patterns.borrow().iter() {
                let pat: &Grid = &pat.borrow();
                let parent = pat.parent_node().unwrap()
                    .parent_node().unwrap();
                css!(#parent {
                    "visibility": if out.visible { "" } else { "collapse" };
                });
                if out.visible {
                    pat.viewer().canvas().resized();
                }
            }

            grid.borrow().viewer().canvas().resized();
        }));

        out
    }

    pub fn add_pattern(&mut self, grid: lari::Grid) {
        let div = Div::new(self.container.as_ref());
        css!(#div {
            "display": "flex";
            "flex-direction": "column";
            "padding": "10px 10px 0px";
            "visibility": if self.visible { "" } else { "collapse" };
        });

        let body = Div::new(&div);
        css!(#body {
            "aspect-ratio": "1 / 1";
        });
        let row = Div::new(&div);

        let load = Button::new(&row, "Load");
        let main = self.main.clone();
        load.on_click(cfc!(clone main, grid in |_| {
            let mut main = main.borrow_mut();
            *main.inner_mut() = grid.clone();
            main.viewer().set_dirty();
        }));

        let copy = Button::new(&row, "Copy");
        let grid = Rc::new(grid);
        copy.on_click(cfc!(clone grid in |_| {
            let grid = grid.clone();
            let promise = js_sys::futures::future_to_promise(async move {
                let res = to_clipboard(&grid).await;

                match res {
                    Ok(_) => Ok(wasm_bindgen::JsValue::NULL),
                    Err(err) => Err(JsValue::from(format!("failed to add pattern:\n{err}"))),
                }
            });

            let callback = |err: JsValue| {
                eprintln!("{}", err.as_string().expect("the promise rejects with a string"));
            };
            let callback = Box::new(callback);
            let callback = wasm_bindgen::closure::ScopedClosure::wrap(callback);
            promise.catch(&callback);
            callback.forget();
        }));

        let grid = Grid::new_static(&body, grid.as_ref().clone());

        let remove = Button::new(&row, "Delete");
        let container = &self.container;
        remove.on_click(cfc!(clone container, grid in |_| {
            let grid: &Grid = &grid.borrow();
            let parent = grid.parent_node().unwrap()
                .parent_node().unwrap();
            container.remove_child(&parent).unwrap();
        }));

        grid.borrow_mut().set_show_lines(true);
        grid.borrow()
            .viewer()
            .canvas()
            .on_resize(cfc!(clone grid in |_| {
                let mut grid = grid.borrow_mut();
                let g_aabb = grid.inner().aabb();
                let g_aabb = (
                    vec2_cast!(g_aabb.0 => f64) * Grid::CELL_SIZE,
                    vec2_cast!(g_aabb.1 => f64) * Grid::CELL_SIZE,
                );
                let (g_width, g_height) = (g_aabb.1 - g_aabb.0 + vec2![Grid::CELL_SIZE, Grid::CELL_SIZE]).into();

                let viewer = grid.viewer();
                let (v_width, v_height) = viewer.canvas().dim().into();

                if v_width == 0.0 || v_height == 0.0 {
                    return;
                }

                let scale = if g_width / g_height > v_width / v_height {
                    v_width / g_width
                } else {
                    v_height / g_height
                };

                let g = vec2![g_width, g_height];
                let v = vec2![v_width, v_height];
                let v = v / scale;

                let pos = (g - v) / 2.0 * scale;

                viewer.set_scale(scale);
                viewer.set_cpos(pos);
            }));
        grid.borrow().viewer().canvas().resized();
        self.patterns.borrow_mut().push(grid);
    }
}
