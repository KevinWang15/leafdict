use super::extract::{PlatformStatus, PointerState, ProbeOutcome, TextSample};
use std::time::{Duration, Instant};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{self, ConnectionExt as _, KeyButMask};
use x11rb::rust_connection::RustConnection;
use zbus::blocking::{Connection as DbusConnection, connection::Builder as DbusBuilder};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const COORD_TYPE_SCREEN: u32 = 0;
const STATE_DEFUNCT: u32 = 1 << 6;
const STATE_ICONIFIED: u32 = 1 << 15;
const STATE_SHOWING: u32 = 1 << 25;

fn is_wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

pub fn initial_status() -> PlatformStatus {
    if is_wayland_session() && std::env::var_os("DISPLAY").is_none() {
        return PlatformStatus {
            supported: false,
            ready: false,
            needs_permission: false,
            summary: "Wayland blocks global pointer inspection for security. Use leafdict --clipboard or bind a desktop shortcut.".into(),
        };
    }
    if is_wayland_session() {
        return PlatformStatus {
            supported: false,
            ready: false,
            needs_permission: false,
            summary: "Wayland isolates global pointer lookup across apps. Hover-to-lookup works on X11 sessions; on Wayland use leafdict --clipboard.".into(),
        };
    }
    if std::env::var_os("DISPLAY").is_none() {
        return PlatformStatus {
            supported: false,
            ready: false,
            needs_permission: false,
            summary: "No X11 display detected.".into(),
        };
    }
    match connect_atspi() {
        Some(_) => PlatformStatus {
            supported: true,
            ready: true,
            needs_permission: false,
            summary:
                "X11 + AT-SPI2 ready — works in GTK, Qt, Firefox, Chromium, and accessible apps."
                    .into(),
        },
        None => PlatformStatus {
            supported: true,
            ready: false,
            needs_permission: false,
            summary:
                "X11 pointer active, waiting for the AT-SPI2 accessibility bus (org.a11y.Bus)."
                    .into(),
        },
    }
}

pub fn request_permission() -> bool {
    true
}

fn connect_atspi() -> Option<DbusConnection> {
    let session = DbusBuilder::session()
        .ok()?
        .method_timeout(Duration::from_millis(250))
        .build()
        .ok()?;
    let reply = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .ok()?;
    let addr: String = reply.body().deserialize().ok()?;
    if addr.is_empty() {
        return None;
    }
    DbusBuilder::address(addr.as_str())
        .ok()?
        .method_timeout(Duration::from_millis(120))
        .build()
        .ok()
}

pub struct Backend {
    x11: Option<(RustConnection, xproto::Window, xproto::Atom, u16)>,
    atspi: Option<DbusConnection>,
    last_atspi_retry: Instant,
    own_pid: u32,
}

impl Backend {
    pub fn new() -> Self {
        let x11 = if is_wayland_session() {
            None
        } else {
            RustConnection::connect(None)
                .ok()
                .and_then(|(conn, screen)| {
                    let setup = &conn.setup().roots[screen];
                    let root = setup.root;
                    let width = setup.width_in_pixels;
                    let atom = conn
                        .intern_atom(false, b"_NET_WM_PID")
                        .ok()?
                        .reply()
                        .ok()?
                        .atom;
                    Some((conn, root, atom, width))
                })
        };
        let atspi = if x11.is_some() { connect_atspi() } else { None };
        Self {
            x11,
            atspi,
            last_atspi_retry: Instant::now(),
            own_pid: std::process::id(),
        }
    }

    pub fn supported(&self) -> bool {
        self.x11.is_some()
    }

    pub fn physical_screen_width(&self) -> Option<f32> {
        self.x11.as_ref().map(|(_, _, _, w)| f32::from(*w))
    }

    pub fn poll_pointer(&mut self) -> Option<PointerState> {
        let (conn, root, _, _) = self.x11.as_ref()?;
        let reply = conn.query_pointer(*root).ok()?.reply().ok()?;
        let mask = reply.mask;
        let button_down = mask.intersects(
            KeyButMask::BUTTON1
                | KeyButMask::BUTTON2
                | KeyButMask::BUTTON3
                | KeyButMask::BUTTON4
                | KeyButMask::BUTTON5,
        );
        Some(PointerState {
            x: i32::from(reply.root_x),
            y: i32::from(reply.root_y),
            ctrl: mask.contains(KeyButMask::CONTROL),
            alt: mask.contains(KeyButMask::MOD1),
            shift: mask.contains(KeyButMask::SHIFT),
            button_down,
        })
    }

    pub fn probe(&mut self, x: i32, y: i32) -> ProbeOutcome {
        let target_pid = self.window_pid_at_pointer();
        if target_pid == Some(self.own_pid) {
            return ProbeOutcome::OwnWindow;
        }
        if self.atspi.is_none() && self.last_atspi_retry.elapsed() >= Duration::from_secs(3) {
            self.last_atspi_retry = Instant::now();
            self.atspi = connect_atspi();
        }
        let Some(conn) = self.atspi.as_ref() else {
            return ProbeOutcome::Empty;
        };
        match query_atspi_at_point(conn, x, y, target_pid, self.own_pid) {
            Ok(Some(sample)) => ProbeOutcome::Text(sample),
            Ok(None) => ProbeOutcome::Empty,
            Err(_) => {
                // Bus may have restarted; drop connection so next backoff reconnects cleanly.
                self.atspi = None;
                self.last_atspi_retry = Instant::now();
                ProbeOutcome::Empty
            }
        }
    }

    fn window_pid_at_pointer(&self) -> Option<u32> {
        let (conn, root, pid_atom, _) = self.x11.as_ref()?;
        let mut current = conn.query_pointer(*root).ok()?.reply().ok()?.child;
        let mut depth = 0;
        while current != 0 && depth < 8 {
            if let Some(pid) = read_window_pid(conn, current, *pid_atom) {
                return Some(pid);
            }
            // Descend into WM frame window (e.g., xfwm4 wraps client windows) to find _NET_WM_PID.
            let next = conn.query_pointer(current).ok()?.reply().ok()?.child;
            if next == 0 || next == current {
                break;
            }
            current = next;
            depth += 1;
        }
        None
    }
}

fn read_window_pid(
    conn: &RustConnection,
    window: xproto::Window,
    pid_atom: xproto::Atom,
) -> Option<u32> {
    let reply = conn
        .get_property(false, window, pid_atom, xproto::AtomEnum::CARDINAL, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    reply.value32()?.next()
}

type ObjRef = (String, OwnedObjectPath);

fn is_null_ref(obj: &ObjRef) -> bool {
    obj.0.is_empty() || obj.1.as_str().is_empty() || obj.1.as_str() == "/org/a11y/atspi/null"
}

fn get_children(conn: &DbusConnection, bus: &str, path: &str) -> Result<Vec<ObjRef>, zbus::Error> {
    let reply = conn.call_method(
        Some(bus),
        path,
        Some("org.a11y.atspi.Accessible"),
        "GetChildren",
        &(),
    )?;
    reply.body().deserialize()
}

fn get_state(conn: &DbusConnection, bus: &str, path: &str) -> Option<u32> {
    let reply = conn
        .call_method(
            Some(bus),
            path,
            Some("org.a11y.atspi.Accessible"),
            "GetState",
            &(),
        )
        .ok()?;
    let states: Vec<u32> = reply.body().deserialize().ok()?;
    states.first().copied()
}

fn is_showing(conn: &DbusConnection, bus: &str, path: &str) -> bool {
    let Some(state0) = get_state(conn, bus, path) else {
        return true;
    };
    (state0 & STATE_SHOWING) != 0
        && (state0 & STATE_ICONIFIED) == 0
        && (state0 & STATE_DEFUNCT) == 0
}

fn get_extents(conn: &DbusConnection, bus: &str, path: &str) -> Option<(i32, i32, i32, i32)> {
    let reply = conn
        .call_method(
            Some(bus),
            path,
            Some("org.a11y.atspi.Component"),
            "GetExtents",
            &(COORD_TYPE_SCREEN,),
        )
        .ok()?;
    reply.body().deserialize().ok()
}

fn rect_contains(rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    let (rx, ry, rw, rh) = rect;
    rw > 0 && rh > 0 && x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

fn get_accessible_at_point(
    conn: &DbusConnection,
    bus: &str,
    path: &str,
    x: i32,
    y: i32,
) -> Option<ObjRef> {
    let reply = conn
        .call_method(
            Some(bus),
            path,
            Some("org.a11y.atspi.Component"),
            "GetAccessibleAtPoint",
            &(x, y, COORD_TYPE_SCREEN),
        )
        .ok()?;
    let obj: ObjRef = reply.body().deserialize().ok()?;
    if is_null_ref(&obj) { None } else { Some(obj) }
}

fn get_interfaces(conn: &DbusConnection, bus: &str, path: &str) -> Vec<String> {
    conn.call_method(
        Some(bus),
        path,
        Some("org.a11y.atspi.Accessible"),
        "GetInterfaces",
        &(),
    )
    .ok()
    .and_then(|reply| reply.body().deserialize().ok())
    .unwrap_or_default()
}

fn get_dbus_pid(conn: &DbusConnection, bus: &str) -> Option<u32> {
    let reply = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetConnectionUnixProcessID",
            &(bus,),
        )
        .ok()?;
    reply.body().deserialize().ok()
}

fn get_property_i32(
    conn: &DbusConnection,
    bus: &str,
    path: &str,
    iface: &str,
    prop: &str,
) -> Option<i32> {
    let reply = conn
        .call_method(
            Some(bus),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(iface, prop),
        )
        .ok()?;
    let val: OwnedValue = reply.body().deserialize().ok()?;
    i32::try_from(val).ok()
}

fn get_property_string(
    conn: &DbusConnection,
    bus: &str,
    path: &str,
    iface: &str,
    prop: &str,
) -> Option<String> {
    let reply = conn
        .call_method(
            Some(bus),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(iface, prop),
        )
        .ok()?;
    let val: OwnedValue = reply.body().deserialize().ok()?;
    String::try_from(val).ok()
}

fn extract_from_accessible(
    conn: &DbusConnection,
    bus: &str,
    path: &str,
    x: i32,
    y: i32,
) -> Option<TextSample> {
    let interfaces = get_interfaces(conn, bus, path);
    if interfaces.iter().any(|i| i == "org.a11y.atspi.Text")
        && let Ok(reply) = conn.call_method(
            Some(bus),
            path,
            Some("org.a11y.atspi.Text"),
            "GetOffsetAtPoint",
            &(x, y, COORD_TYPE_SCREEN),
        )
        && let Ok(offset) = reply.body().deserialize::<i32>()
        && offset >= 0
    {
        // Verify pointer is actually near the character glyph, not far in blank margin.
        if let Ok(ext_reply) = conn.call_method(
            Some(bus),
            path,
            Some("org.a11y.atspi.Text"),
            "GetCharacterExtents",
            &(offset, COORD_TYPE_SCREEN),
        ) && let Ok((cx, cy, cw, ch)) = ext_reply.body().deserialize::<(i32, i32, i32, i32)>()
            && cw > 0
            && ch > 0
            && (x < cx - 24 || x > cx + cw + 24 || y < cy - 16 || y > cy + ch + 16)
        {
            return None;
        }
        let count = get_property_i32(conn, bus, path, "org.a11y.atspi.Text", "CharacterCount")
            .unwrap_or(offset + 32)
            .max(offset + 1);
        let start = (offset - 32).max(0);
        let end = (offset + 32).min(count);
        if let Ok(text_reply) = conn.call_method(
            Some(bus),
            path,
            Some("org.a11y.atspi.Text"),
            "GetText",
            &(start, end),
        ) && let Ok(text) = text_reply.body().deserialize::<String>()
            && !text.trim().is_empty()
        {
            return Some(TextSample {
                text,
                char_offset: Some((offset - start) as usize),
            });
        }
    }

    // Fallback for short accessible labels / buttons / links whose extents tightly contain (x, y).
    if let Some((ex, ey, ew, eh)) = get_extents(conn, bus, path)
        && rect_contains((ex, ey, ew, eh), x, y)
        && ew <= 480
        && eh <= 72
        && let Some(name) =
            get_property_string(conn, bus, path, "org.a11y.atspi.Accessible", "Name")
    {
        let trimmed = name.trim();
        if !trimmed.is_empty() && trimmed.chars().count() <= 40 {
            return Some(TextSample {
                text: trimmed.to_owned(),
                char_offset: None,
            });
        }
    }
    None
}

fn descend_to_point(conn: &DbusConnection, start: ObjRef, x: i32, y: i32) -> Vec<ObjRef> {
    let mut trail = vec![start];
    for _ in 0..24 {
        let current = trail.last().unwrap().clone();
        let next = get_accessible_at_point(conn, &current.0, current.1.as_str(), x, y)
            .filter(|child| child != &current)
            .or_else(|| {
                let children = get_children(conn, &current.0, current.1.as_str()).ok()?;
                let mut best: Option<(i64, ObjRef)> = None;
                for child in children.into_iter().take(64) {
                    if is_null_ref(&child) || child == current {
                        continue;
                    }
                    if !is_showing(conn, &child.0, child.1.as_str()) {
                        continue;
                    }
                    if let Some(ext) = get_extents(conn, &child.0, child.1.as_str())
                        && rect_contains(ext, x, y)
                    {
                        let area = i64::from(ext.2) * i64::from(ext.3);
                        if best
                            .as_ref()
                            .is_none_or(|(best_area, _)| area <= *best_area)
                        {
                            best = Some((area, child));
                        }
                    }
                }
                best.map(|(_, child)| child)
            });
        match next {
            Some(child) if !trail.contains(&child) => trail.push(child),
            _ => break,
        }
    }
    trail
}

fn query_atspi_at_point(
    conn: &DbusConnection,
    x: i32,
    y: i32,
    target_pid: Option<u32>,
    own_pid: u32,
) -> Result<Option<TextSample>, zbus::Error> {
    let apps = get_children(
        conn,
        "org.a11y.atspi.Registry",
        "/org/a11y/atspi/accessible/root",
    )?;
    let mut matching_apps = Vec::new();
    let mut other_apps = Vec::new();

    for app in apps {
        if is_null_ref(&app) {
            continue;
        }
        let pid = get_dbus_pid(conn, &app.0);
        if pid == Some(own_pid) {
            continue;
        }
        if target_pid.is_some() && pid == target_pid {
            matching_apps.push(app);
        } else if target_pid.is_none() {
            other_apps.push(app);
        }
    }

    let apps_to_scan = if !matching_apps.is_empty() {
        matching_apps
    } else {
        other_apps
    };

    for app in apps_to_scan {
        let Ok(frames) = get_children(conn, &app.0, app.1.as_str()) else {
            continue;
        };
        for frame in frames.into_iter().rev().take(16) {
            if is_null_ref(&frame) || !is_showing(conn, &frame.0, frame.1.as_str()) {
                continue;
            }
            if let Some(ext) = get_extents(conn, &frame.0, frame.1.as_str())
                && ext.2 > 0
                && ext.3 > 0
                && !rect_contains(ext, x, y)
            {
                continue;
            }
            let trail = descend_to_point(conn, frame, x, y);
            for node in trail.into_iter().rev().take(3) {
                if let Some(sample) = extract_from_accessible(conn, &node.0, node.1.as_str(), x, y)
                {
                    return Ok(Some(sample));
                }
            }
        }
    }
    Ok(None)
}
