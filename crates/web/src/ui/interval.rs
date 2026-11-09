use crate::prelude::*;

use std::sync::{Arc, Mutex};
use web_time::{Duration, Instant};

use crate::ui::js::*;

pub struct IntervalInfo {
    pub interval: Duration,
    pub last_set: Option<Instant>,
}

struct InnerInterval {
    interval: Option<Duration>,
    last_set: Option<Instant>,
    handle: Option<i32>,
    callback: Option<Function>,
}

pub struct Interval {
    inner: Arc<Mutex<InnerInterval>>,
}
impl Interval {
    pub fn new<F: 'static + FnMut(&IntervalInfo)>(callback: F) -> Result<Self, JsValue> {
        use wasm_bindgen::closure::ScopedClosure;
        use web_sys::EventTarget;

        let inner = Arc::new(Mutex::new(InnerInterval {
            interval: None,
            last_set: None,
            handle: None,
            callback: None,
        }));

        let mut prev = callback;
        let callback = cmam!(move inner in || {
            let now = Instant::now();
            prev(&IntervalInfo {
                interval: inner.interval.unwrap(),
                last_set: inner.last_set,
            });

            let callback = inner.callback.as_ref().unwrap();
            if let Some(interval) = inner.interval {
                // let next = (2 * interval).saturating_sub(inner.last_set.map(|i| i.elapsed())
                //     .unwrap_or(Duration::ZERO));
                let next = interval;
                let handle = window().set_timeout_with_callback_and_timeout_and_arguments_0(
                    callback,
                    next.as_millis() as i32,
                ).unwrap();
                inner.handle.insert(handle);
            }

            inner.last_set.insert(now);
        });

        let callback = ScopedClosure::wrap(Box::new(callback));
        let callback = Function::from_closure(callback);

        inner.lock().unwrap().callback.insert(callback);
        Ok(Self { inner })
    }

    pub fn clear(&self) {
        let me = &mut self.inner.lock().unwrap();

        if let Some(handle) = me.handle.take() {
            window().clear_timeout_with_handle(handle);
        }

        me.interval.take();
        me.last_set.take();
    }

    pub fn set(&self, interval: Duration) {
        let me = &mut self.inner.lock().unwrap();

        if me.interval.is_some_and(|prev| prev == interval) {
            return;
        }

        let window = window();
        if let Some(handle) = me.handle.take() {
            window.clear_timeout_with_handle(handle);
        }

        let timeout = if let Some(prev) = me.last_set {
            interval.saturating_sub(prev.elapsed())
        } else {
            interval
        };

        let now = Instant::now();
        let handle = window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                me.callback.as_ref().unwrap(),
                timeout.as_millis() as i32,
            )
            .unwrap();

        me.handle.insert(handle);
        me.last_set.insert(now);
        me.interval.insert(interval);
    }
}
