use super::extract::{PlatformStatus, PointerState, ProbeOutcome, TextSample};
use std::collections::HashSet;
use std::ffi::{c_char, c_void};
use std::ptr;

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFAllocatorRef = *const c_void;
type CFIndex = isize;
type CFStringEncoding = u32;
type AXUIElementRef = *const c_void;
type AXValueRef = *const c_void;
type AXError = i32;
type CGEventRef = *const c_void;
type CGEventFlags = u64;

const K_CF_STRING_ENCODING_UTF8: CFStringEncoding = 0x0800_0100;
const K_AX_ERROR_SUCCESS: AXError = 0;
const K_AX_VALUE_TYPE_CG_POINT: u32 = 1;
const K_AX_VALUE_TYPE_CG_RECT: u32 = 3;
const K_AX_VALUE_TYPE_CF_RANGE: u32 = 4;
const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION: i32 = 0;
const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 0x0002_0000;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x0004_0000;
const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CFRange {
    location: CFIndex,
    length: CFIndex,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFAllocatorDefault: CFAllocatorRef;
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;

    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringCreateWithBytes(
        alloc: CFAllocatorRef,
        bytes: *const u8,
        num_bytes: CFIndex,
        encoding: CFStringEncoding,
        is_external_representation: u8,
    ) -> CFStringRef;
    fn CFStringGetLength(the_string: CFStringRef) -> CFIndex;
    fn CFStringGetMaximumSizeForEncoding(length: CFIndex, encoding: CFStringEncoding) -> CFIndex;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: CFStringEncoding,
    ) -> u8;
    fn CFDictionaryCreate(
        allocator: CFAllocatorRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        num_values: CFIndex,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFDictionaryRef;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreate(source: *const c_void) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventSourceFlagsState(state_id: i32) -> CGEventFlags;
    fn CGEventSourceButtonState(state_id: i32, button: u32) -> u8;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyElementAtPosition(
        application: AXUIElementRef,
        x: f32,
        y: f32,
        element: *mut AXUIElementRef,
    ) -> AXError;
    fn AXUIElementGetPid(element: AXUIElementRef, pid: *mut i32) -> AXError;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AXError;
    fn AXUIElementCopyParameterizedAttributeValue(
        element: AXUIElementRef,
        parameterized_attribute: CFStringRef,
        parameter: CFTypeRef,
        result: *mut CFTypeRef,
    ) -> AXError;
    fn AXValueCreate(the_type: u32, value_ptr: *const c_void) -> AXValueRef;
    fn AXValueGetValue(value: AXValueRef, the_type: u32, value_ptr: *mut c_void) -> u8;
}

struct CfOwned(CFTypeRef);

impl CfOwned {
    fn new(ptr: CFTypeRef) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }

    fn as_ptr(&self) -> CFTypeRef {
        self.0
    }
}

impl Drop for CfOwned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cf_str(s: &str) -> Option<CfOwned> {
    let ptr = unsafe {
        CFStringCreateWithBytes(
            kCFAllocatorDefault,
            s.as_ptr(),
            s.len() as CFIndex,
            K_CF_STRING_ENCODING_UTF8,
            0,
        )
    };
    CfOwned::new(ptr)
}

fn cf_to_string(value: CFTypeRef) -> Option<String> {
    if value.is_null() {
        return None;
    }
    unsafe {
        if CFGetTypeID(value) != CFStringGetTypeID() {
            return None;
        }
        let len = CFStringGetLength(value);
        if len <= 0 {
            return Some(String::new());
        }
        let cap = CFStringGetMaximumSizeForEncoding(len, K_CF_STRING_ENCODING_UTF8) + 1;
        if cap <= 0 || cap > 256 * 1024 {
            return None;
        }
        let mut buf = vec![0u8; cap as usize];
        if CFStringGetCString(
            value,
            buf.as_mut_ptr().cast::<c_char>(),
            cap,
            K_CF_STRING_ENCODING_UTF8,
        ) == 0
        {
            return None;
        }
        let nul = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8(buf[..nul].to_vec()).ok()
    }
}

fn copy_attr(element: AXUIElementRef, name: &str) -> Option<CfOwned> {
    let key = cf_str(name)?;
    let mut out: CFTypeRef = ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(element, key.as_ptr(), &mut out) };
    if err == K_AX_ERROR_SUCCESS {
        CfOwned::new(out)
    } else {
        None
    }
}

fn copy_param_attr(element: AXUIElementRef, name: &str, param: CFTypeRef) -> Option<CfOwned> {
    let key = cf_str(name)?;
    let mut out: CFTypeRef = ptr::null();
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeValue(element, key.as_ptr(), param, &mut out)
    };
    if err == K_AX_ERROR_SUCCESS {
        CfOwned::new(out)
    } else {
        None
    }
}

pub fn initial_status() -> PlatformStatus {
    let trusted = unsafe { AXIsProcessTrusted() != 0 };
    if trusted {
        PlatformStatus {
            supported: true,
            ready: true,
            needs_permission: false,
            summary: "Accessibility granted — hover works across native macOS apps, Safari, Chrome, and PDFs.".into(),
        }
    } else {
        PlatformStatus {
            supported: true,
            ready: false,
            needs_permission: true,
            summary:
                "macOS Accessibility permission is required to read the word beneath your pointer."
                    .into(),
        }
    }
}

pub fn request_permission() -> bool {
    let Some(key) = cf_str("AXTrustedCheckOptionPrompt") else {
        return false;
    };
    unsafe {
        let keys = [key.as_ptr()];
        let values = [kCFBooleanTrue];
        let dict = CFDictionaryCreate(
            kCFAllocatorDefault,
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let Some(dict) = CfOwned::new(dict) else {
            return false;
        };
        AXIsProcessTrustedWithOptions(dict.as_ptr()) != 0
    }
}

pub struct Backend {
    system_wide: Option<CfOwned>,
    enhanced_pids: HashSet<i32>,
    own_pid: i32,
}

impl Backend {
    pub fn new() -> Self {
        Self {
            system_wide: CfOwned::new(unsafe { AXUIElementCreateSystemWide() }),
            enhanced_pids: HashSet::new(),
            own_pid: std::process::id() as i32,
        }
    }

    pub fn supported(&self) -> bool {
        self.system_wide.is_some()
    }

    pub fn physical_screen_width(&self) -> Option<f32> {
        None
    }

    pub fn poll_pointer(&mut self) -> Option<PointerState> {
        let event = CfOwned::new(unsafe { CGEventCreate(ptr::null()) })?;
        let loc = unsafe { CGEventGetLocation(event.as_ptr()) };
        let flags = unsafe { CGEventSourceFlagsState(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION) };
        let left_down = unsafe {
            CGEventSourceButtonState(
                K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION,
                K_CG_MOUSE_BUTTON_LEFT,
            ) != 0
        };
        let right_down = unsafe {
            CGEventSourceButtonState(
                K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION,
                K_CG_MOUSE_BUTTON_RIGHT,
            ) != 0
        };
        Some(PointerState {
            x: loc.x.round() as i32,
            y: loc.y.round() as i32,
            ctrl: (flags & K_CG_EVENT_FLAG_MASK_CONTROL) != 0,
            alt: (flags & K_CG_EVENT_FLAG_MASK_ALTERNATE) != 0,
            shift: (flags & K_CG_EVENT_FLAG_MASK_SHIFT) != 0,
            button_down: left_down || right_down,
        })
    }

    pub fn probe(&mut self, x: i32, y: i32) -> ProbeOutcome {
        if unsafe { AXIsProcessTrusted() == 0 } {
            return ProbeOutcome::Empty;
        }
        let Some(system_wide) = &self.system_wide else {
            return ProbeOutcome::Empty;
        };
        let mut raw_element: AXUIElementRef = ptr::null();
        let err = unsafe {
            AXUIElementCopyElementAtPosition(
                system_wide.as_ptr(),
                x as f32,
                y as f32,
                &mut raw_element,
            )
        };
        if err != K_AX_ERROR_SUCCESS {
            return ProbeOutcome::Empty;
        }
        let Some(element) = CfOwned::new(raw_element) else {
            return ProbeOutcome::Empty;
        };

        let mut pid: i32 = 0;
        if unsafe { AXUIElementGetPid(element.as_ptr(), &mut pid) } == K_AX_ERROR_SUCCESS {
            if pid == self.own_pid {
                return ProbeOutcome::OwnWindow;
            }
            // Gently request enhanced AX tree once per Chromium / Electron / browser app.
            if self.enhanced_pids.insert(pid)
                && let Some(app) = CfOwned::new(unsafe { AXUIElementCreateApplication(pid) })
                && let Some(attr) = cf_str("AXEnhancedUserInterface")
            {
                let _ = unsafe {
                    AXUIElementSetAttributeValue(app.as_ptr(), attr.as_ptr(), kCFBooleanTrue)
                };
            }
        }

        let pt = CGPoint {
            x: f64::from(x),
            y: f64::from(y),
        };
        let Some(point_val) = CfOwned::new(unsafe {
            AXValueCreate(K_AX_VALUE_TYPE_CG_POINT, (&raw const pt).cast::<c_void>())
        }) else {
            return ProbeOutcome::Empty;
        };

        // 1. Standard AppKit / PDF / text views: AXRangeForPosition + AXStringForRange
        if let Some(sample) = extract_via_range(element.as_ptr(), point_val.as_ptr(), pt) {
            return ProbeOutcome::Text(sample);
        }

        // 2. Safari / Chrome / WebKit / Electron web areas: AXTextMarkerForPosition
        if let Some(sample) = extract_via_text_marker(element.as_ptr(), point_val.as_ptr()) {
            return ProbeOutcome::Text(sample);
        }

        // 3. Fallback for short labels, titles, buttons, and menu items
        for attr in ["AXValue", "AXTitle", "AXDescription"] {
            if let Some(val) = copy_attr(element.as_ptr(), attr)
                && let Some(text) = cf_to_string(val.as_ptr())
            {
                let trimmed = text.trim();
                if !trimmed.is_empty() && trimmed.chars().count() <= 40 {
                    return ProbeOutcome::Text(TextSample {
                        text: trimmed.to_owned(),
                        char_offset: None,
                    });
                }
            }
        }

        ProbeOutcome::Empty
    }
}

fn extract_via_range(
    element: AXUIElementRef,
    point_val: CFTypeRef,
    pt: CGPoint,
) -> Option<TextSample> {
    let range_val = copy_param_attr(element, "AXRangeForPosition", point_val)?;
    let mut range = CFRange {
        location: 0,
        length: 0,
    };
    let ok = unsafe {
        AXValueGetValue(
            range_val.as_ptr(),
            K_AX_VALUE_TYPE_CF_RANGE,
            (&raw mut range).cast::<c_void>(),
        ) != 0
    };
    if !ok || range.location < 0 {
        return None;
    }

    // Verify pointer is actually near the glyph bounds, not far in blank line margins.
    if let Some(bounds_val) = copy_param_attr(element, "AXBoundsForRange", range_val.as_ptr()) {
        let mut rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: 0.0,
                height: 0.0,
            },
        };
        let got_rect = unsafe {
            AXValueGetValue(
                bounds_val.as_ptr(),
                K_AX_VALUE_TYPE_CG_RECT,
                (&raw mut rect).cast::<c_void>(),
            ) != 0
        };
        if got_rect
            && rect.size.width > 0.0
            && rect.size.height > 0.0
            && (pt.x < rect.origin.x - 24.0
                || pt.x > rect.origin.x + rect.size.width + 24.0
                || pt.y < rect.origin.y - 16.0
                || pt.y > rect.origin.y + rect.size.height + 16.0)
        {
            return None;
        }
    }

    let loc = range.location;
    let start = (loc - 32).max(0);
    let query_range = CFRange {
        location: start,
        length: 64,
    };
    if let Some(query_val) = CfOwned::new(unsafe {
        AXValueCreate(
            K_AX_VALUE_TYPE_CF_RANGE,
            (&raw const query_range).cast::<c_void>(),
        )
    }) && let Some(str_val) = copy_param_attr(element, "AXStringForRange", query_val.as_ptr())
        && let Some(text) = cf_to_string(str_val.as_ptr())
        && !text.trim().is_empty()
    {
        return Some(TextSample {
            text,
            char_offset: Some((loc - start) as usize),
        });
    }

    // Fallback: slice AXValue around UTF-16/char location if AXStringForRange is unavailable.
    if let Some(val) = copy_attr(element, "AXValue")
        && let Some(full) = cf_to_string(val.as_ptr())
        && !full.trim().is_empty()
    {
        let chars: Vec<char> = full.chars().collect();
        let idx = (loc as usize).min(chars.len().saturating_sub(1));
        let lo = idx.saturating_sub(32);
        let hi = (idx + 32).min(chars.len());
        let snippet: String = chars[lo..hi].iter().collect();
        return Some(TextSample {
            text: snippet,
            char_offset: Some(idx - lo),
        });
    }
    None
}

fn extract_via_text_marker(element: AXUIElementRef, point_val: CFTypeRef) -> Option<TextSample> {
    let marker = copy_param_attr(element, "AXTextMarkerForPosition", point_val)?;

    // Try line marker range first, plus left-word / right-word fallbacks for WebKit & Chromium.
    if let Some(line_range) = copy_param_attr(
        element,
        "AXLineTextMarkerRangeForTextMarker",
        marker.as_ptr(),
    ) && let Some(line_str_val) =
        copy_param_attr(element, "AXStringForTextMarkerRange", line_range.as_ptr())
        && let Some(line) = cf_to_string(line_str_val.as_ptr())
        && !line.trim().is_empty()
    {
        // Try computing cursor index within the line via AXIndexForTextMarker when available.
        let offset = copy_param_attr(element, "AXIndexForTextMarker", marker.as_ptr()).and_then(
            |cursor_idx_ref| {
                let start_marker = copy_param_attr(
                    element,
                    "AXStartTextMarkerForTextMarkerRange",
                    line_range.as_ptr(),
                )?;
                let start_idx_ref =
                    copy_param_attr(element, "AXIndexForTextMarker", start_marker.as_ptr())?;
                let c_idx = cf_number_i64(cursor_idx_ref.as_ptr())?;
                let s_idx = cf_number_i64(start_idx_ref.as_ptr())?;
                (c_idx >= s_idx).then_some((c_idx - s_idx) as usize)
            },
        );
        if offset.is_some() {
            return Some(TextSample {
                text: line,
                char_offset: offset,
            });
        }
    }

    // Fallback: ask WebKit/Chromium directly for the word marker range at the pointer.
    for attr in [
        "AXRightWordTextMarkerRangeForTextMarker",
        "AXLeftWordTextMarkerRangeForTextMarker",
    ] {
        if let Some(word_range) = copy_param_attr(element, attr, marker.as_ptr())
            && let Some(word_str) =
                copy_param_attr(element, "AXStringForTextMarkerRange", word_range.as_ptr())
            && let Some(word) = cf_to_string(word_str.as_ptr())
        {
            let trimmed = word.trim();
            if !trimmed.is_empty() {
                return Some(TextSample {
                    text: trimmed.to_owned(),
                    char_offset: Some(0),
                });
            }
        }
    }
    None
}

fn cf_number_i64(val: CFTypeRef) -> Option<i64> {
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFNumberGetTypeID() -> usize;
        fn CFNumberGetValue(number: CFTypeRef, the_type: i32, value_ptr: *mut c_void) -> u8;
    }
    const K_CF_NUMBER_SINT64_TYPE: i32 = 4;
    if val.is_null() {
        return None;
    }
    unsafe {
        if CFGetTypeID(val) != CFNumberGetTypeID() {
            return None;
        }
        let mut out: i64 = 0;
        if CFNumberGetValue(
            val,
            K_CF_NUMBER_SINT64_TYPE,
            (&raw mut out).cast::<c_void>(),
        ) != 0
        {
            Some(out)
        } else {
            None
        }
    }
}
