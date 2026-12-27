use super::extract::{PlatformStatus, PointerState, ProbeOutcome, TextSample};
use std::ffi::c_void;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    SAFEARRAY,
};
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
    SafeArrayUnaccessData,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationValuePattern, TextPatternRangeEndpoint_End,
    TextPatternRangeEndpoint_Start, TextUnit_Line, TextUnit_Word, UIA_TextPatternId,
    UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_MENU, VK_RBUTTON, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowThreadProcessId, WindowFromPoint,
};

pub fn initial_status() -> PlatformStatus {
    PlatformStatus {
        supported: true,
        ready: true,
        needs_permission: false,
        summary:
            "Windows UI Automation ready — works across browsers, editors, PDF viewers, and Office."
                .into(),
    }
}

pub fn request_permission() -> bool {
    true
}

pub struct Backend {
    com_initialized: bool,
    uia: Option<IUIAutomation>,
    own_pid: u32,
}

impl Backend {
    pub fn new() -> Self {
        let com_initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let uia = unsafe {
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| {
                    CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                })
                .ok()
        };
        Self {
            com_initialized,
            uia,
            own_pid: std::process::id(),
        }
    }

    pub fn supported(&self) -> bool {
        self.uia.is_some()
    }

    pub fn physical_screen_width(&self) -> Option<f32> {
        None
    }

    pub fn poll_pointer(&mut self) -> Option<PointerState> {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) }.ok()?;
        let down = |vk: i32| (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0;
        Some(PointerState {
            x: pt.x,
            y: pt.y,
            ctrl: down(i32::from(VK_CONTROL.0)),
            alt: down(i32::from(VK_MENU.0)),
            shift: down(i32::from(VK_SHIFT.0)),
            button_down: down(i32::from(VK_LBUTTON.0)) || down(i32::from(VK_RBUTTON.0)),
        })
    }

    pub fn probe(&mut self, x: i32, y: i32) -> ProbeOutcome {
        let pt = POINT { x, y };
        let hwnd = unsafe { WindowFromPoint(pt) };
        if !hwnd.0.is_null() {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            if pid == self.own_pid {
                return ProbeOutcome::OwnWindow;
            }
        }
        let Some(uia) = self.uia.as_ref() else {
            return ProbeOutcome::Empty;
        };
        let Ok(element) = (unsafe { uia.ElementFromPoint(pt) }) else {
            return ProbeOutcome::Empty;
        };
        if let Ok(pid) = unsafe { element.CurrentProcessId() }
            && pid as u32 == self.own_pid
        {
            return ProbeOutcome::OwnWindow;
        }

        // 1. Check TextPattern on the element (and up to 2 ancestors if hit landed on an inline child).
        if let Some(sample) = extract_from_text_pattern(&element, pt) {
            return ProbeOutcome::Text(sample);
        }
        if let Ok(walker) = unsafe { uia.ControlViewWalker() } {
            let mut current = element.clone();
            for _ in 0..2 {
                let Ok(parent) = (unsafe { walker.GetParentElement(&current) }) else {
                    break;
                };
                if let Some(sample) = extract_from_text_pattern(&parent, pt) {
                    return ProbeOutcome::Text(sample);
                }
                current = parent;
            }
        }

        // 2. Fallback to short ValuePattern or Name on compact controls (buttons, tabs, links).
        if let Ok(rect) = unsafe { element.CurrentBoundingRectangle() } {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 0 && h > 0 && w <= 480 && h <= 72 {
                if let Ok(val_pat) = unsafe {
                    element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                } && let Ok(val) = unsafe { val_pat.CurrentValue() }
                {
                    let text = val.to_string();
                    let trimmed = text.trim();
                    if !trimmed.is_empty() && trimmed.chars().count() <= 40 {
                        return ProbeOutcome::Text(TextSample {
                            text: trimmed.to_owned(),
                            char_offset: None,
                        });
                    }
                }
                if let Ok(name) = unsafe { element.CurrentName() } {
                    let text = name.to_string();
                    let trimmed = text.trim();
                    if !trimmed.is_empty() && trimmed.chars().count() <= 40 {
                        return ProbeOutcome::Text(TextSample {
                            text: trimmed.to_owned(),
                            char_offset: None,
                        });
                    }
                }
            }
        }

        ProbeOutcome::Empty
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.uia = None;
        if self.com_initialized {
            unsafe { CoUninitialize() };
        }
    }
}

fn range_near_point(range: &IUIAutomationTextRange, pt: POINT) -> bool {
    let Ok(sa) = (unsafe { range.GetBoundingRectangles() }) else {
        return true;
    };
    if sa.is_null() {
        return true;
    }
    let result = inspect_rect_safearray(sa, pt);
    unsafe {
        let _ = SafeArrayDestroy(sa);
    }
    result
}

fn inspect_rect_safearray(sa: *const SAFEARRAY, pt: POINT) -> bool {
    let Ok(lb) = (unsafe { SafeArrayGetLBound(sa, 1) }) else {
        return true;
    };
    let Ok(ub) = (unsafe { SafeArrayGetUBound(sa, 1) }) else {
        return true;
    };
    let count = (ub - lb + 1).max(0) as usize;
    if count < 4 {
        return true;
    }
    let mut data: *mut c_void = std::ptr::null_mut();
    if unsafe { SafeArrayAccessData(sa, &mut data) }.is_err() || data.is_null() {
        return true;
    }
    let coords = unsafe { std::slice::from_raw_parts(data.cast::<f64>(), count) };
    let px = f64::from(pt.x);
    let py = f64::from(pt.y);
    let mut near = false;
    for rect in coords.chunks_exact(4) {
        let (left, top, width, height) = (rect[0], rect[1], rect[2], rect[3]);
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        if px >= left - 24.0
            && px <= left + width + 24.0
            && py >= top - 16.0
            && py <= top + height + 16.0
        {
            near = true;
            break;
        }
    }
    unsafe {
        let _ = SafeArrayUnaccessData(sa);
    }
    near
}

fn extract_from_text_pattern(element: &IUIAutomationElement, pt: POINT) -> Option<TextSample> {
    let pattern: IUIAutomationTextPattern =
        unsafe { element.GetCurrentPatternAs(UIA_TextPatternId) }.ok()?;
    let range = unsafe { pattern.RangeFromPoint(pt) }.ok()?;

    // Verify the word range is actually close to the cursor (prevents triggering on blank margins).
    if let Ok(word_check) = unsafe { range.Clone() }
        && unsafe { word_check.ExpandToEnclosingUnit(TextUnit_Word) }.is_ok()
        && !range_near_point(&word_check, pt)
    {
        return None;
    }

    // Prefer full line + exact char offset so CJK dictionary segmentation works seamlessly.
    if let Ok(line_range) = unsafe { range.Clone() }
        && unsafe { line_range.ExpandToEnclosingUnit(TextUnit_Line) }.is_ok()
        && let Ok(line_bstr) = unsafe { line_range.GetText(512) }
    {
        let line = line_bstr.to_string();
        if !line.trim().is_empty()
            && let Ok(prefix_range) = unsafe { line_range.Clone() }
            && unsafe {
                prefix_range.MoveEndpointByRange(
                    TextPatternRangeEndpoint_End,
                    &range,
                    TextPatternRangeEndpoint_Start,
                )
            }
            .is_ok()
            && let Ok(prefix_bstr) = unsafe { prefix_range.GetText(512) }
        {
            let offset = prefix_bstr.to_string().chars().count();
            return Some(TextSample {
                text: line,
                char_offset: Some(offset),
            });
        }
    }

    // Fallback: expand directly to UIA's enclosing word unit.
    let word_range = unsafe { range.Clone() }.ok()?;
    unsafe { word_range.ExpandToEnclosingUnit(TextUnit_Word) }.ok()?;
    let word = unsafe { word_range.GetText(128) }.ok()?.to_string();
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(TextSample {
        text: trimmed.to_owned(),
        char_offset: Some(0),
    })
}
