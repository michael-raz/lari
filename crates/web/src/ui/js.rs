use crate::prelude::*;

pub use js_sys::{Function, JsString, Promise};
pub use wasm_bindgen::{JsCast, JsValue};
pub use web_sys::Node;

mod macros {
    // closure move arc mutexes (cmam)
    macro_rules! cmam {
        (move $($am:ident),* in || $body:expr) => {{
            $(let $am = $am.clone();)*
            move || {
                $(let $am = &mut $am.lock().unwrap();)*
                $body
            }
        }};
        (move $($am:ident),* in |$($param:tt),* $(,)?| $body:expr) => {{
            $(let $am = $am.clone();)*
            move |$($param),*| {
                $(let $am = &mut $am.lock().unwrap();)*
                $body
            }
        }};

        // NOTE: these would encourage holding a mutex lock over an await boundary
        // (async move $($am:ident),* in || $body:expr) => {{
        //     let _ = ::js_sys::futures::future_to_promise(async move {
        //         cmam!(move $($am)* in || $body);
        //         Ok(::wasm_bindgen::JsValue::NULL)
        //     });
        // }};
        // (async move $($am:ident),* in |$($param:tt),* $(,)?| $body:expr) => {{
        //     let _ = ::js_sys::futures::future_to_promise(async move {
        //         cmam!(move $($am)* in |$($param)*| $body);
        //         Ok(::wasm_bindgen::JsValue::NULL)
        //     });
        // }};
    }
    pub(crate) use cmam;

    // clone for clousre
    macro_rules! cfc {
        (clone $($var:ident),+ in $($closure:tt)+) => {{
            $(
                #[allow(unused_mut)]
                let mut $var = $var.clone();
            )+
            move $($closure)+
        }};
        (async clone $($var:ident),+ in |$($params:ident),+ $(,)?| $($body:stmt)+) => {{
            $(
                #[allow(unused_mut)]
                let mut $var = $var.clone();
            )+
            move |$($params),+| {
                $(
                    #[allow(unused_mut)]
                    let mut $var = $var.clone();
                )+
                let _ = ::js_sys::futures::future_to_promise(async move {
                    $($body)+

                    Ok(::wasm_bindgen::JsValue::NULL)
                });
            }
        }};
    }
    pub(crate) use cfc;

    macro_rules! css {
        (#$elm:ident { $($key:literal: $value:expr;)* }) => {{
            css!(#(&$elm) { $($key: $value;)* });
        }};
        (#($elm:expr) { $($key:literal: $value:expr;)* }) => {{
            let style: ::js_sys::Object = $crate::ui::js::IObject::get_attr($elm, "style").expect("object to have css api");
            $(
                $crate::ui::js::IObject::set_attr(&style, $key, ::js_sys::JsString::from($value)).expect("valid style key");
            )*
        }};
    }
    pub(crate) use css;

    macro_rules! pass_ref {
        ($src:ty => $dst:ty) => {
            pass_ref!($src => $dst | 0);
        };
        ($this:ty => $src:ty | $($field:tt)+) => {
            impl<T> AsRef<T> for $this where $src: AsRef<T> {
                fn as_ref(&self) -> &T {
                    self.$($field)+.as_ref()
                }
            }
        }
    }
    pub(crate) use pass_ref;
}
pub(crate) use macros::*;

pub fn window() -> web_sys::Window {
    web_sys::window().unwrap()
}
pub fn document() -> web_sys::Document {
    window().document().unwrap()
}
pub fn body() -> web_sys::HtmlElement {
    document().body().unwrap()
}
pub fn from_tag(tag: &str) -> Option<web_sys::Element> {
    document().create_element(tag).ok()
}

pub fn next_tick() -> Promise {
    Promise::new(&mut |resolve, _reject| {
        let callback: Box<dyn Fn()> = Box::new(move || {
            resolve.call(&JsValue::NULL, ()).unwrap();
        });
        let callback = ::wasm_bindgen::closure::ScopedClosure::wrap(callback);
        let callback = ::js_sys::Function::from_closure(callback);
        window().set_timeout_with_callback(&callback).unwrap();
    })
}

pub trait IObject: AsRef<js_sys::Object> {
    fn set_attr<In>(&self, name: &str, value: In) -> Result<(), String>
    where
        In: js_sys::IntoJsGeneric,
    {
        use js_sys::Object;
        use std::borrow::Cow;

        let root = self.as_ref();
        let mut obj: Cow<Object> = Cow::Borrowed(root);
        let key: &js_sys::JsString = &name.into();

        while !obj.is_null() {
            if Object::has_own(&obj, key) {
                let desc = Object::get_own_property_descriptor_str(&obj, key).unwrap();

                let setter = desc.get_set();
                return if let Some(setter) = setter {
                    setter
                        .call(root, (value.to_js().as_ref(),))
                        .map_err(|_| format!("failed to call setter for '{}'", name))?;
                    Ok(())
                } else {
                    Err(format!(
                        "attribute '{}' has no setter (i.e. is read-only)",
                        name
                    ))
                };
            }

            obj = Cow::Owned(Object::get_prototype_of(&obj));
        }

        Err(format!("no attribute named '{}' was found", name))
    }
    fn get_attr<Out: From<wasm_bindgen::JsValue>>(&self, name: &str) -> Result<Out, String> {
        use std::borrow::Cow;

        let root = self.as_ref();
        let mut obj: Cow<js_sys::Object> = Cow::Borrowed(root);
        let key: &JsString = &name.into();

        while !obj.is_null() {
            if js_sys::Object::has_own(&obj, key) {
                let desc = js_sys::Object::get_own_property_descriptor_str(&obj, key).unwrap();

                if let Some(value) = desc.get_value() {
                    return Ok(value.into());
                }

                let getter = desc.get_get();
                return if let Some(getter) = getter {
                    let out = getter.call(root, ());
                    if let Ok(out) = out {
                        Ok(out.into())
                    } else {
                        Err(format!("failed while calling getter for '{}'", name))
                    }
                } else {
                    Err(format!(
                        "attribute '{}' has no getter (i.e. is write-only)",
                        name
                    ))
                };
            }

            obj = Cow::Owned(js_sys::Object::get_prototype_of(&obj));
        }

        Err(format!("no attribute named '{}' was found", name))
    }
}
impl<T: AsRef<js_sys::Object>> IObject for T {}

pub trait IEventTarget: AsRef<web_sys::EventTarget> {
    fn listen<F>(&self, name: impl AsRef<str>, callback: F) -> Result<(), wasm_bindgen::JsValue>
    where
        F: 'static + FnMut(wasm_bindgen::JsValue),
    {
        use wasm_bindgen::closure::Closure;
        use web_sys::EventTarget;

        let callback = Closure::wrap(Box::new(callback));
        let jsfunc = Function::from_closure(callback);

        let target: &EventTarget = self.as_ref();
        target.add_event_listener_with_callback(name.as_ref(), &jsfunc)?;

        Ok(())
    }

    fn on_keydown<F: 'static + FnMut(web_sys::UiEvent)>(&self, mut callback: F) {
        self.listen("keydown", move |event| {
            callback(JsCast::unchecked_from_js(event))
        })
        .unwrap();
    }

    fn on_click<F: 'static + FnMut(web_sys::MouseEvent)>(&self, mut callback: F) {
        self.listen("click", move |event| {
            callback(JsCast::unchecked_from_js(event))
        })
        .unwrap();
    }

    fn on_input<F: 'static + FnMut(web_sys::Event)>(&self, mut callback: F) {
        self.listen("input", move |event| {
            callback(JsCast::unchecked_from_js(event))
        })
        .unwrap();
    }

    fn on_mousemove<F: 'static + FnMut(web_sys::MouseEvent)>(&self, mut callback: F) {
        self.listen("mousemove", move |event| {
            callback(JsCast::unchecked_from_js(event))
        })
        .unwrap();
    }

    fn on_mousedown<F: 'static + FnMut(web_sys::MouseEvent)>(&self, mut callback: F) {
        self.listen("mousedown", move |event| {
            callback(JsCast::unchecked_from_js(event))
        })
        .unwrap();
    }

    fn on_mousewheel<F: 'static + FnMut(web_sys::WheelEvent)>(&self, mut callback: F) {
        // TODO: _also_ use "mousewheel" event to support Safari
        //       https://developer.mozilla.org/en-US/docs/Web/API/Element/mousewheel_event
        self.listen("wheel", move |event| {
            callback(JsCast::unchecked_from_js(event))
        })
        .unwrap();
    }
}
impl<T: AsRef<web_sys::EventTarget>> IEventTarget for T {}

pub trait INode: AsRef<web_sys::Node> {
    fn append_child(&self, child: impl AsRef<web_sys::Node>) {
        web_sys::Node::append_child(self.as_ref(), child.as_ref()).unwrap();
    }

    fn parent_node(&self) -> Option<Node> {
        web_sys::Node::parent_node(self.as_ref())
    }

    fn remove_child(&self, child: &impl INode) -> Result<Node, JsValue> {
        web_sys::Node::remove_child(self.as_ref(), child.as_ref())
    }
}
impl<T: AsRef<web_sys::Node>> INode for T {}
