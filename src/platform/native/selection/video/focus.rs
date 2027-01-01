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
