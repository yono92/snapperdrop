//! Verify a non-editing Windows control before asking for any approved gesture.
//! Only request role and focus metadata. Never request Value, Name or text.
use super::RECT;
use windows::Win32::{
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    },
    UI::Accessibility::*,
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this guard is created only on successful COM initialization.
        unsafe {
            CoUninitialize();
        }
    }
}
pub(super) struct Inspector {
    client: IUIAutomation2,
    request: IUIAutomationCacheRequest,
    previous: Option<IUIAutomationElement>,
    generation: u64,
    _com: Apartment,
}
fn safe_role(role: UIA_CONTROLTYPE_ID) -> bool {
    [
        UIA_ListItemControlTypeId,
        UIA_ListControlTypeId,
        UIA_TreeItemControlTypeId,
        UIA_TreeControlTypeId,
        UIA_CheckBoxControlTypeId,
        UIA_RadioButtonControlTypeId,
        UIA_TabItemControlTypeId,
        UIA_ButtonControlTypeId,
        UIA_HyperlinkControlTypeId,
        UIA_MenuItemControlTypeId,
    ]
    .contains(&role)
}
impl Inspector {
    pub(super) fn new() -> Option<Self> {
        // SAFETY: all these COM objects stay on the recording worker and drop in order.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
            let guard = Apartment;
            let client: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            client.SetConnectionTimeout(100).ok()?;
            client.SetTransactionTimeout(50).ok()?;
            let request = client.CreateCacheRequest().ok()?;
            for id in [
                UIA_ControlTypePropertyId,
                UIA_IsPasswordPropertyId,
                UIA_HasKeyboardFocusPropertyId,
                UIA_ProcessIdPropertyId,
                UIA_BoundingRectanglePropertyId,
            ] {
                request.AddProperty(id).ok()?;
            }
            Some(Self {
                client,
                request,
                previous: None,
                generation: 0,
                _com: guard,
            })
        }
    }
    pub(super) fn id(&mut self, pid: u32, bounds: RECT) -> Option<u64> {
        // SAFETY: read the five cached properties in a single provider transaction.
        // Any failure, including a provider timeout, hides the badge immediately.
        unsafe {
            let el = self.client.GetFocusedElementBuildCache(&self.request).ok()?;
            if el.CachedProcessId().ok()? as u32 != pid
                || !el.CachedHasKeyboardFocus().ok()?.as_bool()
                || el.CachedIsPassword().ok()?.as_bool()
                || !safe_role(el.CachedControlType().ok()?)
            {
                return None;
            }
            let r = el.CachedBoundingRectangle().ok()?;
            if r.left < bounds.left
                || r.top < bounds.top
                || r.right > bounds.right
                || r.bottom > bounds.bottom
                || r.left >= r.right
                || r.top >= r.bottom
            {
                return None;
            }
            if !self
                .previous
                .as_ref()
                .is_some_and(|prior| self.client.CompareElements(prior, &el).is_ok_and(|b| b.as_bool()))
            {
                self.generation = self.generation.wrapping_add(1);
            }
            self.previous = Some(el);
            Some(self.generation | 1u64 << 63)
        }
    }
}

#[test]
fn excludes_editable_and_unknown_accessibility_roles() {
    for role in [
        UIA_EditControlTypeId,
        UIA_DocumentControlTypeId,
        UIA_CustomControlTypeId,
        UIA_PaneControlTypeId,
        UIA_ComboBoxControlTypeId,
    ] {
        assert!(!safe_role(role));
    }
    assert!(safe_role(UIA_ListItemControlTypeId));
    assert!(safe_role(UIA_ButtonControlTypeId));
}

#[test]
#[ignore = "Windows accessibility providers for three local test controls"]
fn native_button_and_editable_controls_gate_shortcut_pixels() {
    use super::{keys, Focus, Gesture, Overlay, VK_C, VK_CONTROL};
    use crate::storage::video::Options;
    use std::{ptr::null_mut, time::Duration};
    use windows::Win32::Foundation::HWND;
    use windows_sys::{core::w, Win32::UI::WindowsAndMessaging::*};

    // SAFETY: all handles refer to our own hidden controls. Query metadata on
    // a worker while the window thread services requests. No input is sent.
    unsafe {
        let parent = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!(""),
            WS_POPUP,
            0,
            0,
            420,
            180,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        assert!(!parent.is_null());
        let child = |class, style, y| {
            let control = CreateWindowExW(
                0,
                class,
                w!(""),
                WS_CHILD | WS_VISIBLE | style,
                0,
                y,
                300,
                40,
                parent,
                null_mut(),
                null_mut(),
                std::ptr::null(),
            );
            assert!(!control.is_null());
            control as isize
        };
        let controls = [
            child(w!("BUTTON"), 0, 0),
            child(w!("EDIT"), 0, 50),
            child(w!("EDIT"), ES_PASSWORD as u32, 100),
        ];
        let worker = std::thread::spawn(move || {
            let inspector = Inspector::new().unwrap();
            let options = Options {
                navigation: true,
                ..Default::default()
            };
            let mut overlay = Overlay::default();
            for (index, raw) in controls.into_iter().enumerate() {
                let el = inspector
                    .client
                    .ElementFromHandleBuildCache(HWND(raw as _), &inspector.request)
                    .unwrap();
                assert_eq!(el.CachedProcessId().unwrap() as u32, std::process::id());
                let password = el.CachedIsPassword().unwrap().as_bool();
                assert_eq!(password, index == 2);
                let role = el.CachedControlType().unwrap();
                assert_eq!(
                    role,
                    if index == 0 {
                        UIA_ButtonControlTypeId
                    } else {
                        UIA_EditControlTypeId
                    }
                );
                let eligible = !password && safe_role(role);
                let focus = eligible.then(|| {
                    let gesture = keys(|k| k == VK_CONTROL || k == VK_C);
                    assert_eq!(gesture, Some(Gesture::Copy));
                    Focus {
                        id: raw as u64,
                        gesture,
                    }
                });
                let mut frame = image::RgbaImage::from_pixel(420, 180, image::Rgba([255; 4]));
                overlay.draw(
                    &mut frame,
                    &options,
                    Duration::from_millis(100 * index as u64),
                    None,
                    focus,
                );
                let pixels = frame.pixels().filter(|p| p[0] < 200).count();
                eprintln!("Windows control {index}, password={password}, badge pixels={pixels}");
                assert_eq!(pixels > 0, index == 0);
            }
        });
        while !worker.is_finished() {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        DestroyWindow(parent);
        worker.join().unwrap();
    }
}
