// SPDX-License-Identifier: GPL-3.0-or-later
//! Touchpad pinch zoom on Linux. winit only reports pinch gestures on macOS and iOS, so the viewer
//! listens for them itself: on Wayland through the pointer-gestures protocol on the window's own
//! display connection, on X11 through XInput 2.4 gesture events on a second connection to the
//! window. Both report the scale since the fingers went down; [Pinch] turns that into steps.

use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PinchEvent {
    Begin,
    /// The scale since the gesture began.
    Scale(f64),
    End,
}

/// Turns the cumulative scale of a gesture into the factor to zoom by since the last event.
#[derive(Debug, Default)]
pub struct Pinch {
    last: Option<f64>,
}

/// The most one event may zoom by, either way: a stray value must not throw the page away.
const MAX_STEP: f64 = 2.0;

impl Pinch {
    /// Between a gesture's Begin and End.
    pub fn active(&self) -> bool {
        self.last.is_some()
    }

    pub fn feed(&mut self, e: PinchEvent) -> Option<f32> {
        match e {
            PinchEvent::Begin => {
                self.last = Some(1.0);
                None
            }
            PinchEvent::End => {
                self.last = None;
                None
            }
            PinchEvent::Scale(s) => {
                let last = self.last?;
                if !(s.is_finite() && s > 0.0) || s == last {
                    return None;
                }
                self.last = Some(s);
                Some((s / last).clamp(1.0 / MAX_STEP, MAX_STEP) as f32)
            }
        }
    }
}

/// Start listening for pinches on the window [cc] was made for. Calls [wake] after each event.
/// None where neither Wayland pointer gestures nor XInput 2.4 are available.
pub fn listen(cc: &eframe::CreationContext<'_>, wake: impl Fn() + Send + 'static) -> Option<Receiver<PinchEvent>> {
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
        let (tx, rx) = channel();
        let display = cc.display_handle().ok()?.as_raw();
        let window = cc.window_handle().ok()?.as_raw();
        let ok = match (display, window) {
            (RawDisplayHandle::Wayland(d), _) => wayland::listen(d.display.as_ptr(), tx, Box::new(wake)),
            (_, RawWindowHandle::Xlib(w)) => x11::listen(w.window as u32, tx, Box::new(wake)),
            (_, RawWindowHandle::Xcb(w)) => x11::listen(w.window.get(), tx, Box::new(wake)),
            _ => Err("no Wayland or X11 window".into()),
        };
        match ok {
            Ok(()) => Some(rx),
            Err(e) => {
                eprintln!("onecoat-viewer: touchpad pinch zoom unavailable ({e}); Ctrl+scroll zooms");
                None
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (cc, wake, channel::<PinchEvent>);
        None
    }
}

type Wake = Box<dyn Fn() + Send>;

#[cfg(target_os = "linux")]
fn send(tx: &Sender<PinchEvent>, wake: &Wake, e: PinchEvent) -> bool {
    let ok = tx.send(e).is_ok();
    wake();
    ok
}

#[cfg(target_os = "linux")]
mod wayland {
    use super::{send, PinchEvent, Wake};
    use std::sync::mpsc::Sender;
    use wayland_client::backend::Backend;
    use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat};
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
    use wayland_protocols::wp::pointer_gestures::zv1::client::{zwp_pointer_gesture_pinch_v1 as pinch, zwp_pointer_gestures_v1 as gestures};

    struct State {
        tx: Sender<PinchEvent>,
        wake: Wake,
        seat: Option<wl_seat::WlSeat>,
        gestures: Option<gestures::ZwpPointerGesturesV1>,
        pinch: Option<(wl_pointer::WlPointer, pinch::ZwpPointerGesturePinchV1)>,
        alive: bool,
    }

    impl State {
        /// Once both the seat has a pointer and the gestures global is bound, ask for its pinches.
        /// When the pointer goes away (the last mouse or touchpad unplugged), let go of it, to hook
        /// into the next one.
        fn hook(&mut self, qh: &QueueHandle<State>, has_pointer: bool) {
            match (has_pointer, &self.seat, &self.gestures, &self.pinch) {
                (true, Some(seat), Some(g), None) => {
                    let pointer = seat.get_pointer(qh, ());
                    let p = g.get_pinch_gesture(&pointer, qh, ());
                    self.pinch = Some((pointer, p));
                }
                (false, _, _, Some(_)) => {
                    if let Some((pointer, _)) = self.pinch.take() {
                        if pointer.version() >= 3 {
                            pointer.release();
                        }
                    }
                    let _ = send(&self.tx, &self.wake, PinchEvent::End);
                }
                _ => {}
            }
        }
    }

    pub fn listen(display: *mut std::ffi::c_void, tx: Sender<PinchEvent>, wake: Wake) -> Result<(), String> {
        // Safety: the display belongs to the window. This thread only reads events from it while
        // it is open, and never frees anything on it (see the end of the thread).
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let conn = Connection::from_backend(backend);
        let mut queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut state = State { tx, wake, seat: None, gestures: None, pinch: None, alive: true };
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        if state.gestures.is_none() {
            return Err("the compositor offers no pointer gestures".into());
        }
        std::thread::Builder::new()
            .name("pinch".into())
            .spawn(move || {
                while state.alive && queue.blocking_dispatch(&mut state).is_ok() {}
                // The loop ends when the window closes. Its display may be disconnected already,
                // and destroying our proxies, queue or connection now would make libwayland touch
                // freed memory (a crash on exit, seen on KDE). Leave them: the process is ending.
                std::mem::forget(state);
                std::mem::forget(queue);
                std::mem::forget(conn);
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(s: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
            if let wl_registry::Event::Global { name, interface, version } = e {
                if interface == wl_seat::WlSeat::interface().name && s.seat.is_none() {
                    s.seat = Some(reg.bind(name, version.min(5), qh, ()));
                } else if interface == gestures::ZwpPointerGesturesV1::interface().name {
                    s.gestures = Some(reg.bind(name, version.min(1), qh, ()));
                }
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for State {
        fn event(s: &mut Self, _: &wl_seat::WlSeat, e: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
            if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(c) } = e {
                s.hook(qh, c.contains(wl_seat::Capability::Pointer));
            }
        }
    }

    impl Dispatch<wl_pointer::WlPointer, ()> for State {
        fn event(_: &mut Self, _: &wl_pointer::WlPointer, _: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            // The window's own pointer (winit's) moves the view; this one only carries pinches.
        }
    }

    impl Dispatch<gestures::ZwpPointerGesturesV1, ()> for State {
        fn event(_: &mut Self, _: &gestures::ZwpPointerGesturesV1, _: gestures::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<pinch::ZwpPointerGesturePinchV1, ()> for State {
        fn event(s: &mut Self, _: &pinch::ZwpPointerGesturePinchV1, e: pinch::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            let ev = match e {
                pinch::Event::Begin { .. } => PinchEvent::Begin,
                pinch::Event::Update { scale, .. } => PinchEvent::Scale(scale),
                pinch::Event::End { .. } => PinchEvent::End,
                _ => return,
            };
            s.alive = send(&s.tx, &s.wake, ev);
        }
    }
}

#[cfg(target_os = "linux")]
mod x11 {
    use super::{send, PinchEvent, Wake};
    use std::sync::mpsc::Sender;
    use x11rb::connection::Connection;
    use x11rb::protocol::xinput::{self, ConnectionExt as _, EventMask, XIEventMask};
    use x11rb::protocol::Event;

    /// XI 2.4 gesture events: GesturePinchBegin, Update, End (event types 27–29).
    const PINCH_MASK: u32 = (1 << 27) | (1 << 28) | (1 << 29);

    pub fn listen(window: u32, tx: Sender<PinchEvent>, wake: Wake) -> Result<(), String> {
        let (conn, _) = x11rb::connect(None).map_err(|e| e.to_string())?;
        let v = conn.xinput_xi_query_version(2, 4).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?;
        if (v.major_version, v.minor_version) < (2, 4) {
            return Err(format!("the X server has XInput {}.{}, gestures need 2.4", v.major_version, v.minor_version));
        }
        let mask = EventMask { deviceid: u16::from(bool::from(xinput::Device::ALL_MASTER)), mask: vec![XIEventMask::from(PINCH_MASK)] };
        conn.xinput_xi_select_events(window, &[mask]).map_err(|e| e.to_string())?.check().map_err(|e| e.to_string())?;
        let fp = |v: i32| v as f64 / 65536.0;
        std::thread::Builder::new()
            .name("pinch".into())
            .spawn(move || {
                while let Ok(e) = conn.wait_for_event() {
                    let ev = match e {
                        Event::XinputGesturePinchBegin(_) => PinchEvent::Begin,
                        Event::XinputGesturePinchUpdate(u) => PinchEvent::Scale(fp(u.scale)),
                        Event::XinputGesturePinchEnd(_) => PinchEvent::End,
                        _ => continue,
                    };
                    if !send(&tx, &wake, ev) {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
