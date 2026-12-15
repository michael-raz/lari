use crate::prelude::*;

use std::cell::RefCell;
use std::rc::Rc;

use crate::ui::elements::{Div, Text};
use crate::ui::js::{INode, css};
use crate::ui::pass_ref;

pub struct StatusBar {
    info: Text,
    gps: u64,
}
pass_ref!(StatusBar => Text | info);
impl StatusBar {
    pub fn new(parent: &impl INode) -> Rc<RefCell<Self>> {
        let div = Div::new(parent);
        css!(#div {
            "display": "flex";
            "align-items": "center";
            "justify-content": "flex-end";
            "width": "100%";
            "height": "2em";
            "background-color": "cyan";
        });

        let _label = Text::new(&div, "Generations per second:");
        let info = Text::new(&div, "0");
        css!(#info {
            "width": "4.5ch";
            "text-align": "right";
            "padding-right": "10px";
            "font-family": "mono";
        });

        let out = Self { info, gps: 0 };

        Rc::new(RefCell::new(out))
    }

    pub fn set_gps(&mut self, num: u64) {
        if self.gps == num {
            return;
        }

        self.gps = num;
        self.info.set(num.to_string());
    }
}
