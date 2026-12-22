//! Shared single-instance browser theme & DPR observer bus across all mounted `chart::Canvas`
//! components (prevents creating N duplicate `MutationObserver`s on N-chart dashboards).

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use dioxus::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

static NEXT_SUB_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
struct ThemeBus {
    initialized: bool,
    subscribers: Vec<(u64, Signal<u32>)>,
    _observer: Option<web_sys::MutationObserver>,
    _mut_cb: Option<Closure<dyn FnMut(js_sys::Array)>>,
    _mql: Option<web_sys::MediaQueryList>,
    _mql_cb: Option<Closure<dyn FnMut()>>,
    _resize_cb: Option<Closure<dyn FnMut()>>,
}

thread_local! {
    static BUS: RefCell<ThemeBus> = RefCell::new(ThemeBus::default());
}

fn notify_all() {
    let targets: Vec<Signal<u32>> =
        BUS.with(|cell| cell.borrow().subscribers.iter().map(|(_, s)| *s).collect());
    for mut sig in targets {
        if let Ok(mut w) = sig.try_write() {
            *w = w.wrapping_add(1);
        }
    }
}

fn ensure_initialized(bus: &mut ThemeBus) {
    if bus.initialized {
        return;
    }
    bus.initialized = true;
    let Some(window) = web_sys::window() else {
        return;
    };

    if let Some(doc) = window.document()
        && let Some(root_el) = doc.document_element()
    {
        let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_records: js_sys::Array| {
            notify_all();
        });
        if let Ok(obs) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
            let opts = web_sys::MutationObserverInit::new();
            opts.set_attributes(true);
            let filter = js_sys::Array::of3(&"data-theme".into(), &"class".into(), &"style".into());
            opts.set_attribute_filter(&filter);
            let _ = obs.observe_with_options(&root_el, &opts);
            bus._observer = Some(obs);
            bus._mut_cb = Some(cb);
        }
    }

    if let Ok(Some(mql)) = window.match_media("(prefers-color-scheme: dark)") {
        let cb = Closure::<dyn FnMut()>::new(move || {
            notify_all();
        });
        let _ = mql.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        bus._mql = Some(mql);
        bus._mql_cb = Some(cb);
    }

    let resize_cb = Closure::<dyn FnMut()>::new(move || {
        notify_all();
    });
    let _ = window.add_event_listener_with_callback("resize", resize_cb.as_ref().unchecked_ref());
    bus._resize_cb = Some(resize_cb);
}

pub(crate) struct ThemeSubscriptionGuard {
    id: u64,
}

impl Drop for ThemeSubscriptionGuard {
    fn drop(&mut self) {
        let id = self.id;
        let _ = BUS.try_with(|cell| {
            if let Ok(mut bus) = cell.try_borrow_mut() {
                bus.subscribers.retain(|(sid, _)| *sid != id);
            }
        });
    }
}

pub(crate) fn subscribe(sig: Signal<u32>) -> ThemeSubscriptionGuard {
    let id = NEXT_SUB_ID.fetch_add(1, Ordering::Relaxed);
    BUS.with(|cell| {
        let mut bus = cell.borrow_mut();
        ensure_initialized(&mut bus);
        bus.subscribers.push((id, sig));
    });
    ThemeSubscriptionGuard { id }
}
