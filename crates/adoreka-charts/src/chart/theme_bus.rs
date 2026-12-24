//! Shared single-instance browser theme & DPR observer bus across all mounted `chart::Canvas`
//! components. Properly disconnects `MutationObserver`, `matchMedia`, and `resize` listeners
//! when the last subscriber drops, ignores `resize` events with unchanged DPR, and coalesces
//! redraw notifications via `requestAnimationFrame`.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use dioxus::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

static NEXT_SUB_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
struct ThemeBus {
    initialized: bool,
    raf_pending: bool,
    raf_id: Option<i32>,
    last_dpr: f64,
    subscribers: Vec<(u64, Signal<u32>)>,
    observer: Option<web_sys::MutationObserver>,
    _mut_cb: Option<Closure<dyn FnMut(js_sys::Array)>>,
    mql: Option<web_sys::MediaQueryList>,
    mql_cb: Option<Closure<dyn FnMut()>>,
    resize_cb: Option<Closure<dyn FnMut()>>,
    raf_cb: Option<Closure<dyn FnMut(f64)>>,
}

thread_local! {
    static BUS: RefCell<ThemeBus> = RefCell::new(ThemeBus::default());
}

fn flush_notifications() {
    let targets: Vec<Signal<u32>> = BUS.with(|cell| {
        let mut bus = cell.borrow_mut();
        bus.raf_pending = false;
        bus.raf_id = None;
        bus.subscribers.iter().map(|(_, s)| *s).collect()
    });
    for mut sig in targets {
        if let Ok(mut w) = sig.try_write() {
            *w = w.wrapping_add(1);
        }
    }
}

fn schedule_notify() {
    BUS.with(|cell| {
        let mut bus = cell.borrow_mut();
        if bus.raf_pending || bus.subscribers.is_empty() {
            return;
        }
        bus.raf_pending = true;
        if let Some(window) = web_sys::window() {
            let cb = bus
                .raf_cb
                .get_or_insert_with(|| Closure::new(move |_ts: f64| flush_notifications()));
            if let Ok(id) = window.request_animation_frame(cb.as_ref().unchecked_ref()) {
                bus.raf_id = Some(id);
                return;
            }
        }
        bus.raf_pending = false;
        drop(bus);
        flush_notifications();
    });
}

fn ensure_initialized(bus: &mut ThemeBus) {
    if bus.initialized {
        return;
    }
    bus.initialized = true;
    let Some(window) = web_sys::window() else {
        return;
    };
    bus.last_dpr = window.device_pixel_ratio();

    if let Some(doc) = window.document()
        && let Some(root_el) = doc.document_element()
    {
        let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_records: js_sys::Array| {
            schedule_notify();
        });
        if let Ok(obs) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
            let opts = web_sys::MutationObserverInit::new();
            opts.set_attributes(true);
            let filter = js_sys::Array::of3(&"data-theme".into(), &"class".into(), &"style".into());
            opts.set_attribute_filter(&filter);
            let _ = obs.observe_with_options(&root_el, &opts);
            if let Some(body) = doc.body() {
                let _ = obs.observe_with_options(&body, &opts);
            }
            bus.observer = Some(obs);
            bus._mut_cb = Some(cb);
        }
    }

    if let Ok(Some(mql)) = window.match_media("(prefers-color-scheme: dark)") {
        let cb = Closure::<dyn FnMut()>::new(move || {
            schedule_notify();
        });
        let _ = mql.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        bus.mql = Some(mql);
        bus.mql_cb = Some(cb);
    }

    let resize_cb = Closure::<dyn FnMut()>::new(move || {
        let Some(win) = web_sys::window() else {
            return;
        };
        let dpr = win.device_pixel_ratio();
        let dpr_changed = BUS.with(|cell| {
            let mut b = cell.borrow_mut();
            if (b.last_dpr - dpr).abs() > 1e-3 {
                b.last_dpr = dpr;
                true
            } else {
                false
            }
        });
        if dpr_changed {
            schedule_notify();
        }
    });
    let _ = window.add_event_listener_with_callback("resize", resize_cb.as_ref().unchecked_ref());
    bus.resize_cb = Some(resize_cb);
}

fn teardown(bus: &mut ThemeBus) {
    if !bus.initialized {
        return;
    }
    if let Some(obs) = bus.observer.take() {
        obs.disconnect();
    }
    bus._mut_cb = None;
    if let (Some(mql), Some(cb)) = (bus.mql.take(), bus.mql_cb.take()) {
        let _ = mql.remove_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
    }
    if let (Some(win), Some(cb)) = (web_sys::window(), bus.resize_cb.take()) {
        let _ = win.remove_event_listener_with_callback("resize", cb.as_ref().unchecked_ref());
    }
    if let (Some(id), Some(win)) = (bus.raf_id.take(), web_sys::window()) {
        let _ = win.cancel_animation_frame(id);
    }
    bus.raf_cb = None;
    bus.raf_pending = false;
    bus.initialized = false;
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
                if bus.subscribers.is_empty() {
                    teardown(&mut bus);
                }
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
