use crate::prelude::*;

use std::cell::RefCell;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use web_time::Duration;

use crate::ui::elements::{Button, Div, Slider, Text, TextInput};
use crate::ui::interval::{Interval, IntervalInfo};
use crate::ui::js::{IEventTarget, INode, cfc, cmam, css};

pub type Change = Box<dyn FnMut(Option<u64>)>;
pub type Update = Box<dyn FnMut(&IntervalInfo)>;

pub struct SimControls {
    play: Button,
    freq_slider: Slider,
    freq_text: TextInput,
    freq: u64,
    active: bool,
    interval: Option<Interval>,
    change: Vec<Change>,
    update: Vec<Update>,
}

impl SimControls {
    pub fn new(parent: &impl INode) -> Rc<RefCell<Self>> {
        let div = Div::new(parent);
        css!(#div {
            "display": "flex";
            "justify-content": "flex-end";
            "align-items": "center";
            "background-color": "orange";
        });

        let mut out = Self {
            freq_slider: Slider::new(&div),
            play: Button::new(&div, "Play"),
            freq_text: TextInput::new(&div, "0"),
            freq: 0,
            active: false,
            interval: None,
            change: vec![],
            update: vec![],
        };
        css!(#(&out.freq_text) {
            "width": "4em";
        });

        out.freq_slider.min(1);
        out.freq_slider.max(1_000);

        out.freq_slider.set("1");
        out.set_freq(1);

        let out = Rc::new(RefCell::new(out));

        out.borrow_mut().interval = Some(
            Interval::new(cfc!(clone out in |info| {
                let mut out = out.borrow_mut();

                for mut callback in out.update.iter_mut() {
                    (callback.as_mut())(info);
                }
            }))
            .unwrap(),
        );

        out.borrow_mut().play.on_click(cfc!(clone out in |_| {
            let mut out = out.borrow_mut();

            if out.active {
                out.interval.as_mut().unwrap().clear();
                out.play.set("Play");
            } else {
                let per = out.get_freq();
                out.interval.as_mut().unwrap().set(per);
                out.play.set("Pause");
            }
            out.active = !out.active;

            out.trigger_callbacks();
        }));

        out.borrow_mut()
            .freq_slider
            .on_input(cfc!(clone out in |e| {
                let mut out = out.borrow_mut();

                let value = out.freq_slider.get();
                if let Ok(freq) = u64::from_str(&value) {
                    out.set_freq(freq);
                }
            }));

        out.borrow_mut().freq_text.on_input(cfc!(clone out in |e| {
            let mut out = out.borrow_mut();

            let value = out.freq_text.get();
            let freq = if value.is_empty() {
                0
            } else {
                if let Ok(value) = u64::from_str(&value) {
                    value
                } else {
                    return;
                }
            };

            out.set_freq(freq);
        }));

        out
    }

    pub fn get_freq(&self) -> Duration {
        Duration::from_millis(1_000 / self.freq)
    }
    fn set_freq(&mut self, freq: u64) {
        if self.freq == freq {
            return;
        }

        self.freq = freq;
        let text = format!("{}", self.freq);
        self.freq_text.set(&text);
        self.freq_slider.set(&text);

        if self.active {
            let per = self.get_freq();
            self.interval.as_mut().unwrap().set(per);
        }

        self.trigger_callbacks();
    }

    fn trigger_callbacks(&mut self) {
        let opt = self.active.then_some(self.freq);
        for mut callback in self.change.iter_mut() {
            (callback.as_mut())(opt);
        }
    }

    pub fn on_change<F: 'static + FnMut(Option<u64>)>(&mut self, callback: F) {
        self.change.push(Box::new(callback));
    }

    pub fn on_update<F: 'static + FnMut(&IntervalInfo)>(&mut self, callback: F) {
        self.update.push(Box::new(callback));
    }
}
