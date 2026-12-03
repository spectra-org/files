//! The `Mounts` adapter on GIO (155): GIO's volume monitor (GVfs' udisks2,
//! MTP and gphoto monitors underneath where they run, as Nautilus) for
//! drives, volumes and mounts; GVfs for servers (`mount_enclosing_volume`).
//! A mount operation's questions go out as events and come back as
//! replies; GVfs is always told never to save a password.
//!
//! GLib's objects live on one thread that owns GLib's global default main
//! context (`thread`): the service's loop never sees a GLib type. Commands
//! are scheduled onto it (`MainContext::invoke`); events leave through the
//! callback.

mod devices;
mod owners;
mod thread;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gio::glib;
use gio::prelude::*;

use super::{MountCmd, MountEvent, Mounts, PasswordAsk, Reply};

pub struct GioMounts {
    ctx: glib::MainContext,
}

type Emit = Rc<dyn Fn(MountEvent)>;

/// The GIO thread's state.
struct State {
    monitor: gio::VolumeMonitor,
    emit: Emit,
    ops: HashMap<u64, gio::MountOperation>,
    objs: HashMap<String, devices::Obj>,
    /// Capacity and file system by device id.
    usage: HashMap<String, devices::Usage>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

impl GioMounts {
    /// Starts the GIO thread; `emit` gets every event (from that thread).
    pub fn start(emit: Box<dyn Fn(MountEvent) + Send>) -> GioMounts {
        let ctx = thread::spawn(move || {
            let monitor = gio::VolumeMonitor::get();
            STATE.with(|s| {
                *s.borrow_mut() = Some(State {
                    monitor: monitor.clone(),
                    emit: Rc::new(emit),
                    ops: HashMap::new(),
                    objs: HashMap::new(),
                    usage: HashMap::new(),
                })
            });
            thread::watch(monitor.upcast_ref(), devices::publish);
            devices::publish();
        });
        GioMounts { ctx }
    }
}

impl Mounts for GioMounts {
    fn send(&mut self, cmd: MountCmd) {
        self.ctx.invoke(move || run(cmd));
    }
}

fn emit(ev: MountEvent) {
    if let Some(e) = with(|s| s.emit.clone()) {
        e(ev);
    }
}

/// A mount operation whose questions go out as events. Each handler stops
/// the signal: GMountOperation's own class handlers reply "unhandled"
/// from `g_idle_add`, which this thread runs (GLib's default context), so
/// they would cancel every login before the window could answer.
pub(super) fn operation(op: u64) -> gio::MountOperation {
    let mo = gio::MountOperation::new();
    mo.connect_ask_password(move |mo, message, user, domain, flags| {
        use gio::AskPasswordFlags as F;
        mo.stop_signal_emission_by_name("ask-password");
        emit(MountEvent::AskPassword {
            op,
            ask: PasswordAsk {
                message: message.to_string(),
                user: user.to_string(),
                domain: domain.to_string(),
                need_user: flags.contains(F::NEED_USERNAME),
                need_domain: flags.contains(F::NEED_DOMAIN),
                anonymous: flags.contains(F::ANONYMOUS_SUPPORTED),
                saving: flags.contains(F::SAVING_SUPPORTED),
                sudo: false,
            },
        });
    });
    mo.connect_local("ask-question", false, move |v| {
        if let Some(mo) = v.first().and_then(|x| x.get::<gio::MountOperation>().ok()) {
            mo.stop_signal_emission_by_name("ask-question");
        }
        let message = v
            .get(1)
            .and_then(|x| x.get::<String>().ok())
            .unwrap_or_default();
        let choices = v
            .get(2)
            .and_then(|x| x.get::<Vec<String>>().ok())
            .unwrap_or_default();
        emit(MountEvent::AskQuestion {
            op,
            message,
            choices,
        });
        None
    });
    // Unmounting a busy device: no list of processes here; its last
    // choice (cancel), so the error says it is busy.
    mo.connect_local("show-processes", false, |v| {
        let mo = v.first().and_then(|x| x.get::<gio::MountOperation>().ok());
        let n = v
            .get(3)
            .and_then(|x| x.get::<Vec<String>>().ok())
            .map_or(0, |c| c.len());
        if let Some(mo) = mo {
            mo.stop_signal_emission_by_name("show-processes");
            mo.set_choice(n.saturating_sub(1) as i32);
            mo.reply(gio::MountOperationResult::Handled);
        }
        None
    });
    mo.connect_aborted(move |_| emit(MountEvent::Aborted { op }));
    with(|s| s.ops.insert(op, mo.clone()));
    mo
}

fn done(op: u64, result: Result<Option<std::path::PathBuf>, String>) {
    with(|s| s.ops.remove(&op));
    emit(MountEvent::Done { op, result });
    devices::publish();
}

fn run(cmd: MountCmd) {
    let none = None::<&gio::Cancellable>;
    match cmd {
        MountCmd::Reply { op, reply } => {
            let Some(mo) = with(|s| s.ops.get(&op).cloned()).flatten() else {
                return;
            };
            match reply {
                Reply::Password {
                    user,
                    domain,
                    password,
                    anonymous,
                } => {
                    if let Some(u) = user {
                        mo.set_username(Some(&u));
                    }
                    if let Some(d) = domain {
                        mo.set_domain(Some(&d));
                    }
                    mo.set_anonymous(anonymous);
                    mo.set_password(Some(&password.0));
                    // Files keeps passwords itself (155): GVfs never does.
                    mo.set_password_save(gio::PasswordSave::Never);
                    mo.reply(gio::MountOperationResult::Handled);
                }
                Reply::Choice(i) => {
                    mo.set_choice(i as i32);
                    mo.reply(gio::MountOperationResult::Handled);
                }
                Reply::Abort => mo.reply(gio::MountOperationResult::Aborted),
            }
        }
        MountCmd::Connect { op, uri, .. } => {
            let mo = operation(op);
            let file = gio::File::for_uri(&uri);
            let f = file.clone();
            file.mount_enclosing_volume(gio::MountMountFlags::NONE, Some(&mo), none, move |r| {
                let r = match r {
                    Err(e) if !e.matches(gio::IOErrorEnum::AlreadyMounted) => {
                        Err(e.message().to_string())
                    }
                    _ => Ok(f.path().or_else(|| devices::fuse_path_of(&f.uri()))),
                };
                done(op, r);
            });
        }
        MountCmd::Mount { op, id } => {
            let Some(devices::Obj::Volume(v)) = with(|s| s.objs.get(&id).cloned()).flatten() else {
                return done(op, Err("the device is gone".into()));
            };
            let mo = operation(op);
            let vol = v.clone();
            v.mount(gio::MountMountFlags::NONE, Some(&mo), none, move |r| {
                let r = r
                    .map(|()| vol.get_mount().and_then(|m| m.root().path()))
                    .map_err(|e| e.message().to_string());
                done(op, r);
            });
        }
        MountCmd::Unmount { op, id } => unmount(op, &id, false),
        MountCmd::Eject { op, id } => unmount(op, &id, true),
        MountCmd::Refresh => {
            with(|s| s.usage.clear());
            devices::publish();
        }
        MountCmd::Owners { dir } => owners::query(dir),
    }
}

fn unmount(op: u64, id: &str, eject: bool) {
    let none = None::<&gio::Cancellable>;
    let Some(obj) = with(|s| s.objs.get(id).cloned()).flatten() else {
        return done(op, Err("the device is gone".into()));
    };
    let mo = operation(op);
    let flags = gio::MountUnmountFlags::NONE;
    let cb = move |r: Result<(), glib::Error>| {
        done(op, r.map(|()| None).map_err(|e| e.message().to_string()))
    };
    let (mount, volume, drive) = obj.parts();
    if eject {
        if let Some(m) = mount.as_ref().filter(|m| m.can_eject()) {
            return m.eject_with_operation(flags, Some(&mo), none, cb);
        }
        if let Some(v) = volume.as_ref().filter(|v| v.can_eject()) {
            return v.eject_with_operation(flags, Some(&mo), none, cb);
        }
        if let Some(d) = drive.as_ref().filter(|d| d.can_eject()) {
            return d.eject_with_operation(flags, Some(&mo), none, cb);
        }
    }
    match mount {
        Some(m) => m.unmount_with_operation(flags, Some(&mo), none, cb),
        None => done(op, Err("not mounted".into())),
    }
}
