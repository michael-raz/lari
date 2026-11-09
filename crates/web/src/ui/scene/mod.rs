mod controls;
mod grid;
mod side;
mod status;

use controls::SimControls;
use grid::Grid;
use side::Side;
use status::StatusBar;
use web_time::Instant;

use crate::prelude::*;

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use crate::ui::elements::Div;
use crate::ui::js::{INode, cfc, cmam, css};

pub struct Scene {
    grid: Rc<RefCell<Grid>>,
}
impl Scene {
    pub fn new(parent: &impl INode) -> Rc<RefCell<Self>> {
        let container = Div::new(parent);
        css!(#container {
            "display": "flex";
            "width": "100%";
            "height": "100%";
        });

        let rhs = Div::new_orphan();
        css!(#rhs {
            "display": "flex";
            "flex-direction": "column";
            "height": "100%";
            "flex-grow": "1";
        });

        // let grid = lari::Grid::new();
        let grid = lari::rle::to_grid(&mut std::io::Cursor::new(include_str!(
            "../../../../lib/tests/patterns/leafbug2.rle"
        )))
        .unwrap();
        // let grid = lari::Grid::from_table(&[[1, 1], [1, 1]]);

        let controls = SimControls::new(&rhs);
        let grid = Grid::new_playable(&rhs, grid);
        let status = StatusBar::new(&rhs);
        let side = Side::new(&container, grid.clone());

        container.append_child(&rhs);

        let out = Self { grid };
        let out = Rc::new(RefCell::new(out));

        fn set_gps(status: &mut StatusBar, value: u64, saturated: bool) {
            status.set_gps(value);
            css!(#status {
                "color": if saturated {
                    "#ff0000"
                } else {
                    "#00ff00"
                };
            });
        }

        let mut time = Instant::now();
        controls
            .borrow_mut()
            .on_update(cfc!(clone out, controls, status in |info| {
                let prev = time.elapsed();
                time = Instant::now();

                let mut out = out.borrow_mut();

                out.grid.borrow_mut().step(1);
                let step_time = time.elapsed();

                set_gps(
                    &mut status.borrow_mut(),
                    (1_000.0 / prev.as_millis() as f64).ceil() as u64,
                    step_time > info.interval,
                );
            }));
        controls
            .borrow_mut()
            .on_change(cfc!(clone controls in |freq| {
                if freq.is_none() {
                    set_gps(&mut status.borrow_mut(), 0, false);
                }
            }));

        crate::ui::js::window()
            .dispatch_event(&web_sys::Event::new("resize").unwrap())
            .unwrap();

        out
    }
}
