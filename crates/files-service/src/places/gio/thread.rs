//! The GIO thread and how the volume monitor's changes reach `publish`.
//!
//! The thread owns GLib's *global* default main context, not one of its
//! own: GVfs' proxy volume monitor (udisks2, MTP, gphoto; gvfs
//! `monitor/proxy/gproxyvolumemonitor.c`, `signal_emit_in_idle`) emits
//! every `drive-*`, `volume-*` and `mount-*` signal from `g_idle_add`,
//! which only the global default context runs. With a private context the
//! monitor's lists changed but no signal ever came: a new drive showed only
//! at the next capacity refresh (30 s, and only while Places was open).

use std::cell::Cell;
use std::time::Duration;

use gio::glib;
use gio::prelude::*;

/// The volume monitor's change signals (GVolumeMonitor's).
pub const SIGNALS: [&str; 9] = [
    "drive-connected",
    "drive-disconnected",
    "drive-changed",
    "volume-added",
    "volume-removed",
    "volume-changed",
    "mount-added",
    "mount-removed",
    "mount-changed",
];

/// A burst of signals (a drive brings a volume and a mount) is one list.
const COALESCE: Duration = Duration::from_millis(150);

thread_local! {
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
}

/// Starts the thread: `setup` runs on it with the global default context
/// acquired and made thread-default (so GDBus proxies and the unix mount
/// monitor made in `setup` dispatch there too), then its loop runs forever.
pub fn spawn(setup: impl FnOnce() + Send + 'static) -> glib::MainContext {
    let ctx = glib::MainContext::default();
    let c = ctx.clone();
    std::thread::Builder::new()
        .name("files-gio".into())
        .spawn(move || {
            let Ok(_owner) = c.acquire() else {
                eprintln!("files: GLib's default main context is taken; no devices");
                return;
            };
            let r = c.with_thread_default(|| {
                setup();
                glib::MainLoop::new(Some(&c), false).run();
            });
            if r.is_err() {
                eprintln!("files: GLib's default main context is taken; no devices");
            }
        })
        .expect("a thread for GIO");
    ctx
}

/// Every change signal of `monitor` runs `publish` once, shortly after a
/// burst. On the GIO thread.
pub fn watch(monitor: &glib::Object, publish: fn()) {
    for name in SIGNALS {
        monitor.connect_local(name, false, move |_| {
            if !SCHEDULED.replace(true) {
                glib::timeout_add_local_once(COALESCE, move || {
                    SCHEDULED.set(false);
                    publish();
                });
            }
            None
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use gio::glib::subclass::Signal;
    use gio::glib::subclass::prelude::*;

    use super::*;

    /// A stand-in volume monitor: a GObject with GVolumeMonitor's signals.
    mod imp {
        use std::sync::OnceLock;

        use super::*;

        #[derive(Default)]
        pub struct FakeMonitor;

        #[glib::object_subclass]
        impl ObjectSubclass for FakeMonitor {
            const NAME: &'static str = "FilesFakeVolumeMonitor";
            type Type = super::FakeMonitor;
        }

        impl ObjectImpl for FakeMonitor {
            fn signals() -> &'static [Signal] {
                static S: OnceLock<Vec<Signal>> = OnceLock::new();
                S.get_or_init(|| {
                    SIGNALS
                        .iter()
                        .map(|n| {
                            Signal::builder(n)
                                .param_types([glib::Object::static_type()])
                                .build()
                        })
                        .collect()
                })
            }
        }
    }

    glib::wrapper! {
        pub struct FakeMonitor(ObjectSubclass<imp::FakeMonitor>);
    }

    static PUBLISHED: AtomicUsize = AtomicUsize::new(0);

    thread_local! {
        static FAKE: std::cell::RefCell<Option<FakeMonitor>> = const { std::cell::RefCell::new(None) };
    }

    fn count() {
        PUBLISHED.fetch_add(1, Ordering::SeqCst);
    }

    fn wait_for(n: usize) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(2) {
            if PUBLISHED.load(Ordering::SeqCst) >= n {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// GVfs' proxy monitor emits from `g_idle_add` (the global default
    /// context) on whatever thread its D-Bus handler ran: the GIO thread
    /// must run those idles, and a burst is published once.
    #[test]
    fn signals_from_global_idles_reach_publish_coalesced() {
        spawn(|| {
            let m: FakeMonitor = glib::Object::new();
            watch(m.upcast_ref(), count);
            FAKE.with(|f| *f.borrow_mut() = Some(m));
        });
        // As gproxyvolumemonitor.c's signal_emit_in_idle: g_idle_add, no
        // context given (the global default one).
        glib::idle_add_once(|| {
            FAKE.with(|f| {
                let m = f.borrow().clone().expect("the fake monitor");
                let arg: glib::Object = glib::Object::new::<FakeMonitor>().upcast();
                for name in ["drive-connected", "volume-added", "mount-added"] {
                    m.emit_by_name::<()>(name, &[&arg]);
                }
            });
        });
        assert!(wait_for(1), "a drive change never reached publish");
        std::thread::sleep(COALESCE * 3);
        assert_eq!(PUBLISHED.load(Ordering::SeqCst), 1, "one list per burst");
        glib::idle_add_once(|| {
            FAKE.with(|f| {
                let m = f.borrow().clone().unwrap();
                let arg: glib::Object = glib::Object::new::<FakeMonitor>().upcast();
                m.emit_by_name::<()>("drive-disconnected", &[&arg]);
            });
        });
        assert!(wait_for(2), "a removal never reached publish");

        // A login's questions wait for the window: GMountOperation's own
        // "unhandled" replies (from g_idle_add, which this thread runs now)
        // must not come first.
        static REPLIES: AtomicUsize = AtomicUsize::new(0);
        glib::idle_add_once(|| {
            let mo = super::super::operation(9);
            mo.connect_reply(|_, _| {
                REPLIES.fetch_add(1, Ordering::SeqCst);
            });
            mo.emit_by_name::<()>(
                "ask-question",
                &[
                    &"The identity of the remote computer is unknown.",
                    &vec!["Log In Anyway".to_string(), "Cancel Login".to_string()],
                ],
            );
            mo.emit_by_name::<()>(
                "ask-password",
                &[
                    &"Password",
                    &"me",
                    &"",
                    &gio::AskPasswordFlags::NEED_PASSWORD,
                ],
            );
            FAKE.with(|f| f.borrow_mut().take());
            std::mem::forget(mo);
        });
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(
            REPLIES.load(Ordering::SeqCst),
            0,
            "a question answered before the window"
        );
    }
}
