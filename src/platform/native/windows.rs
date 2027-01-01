use crate::{app::core::Delivery as Transfer, domain::Outcome};
use drag::{DragItem, DragMode, DragResult, Image, Options};
use std::sync::mpsc;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};

// 디버그 카드는 기본 모니터에서만 연다. Iced의 논리 좌표로 작업 표시줄을 제외한다.
pub(crate) fn primary_work_size(screen: iced::Size) -> iced::Size {
    use windows::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{
            GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SPI_GETWORKAREA,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        },
    };
    let mut work = RECT::default();
    // SAFETY: SPI_GETWORKAREA에 쓰기 가능한 RECT를 전달하고 호출 중에만 빌린다.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::from_mut(&mut work).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
    };
    // SAFETY: 기본 화면의 폭을 읽으며 포인터 인자가 없다.
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    if result.is_err() || width <= 0 {
        return screen;
    }
    let scale = screen.width / width as f32;
    iced::Size::new(work.right as f32 * scale, work.bottom as f32 * scale)
}

// window::run 안에서만 호출한다. 핸들을 저장하거나 다른 스레드에 넘기지 않는다.
pub(super) fn start(window: &dyn iced::window::Window, transfer: Transfer) -> Outcome {
    let Ok((paths, preview)) = transfer.delivery() else {
        return Outcome::Failed;
    };
    // 창 작업이 뒤늦게 실행되면 이미 끝난 누름을 새 드래그로 바꾸지 않는다.
    // SAFETY: 창의 왼쪽 버튼 동작에서만 VK_LBUTTON의 현재 상태를 한 번 확인한다.
    if unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } >= 0 {
        return Outcome::Cancelled;
    }

    // Windows의 DoDragDrop은 동기식이다. 콜백이 없거나 시작에 실패해도 기다리지 않는다.
    let (send, recv) = mpsc::sync_channel(1);
    let result = drag::start_drag(
        &window,
        DragItem::Files(paths),
        Image::Raw(preview),
        move |result, _| {
            let _ = send.try_send(match result {
                DragResult::Dropped => Outcome::Dropped,
                DragResult::Cancel => Outcome::Cancelled,
            });
        },
        Options {
            mode: DragMode::Copy,
            ..Default::default()
        },
    );
    if result.is_err() {
        return Outcome::Failed;
    }
    recv.try_recv().unwrap_or(Outcome::Failed)
}

#[cfg(all(test, feature = "card-preview"))]
mod ole_test;

#[cfg(all(test, feature = "card-preview"))]
#[test]
#[ignore = "Windows Shell folder integration. Uses a generated MP4 in a private temp folder only."]
fn shell_folder_accepts_video_and_cancel_preserves_source() {
    use windows::{
        core::HSTRING,
        Win32::{
            Foundation::POINTL,
            System::{
                Com::IDataObject,
                Ole::{IDropTarget, OleInitialize, OleUninitialize, DROPEFFECT_COPY},
                SystemServices::{MK_CONTROL, MK_LBUTTON},
            },
            UI::Shell::{
                BHID_DataObject, BHID_SFUIObject, IShellItem, IShellItemArray, SHCreateItemFromParsingName,
                SHCreateShellItemArrayFromShellItem,
            },
        },
    };
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let movie = crate::storage::video::example(src.path());
    let transfer = Transfer::Video(movie.clone());
    let (paths, _) = transfer.delivery().unwrap();
    assert_eq!(paths.as_slice(), std::slice::from_ref(&movie.path));
    let expected = std::fs::read(&paths[0]).unwrap();
    let output = dst.path().join(paths[0].file_name().unwrap());
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: dropped after all Shell objects on the initializing test thread.
            unsafe {
                OleUninitialize();
            }
        }
    }
    // SAFETY: the only source and destination are the newly created test directories.
    // This uses the same Shell data format as drag::start_drag, without UI input.
    unsafe {
        OleInitialize(None).unwrap();
        let _guard = Apartment;
        let item: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(paths[0].as_os_str()), None).unwrap();
        let list: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item).unwrap();
        let data: IDataObject = list.BindToHandler(None, &BHID_DataObject).unwrap();
        let folder: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(dst.path().as_os_str()), None).unwrap();
        let target: IDropTarget = folder.BindToHandler(None, &BHID_SFUIObject).unwrap();
        if std::env::var("SNAPPERDROP_OLE_FIXTURE").as_deref() == Ok("run") {
            ole_test::transfer(&data, &target, false);
            assert!(!output.exists());
            ole_test::transfer(&data, &target, true);
            assert_eq!(std::fs::read(&output).unwrap(), expected);
            movie.verify().unwrap();
            eprintln!("OLE cancelled and copied one MP4 using DoDragDrop");
            return;
        }
        let pt = POINTL::default();
        let mut effect = DROPEFFECT_COPY;
        target
            .DragEnter(&data, MK_LBUTTON | MK_CONTROL, pt, &mut effect)
            .unwrap();
        target.DragLeave().unwrap();
        assert!(!output.exists());
        movie.verify().unwrap();
        effect = DROPEFFECT_COPY;
        target
            .DragEnter(&data, MK_LBUTTON | MK_CONTROL, pt, &mut effect)
            .unwrap();
        target.DragOver(MK_LBUTTON | MK_CONTROL, pt, &mut effect).unwrap();
        assert_eq!(effect, DROPEFFECT_COPY);
        target.Drop(&data, MK_CONTROL, pt, &mut effect).unwrap();
        assert_eq!(effect, DROPEFFECT_COPY);
    }
    assert_eq!(std::fs::read(output).unwrap(), expected);
    assert_eq!(dst.path().read_dir().unwrap().count(), 1);
    movie.verify().unwrap();
}
