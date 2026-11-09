#![no_implicit_prelude]
#![allow(unused)]

mod dom;
mod prelude;
mod render;
mod ui;
mod util;
mod wasm_helpers;

use prelude::*;

fn main() {
    std::panic::set_hook(Box::new(|pinfo| {
        let mut out = String::new();
        if let Some(loc) = pinfo.location() {
            out += format!(
                "panicked at {}:{}:{}:\n",
                loc.file(),
                loc.line(),
                loc.column(),
            )
            .as_str();
        } else {
            out += "panicked at an unknown location\n";
        }

        if let Some(msg) = pinfo.payload_as_str() {
            out += msg;
            out += "\n";
        }

        eprintln!("{}", out.trim_end());
    }));

    crate::ui::scene::Scene::new(&ui::body());
}
