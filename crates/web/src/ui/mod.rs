use crate::prelude::*;

use std::str::FromStr;
use std::sync::{Arc, Mutex};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Event;
use web_time::{Duration, Instant};

pub mod interval;
use interval::Interval;

pub mod elements;
use elements::*;

pub mod js;
pub use js::*;

pub mod scene;
