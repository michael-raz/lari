#![no_implicit_prelude]
#![allow(unused_imports)]

pub extern crate base64;
pub extern crate flate2;
pub extern crate js_sys;
pub extern crate lari;
pub extern crate slotmap;
pub extern crate std;
pub extern crate wasm_bindgen;
pub extern crate web_sys;
pub extern crate web_time;

pub use std::assert;
pub use std::assert_eq;
pub use std::assert_ne;
pub use std::borrow::ToOwned;
pub use std::boxed::Box;
pub use std::cfg;
pub use std::cfg_select;
pub use std::clone::Clone;
pub use std::cmp::{Eq, Ord, PartialEq, PartialOrd};
pub use std::column;
pub use std::compile_error;
pub use std::concat;
pub use std::convert::{AsMut, AsRef, From, Into};
pub use std::convert::{TryFrom, TryInto};
pub use std::debug_assert;
pub use std::debug_assert_eq;
pub use std::debug_assert_ne;
pub use std::default::Default;
pub use std::env;
pub use std::file;
pub use std::format;
pub use std::format_args;
pub use std::future::{Future, IntoFuture};
pub use std::include;
pub use std::include_bytes;
pub use std::include_str;
pub use std::is_x86_feature_detected;
pub use std::iter::FromIterator;
pub use std::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, IntoIterator, Iterator};
pub use std::line;
pub use std::marker::{Copy, Send, Sized, Sync, Unpin};
pub use std::matches;
pub use std::mem::drop;
pub use std::mem::{align_of, align_of_val};
pub use std::mem::{size_of, size_of_val};
pub use std::module_path;
pub use std::ops::Drop;
pub use std::ops::{Fn, FnMut, FnOnce};
pub use std::option::Option::{self, None, Some};
pub use std::option_env;
pub use std::panic;
pub use std::result::Result::{self, Err, Ok};
pub use std::string::{String, ToString};
pub use std::stringify;
pub use std::thread_local;
pub use std::todo;
pub use std::unimplemented;
pub use std::unreachable;
pub use std::vec;
pub use std::vec::Vec;
pub use std::write;
pub use std::writeln;

pub use macros::*;

mod macros {
    #![allow(unused_macros)]

    macro_rules! println {
        () => {
            ::web_sys::console::log_0();
        };
        ($($arg:tt)*) => {
            ::web_sys::console::log_1(&format!($($arg)*).into())
        };
    }
    pub(crate) use println;

    macro_rules! eprintln {
        () => {
            ::web_sys::console::error_0();
        };
        ($($arg:tt)*) => {
            ::web_sys::console::error_1(&format!($($arg)*).into());
        };
    }
    pub(crate) use eprintln;

    macro_rules! dbg {
        () => {
            println!("[{}:{}:{}]", file!(), line!(), column!())
        };
        ($x:expr) => {{
            let tmp = $x;
            println!("[{}:{}:{}] {} = {:?}", file!(), line!(), column!(), stringify!($x), tmp);
            tmp
        }};
        ($($x:expr),* $(,)?) => {
            $(
                println!("[{}:{}:{}] {} = {:?}", file!(), line!(), column!(), stringify!($x), $x)
            );*
        };
    }
    pub(crate) use dbg;
}
