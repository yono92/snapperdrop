//! Exercise the OLE modal drag loop against a temporary Shell folder. No
//! input injection, clipboard replacement or activation of third-party apps.
use std::{cell::Cell, rc::Rc};
use windows::{
    core::{implement, BOOL, HRESULT},
    Win32::{
        Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, HWND, S_OK},
        System::{
            Com::IDataObject,
            Ole::{
                DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, RegisterDragDrop, RevokeDragDrop,
                DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
    },
};
use windows_sys::{
    core::w,
    Win32::{Foundation::POINT, UI::WindowsAndMessaging::*},
};

#[implement(IDropSource)]
struct Fixture {
    target: isize,
    copy: bool,
    entered: Rc<Cell<bool>>,
    expires: std::time::Instant,
}

impl IDropSource_Impl for Fixture_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, _: MODIFIERKEYS_FLAGS) -> HRESULT {
        let mut point = POINT::default();
        // SAFETY: never offer a drop unless the pointer is still on our window.
        let own = unsafe { GetCursorPos(&mut point) != 0 && WindowFromPoint(point) as isize == self.target };
        if escape.as_bool() || !own || std::time::Instant::now() > self.expires {
            return DRAGDROP_S_CANCEL;
        }
        match (self.entered.get(), self.copy) {
            (false, _) => S_OK,
            (true, false) => DRAGDROP_S_CANCEL,
            (true, true) => DRAGDROP_S_DROP,
        }
    }
    fn GiveFeedback(&self, effect: DROPEFFECT) -> HRESULT {
        self.entered.set(effect == DROPEFFECT_COPY);
        S_OK
    }
}

struct Receiver(HWND);
impl Drop for Receiver {
    fn drop(&mut self) {
        // SAFETY: revoke the fixture before destroying it on its owner thread.
        unsafe {
            let _ = RevokeDragDrop(self.0);
            DestroyWindow(self.0 .0);
        }
    }
}
pub(super) fn transfer(data: &IDataObject, target: &IDropTarget, copy: bool) {
    // SAFETY: one non-activating test surface for the duration of the synchronous
    // operation. No mouse motion or clicks are sent to Windows.
    unsafe {
        let mut p = POINT::default();
        assert_ne!(GetCursorPos(&mut p), 0);
        let window = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("STATIC"),
            w!("SnapperDrop file test"),
            WS_POPUP | WS_VISIBLE | 0x100, // SS_NOTIFY keeps the static surface hit-testable.
            p.x - 80,
            p.y - 40,
            160,
            80,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        assert!(!window.is_null());
        let own = Receiver(HWND(window));
        RegisterDragDrop(own.0, target).unwrap();
        let entered = Rc::new(Cell::new(false));
        let source: IDropSource = Fixture {
            target: window as isize,
            copy,
            entered: entered.clone(),
            expires: std::time::Instant::now() + std::time::Duration::from_secs(3),
        }
        .into();
        let mut effect = DROPEFFECT_NONE;
        let result = DoDragDrop(data, &source, DROPEFFECT_COPY, &mut effect);
        assert!(
            entered.get(),
            "The Shell folder must accept the file before drop or cancel"
        );
        assert_eq!(result, if copy { DRAGDROP_S_DROP } else { DRAGDROP_S_CANCEL });
        if copy {
            assert_eq!(effect, DROPEFFECT_COPY);
        }
    }
}
