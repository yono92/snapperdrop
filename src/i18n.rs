//! Each label requires both translations at compile time.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Korean,
}

macro_rules! messages {
    ($test:ident; $($name:ident, $ko:literal, $en:literal;)*) => {
        impl Language {
            $(pub fn $name(self) -> &'static str {
                match self { Self::Korean => $ko, Self::English => $en }
            })*
        }
        #[cfg(test)]
        #[test]
        fn $test() {
            $(assert!(!Language::Korean.$name().trim().is_empty());
            let en = Language::English.$name();
            assert!(!en.trim().is_empty() && !en.chars().any(|c| ('가'..='힣').contains(&c)), "{en}");)*
        }
    };
}

#[cfg(target_os = "linux")]
messages! {
    reader_hints_are_complete;
    edit_keys, "방향키로 이동하고 Enter로 두 점을 지정합니다. Shift를 누르면 10칸씩 이동합니다.", "Move with the arrow keys and press Enter at each point. Hold Shift to move ten steps.";
    trim_keys, "좌우로 0.1초씩 조절합니다. Shift를 누르면 1초씩 조절합니다.", "Left and right adjust by 0.1 seconds. Hold Shift for one second.";
}

messages! {
    both_catalogs_are_complete;
    ai_title, "AI 연동 (MCP)", "AI integration (MCP)";
    ai_enable, "이 PC에서 MCP 요청 받기", "Allow local MCP requests";
    ai_recent, "최근 캡처 요청 허용", "Allow recent capture requests";
    ai_groups, "최근 묶음 요청 허용", "Allow group requests";
    ai_privacy, "이미지를 보낼 때마다 확인합니다.\nAI 앱이 이미지를 외부로 전송할 수 있습니다.", "Review each image before sharing. Your AI app may send it to an external service.";
    ai_config, "연결 설정 복사", "Copy client configuration";
    ai_config_help, "복사한 항목을 AI 앱의 MCP 설정에 추가하세요. 요청을 받을 때 SnapperDrop이 실행 중이어야 합니다.", "Add the copied entry to the client’s MCP settings. Keep SnapperDrop running for requests.";
    ai_copied, "설정을 복사했습니다.", "Configuration copied.";
    ai_save_failed, "저장할 수 없어 설정을 유지했습니다.", "Could not save. Settings are unchanged.";
    ai_bind, "연결을 열지 못했습니다. 연동을 껐다가 다시 켜세요.", "Could not listen. Turn MCP off and on again.";
    ai_request, "로컬 MCP 요청", "Local MCP request";
    ai_check, "직접 요청한 경우에만 진행하세요. 연결한 AI 앱이 이미지를 외부로 전송할 수 있습니다.", "Continue only if you requested this. Your AI app may send these images to an external service.";
    ai_choose, "촬영 후 전송할 이미지를 확인합니다. 최근 목록에는 저장하지 않습니다.", "Review the capture before sending. It won’t be saved in Recent.";
    ai_start, "캡처 시작", "Start capture";
    ai_preparing, "미리보기 준비 중…", "Preparing preview…";
    ai_share, "이번만 전송", "Share once";
    ai_failed, "이미지를 준비하지 못했습니다.", "Could not prepare images.";
    ai_expired, "MCP 요청이 종료되었습니다.", "MCP request ended.";
    ai_latest, "최근 묶음의 마지막 이미지", "Last image in the newest group";
    ai_group, "최근 묶음 전체", "Newest capture group";
    tools, "캡처 도구", "Capture tools";
    pin_latest, "마지막 사진 고정", "Pin last image";
    unpin, "고정 해제", "Unpin";
    extract_text, "마지막 사진의 글자 복사", "Copy text from last image";
    reading_text, "기기에서 글자를 읽는 중…", "Reading text locally…";
    text_copied, "인식한 글자를 클립보드에 복사했습니다.", "Recognized text copied.";
    ocr_missing, "Tesseract와 한국어 또는 영어 데이터가 필요합니다.", "Install Tesseract with English or Korean data.";
    ocr_empty, "읽을 수 있는 글자가 없습니다.", "No text found.";
    scroll_join, "겹치는 사진 이어 붙이기", "Stitch overlapping images";
    series_failed, "영역 크기나 사진 간 겹침을 확인하세요.", "Check area size or overlap.";
}

#[cfg(any(windows, target_os = "linux"))]
messages! {
    timed_labels;
    scroll_capture, "스크롤 캡처 · 6초", "Scrolling capture · 6 s";
    record_gif, "GIF 녹화 · 5초", "Record GIF · 5 s";
    series_help, "드래그한 영역만 기록합니다. 스크롤 캡처는 아래로 천천히 내리세요. Esc로 취소합니다. GIF는 보관 폴더에 저장됩니다.", "Drag a region. For scrolling, scroll down slowly. Esc cancels. GIFs go to the captures folder.";
    gif_saved, "보관 폴더에 GIF를 저장했습니다.", "GIF saved in the captures folder.";
}

messages! {
    shared_labels;
    video_clicks, "클릭 파동", "Click ripples";
    video_fx, "포인터와 키 표시", "Pointer and keys";
    video_cursor, "커서 강조", "Highlight cursor";
    video_pointer, "기본 커서 포함", "Include system pointer";
    video_fx_note, "효과는 영상에 남습니다. 오른쪽 클릭은 주황색, 더블클릭은 두 겹으로 보입니다.", "Effects stay in the recording. Orange marks right clicks. Two rings mark a double click.";
    video_fx_portal, "Wayland에서는 포털이 제공하는 커서만 표시할 수 있습니다.", "Wayland supports the portal pointer only.";
    video_fx_size, "크기", "Size";
    video_fx_color, "강조색", "Accent";
    video_fx_opacity, "불투명도", "Opacity";
    video_fx_duration, "지속 시간", "Duration";
    video_fx_position, "키 위치", "Key position";
    video_fx_small, "작게", "Small";
    video_fx_medium, "보통", "Medium";
    video_fx_large, "크게", "Large";
    video_fx_left, "왼쪽", "Left";
    video_fx_center, "가운데", "Center";
    video_fx_right, "오른쪽", "Right";
    video_fx_gold, "노랑", "Gold";
    video_fx_mint, "민트", "Mint";
    video_fx_pink, "분홍", "Pink";
    video_navigation, "단축키 표시", "Show shortcuts";
    video_navigation_help, "지원하는 목록·트리 등에서 복사·붙여넣기·실행 취소, Enter, Esc, Tab, 방향키 등을 표시합니다. 일반 문자와 입력란은 제외합니다.", "Shows copy, paste, undo, Enter, Esc, Tab and arrows in supported lists and similar controls. Excludes text fields and typed characters.";
    video_fx_mac, "키 표시에는 손쉬운 사용 및 입력 모니터링 권한이 필요합니다.", "Key badges require Accessibility and Input Monitoring permissions.";
    keep_on, "원본 자동 보관 끄기", "Stop saving originals";
    keep_off, "앞으로 찍는 원본 자동 보관 켜기", "Keep future originals";
    keep_warning, "켜면 편집 전 PNG가 암호화 없이 남습니다. 기록을 지워도 보관 파일은 직접 삭제해야 합니다.", "When enabled, unedited PNGs stay on disk unencrypted. Clearing Recent does not delete them.";
    archive_failed, "캡처 완료 · 원본 보관 실패", "Captured · archive failed";
    open_folder, "보관 폴더 열기", "Open captures folder";
    startup, "SnapperDrop을 시작할 수 없습니다. 실행 환경과 인자를 확인하세요.", "SnapperDrop could not start. Check the environment and arguments.";
    capture_start, "캡처를 시작하지 못했습니다. 다시 시도하세요.", "Could not start capture. Try again.";
    expired, "이미지의 보관 시간이 지났습니다.", "This image has expired.";
    applying, "편집 내용을 적용하고 있습니다.", "Applying edits…";
    removed, "선택한 이미지를 목록에서 뺐습니다.", "Image removed.";
    copied, "클립보드에 복사했습니다.", "Copied to clipboard.";
    edited, "편집한 이미지를 복사하거나 드래그하세요.", "Copy or drag the edited image.";
    display_changed, "화면 설정이 바뀌었습니다. 다시 캡처하세요.", "Display changed. Capture again.";
    window_failed, "캡처할 창을 다시 선택하세요.", "Select the window again.";
    invalid_area, "캡처할 범위를 다시 선택하세요.", "Select the area again.";
    copy_failed, "복사하지 못했습니다. 다시 시도하세요.", "Copy failed. Try again.";
    cancelled, "캡처를 취소했습니다.", "Capture cancelled.";
    storage_failed, "이미지를 저장하지 못했습니다.", "Could not save the image.";
    capture_failed, "캡처하지 못했습니다. 다시 시도하세요.", "Capture failed. Try again.";
    change_failed, "변경 내용을 적용하지 못했습니다. 다시 시도하세요.", "Could not apply changes. Try again.";
    too_large, "이미지가 너무 큽니다. 다른 배치를 선택하세요.", "Image too large. Try another layout.";
    edit_expired, "편집 중인 이미지의 보관 시간이 지났습니다.", "This image expired during editing.";
    add_mark, "가릴 부분을 선택하거나 화살표를 그리세요.", "Add a mask or an arrow first.";
    edit_failed, "편집 내용을 적용하지 못했습니다. 다시 시도하세요.", "Could not apply edits. Try again.";
    keyboard_hint, "방향키로 이동하고 Enter를 눌러 위치를 정하세요.", "Move with arrow keys. Press Enter to set a point.";
    mask_hint, "가릴 부분을 드래그하세요.", "Drag across the area to hide.";
    arrow_hint, "화살표를 그릴 방향으로 드래그하세요.", "Drag to draw an arrow.";
    mark_limit, "가리기와 화살표는 합쳐서 32개까지 추가할 수 있습니다.", "You can add up to 32 masks and arrows in total.";
    endpoint, "끝점을 선택하세요. Esc를 누르면 취소됩니다.", "Choose an endpoint or press Esc to cancel.";
    restore_hint, "편집한 뒤에도 원본으로 되돌릴 수 있습니다.", "You can restore the original after editing.";
    layout_warning, "이미지나 방향을 바꾸면 그린 내용이 지워집니다.", "Switching image or layout clears your marks.";
    load_failed, "이미지를 불러오지 못했습니다.", "Could not load images.";
    preview_failed, "미리보기를 불러오지 못했습니다.", "Could not load preview.";
    empty, "최근 10분 동안 캡처한 이미지가 없습니다.", "No captures in the last 10 minutes.";
    restored, "원본으로 되돌렸습니다.", "Original restored.";
    restore_failed, "원본을 불러오지 못했습니다.", "Could not load the original.";
    selected_expired, "선택한 이미지의 보관 시간이 지났습니다.", "Selected image expired.";
    forgot, "최근 캡처에서 삭제했습니다.", "Removed from recent captures.";
    tray_failed, "트레이 아이콘을 사용할 수 없습니다.", "Tray icon unavailable.";
    drag_hint, "원하는 위치에서 마우스 버튼을 놓으세요.", "Release the mouse to drop.";
    drag_failed, "드래그를 시작하지 못했습니다. 다시 시도하세요.", "Could not start drag. Try again.";
    dropped, "파일이 추가됐는지 확인하세요.", "Check that the files arrived.";
    drop_cancelled, "드래그를 취소했습니다.", "Drag cancelled.";
    drop_failed, "드래그에 실패했습니다. 다시 시도하세요.", "Drag failed. Try again.";
    expired_removed, "보관 시간이 지난 항목을 목록에서 지웠습니다.", "Expired captures removed.";
    unreachable, "창을 닫으려면 먼저 최근 캡처 단축키를 설정하세요.", "Set a Recent shortcut before closing this window.";
    close, "닫기 · Esc", "Close · Esc";
    fixtures, "드래그 시험", "Drag test";
    recent_hint, "최근 캡처 · R", "Recent captures · R";
    more, "더보기", "More";
    cancel_edit, "편집 취소", "Cancel edit";
    edit_point, "위치 지정", "Set point";
    back, "뒤로", "Back";
    copy, "복사", "Copy";
    remove, "빼기", "Remove";
    restore, "원본으로 되돌리기", "Restore original";
    edit, "편집", "Edit";
    combine, "편집 및 합치기", "Edit & join";
    add_capture, "캡처 추가", "Add capture";
    full, "5장 가득 참", "5 of 5";
    video_limit, "8 MiB 초과 · 프레임을 선택하거나 구간을 줄여 다시 요청하세요.", "Over 8 MiB. Choose frames or retry with a shorter range.";
    video_allow, "선택한 영상 공유 허용", "Allow selected video sharing";
    video_scope, "MP4는 선택 구간 전체를 보냅니다. 프레임은 무음 이미지 최대 5장입니다. AI 앱이 외부로 전송할 수 있습니다.", "MP4 shares the full selected range. Frames share up to 5 silent images. The AI app may send them off device.";
    video_sound, "MP4 소리 포함", "Include MP4 audio";
    video_verify, "요청한 내용이 맞는지 확인하세요. MP4는 재생하여 구간 전체를 확인한 뒤 공유하세요.", "Check that you requested this. Play the whole clip before sharing an MP4.";
    video_review, "영상 공유 확인", "Review video";
    video_clip, "MP4 확인", "Review MP4";
    video_frames, "프레임 확인", "Review frames";
    video_encoder, "FFmpeg와 선택한 코덱을 확인하세요. 가속 실패 시 소프트웨어를 선택하세요.", "Check FFmpeg and the selected codec. If acceleration fails, choose Software.";
    v_auto, "자동", "Auto";
    v_cpu, "소프트웨어", "Software";
    v_gpu, "하드웨어", "Hardware";
    v_mp4, "MP4 저장", "Save MP4";
    v_webm, "WebM 저장", "Save WebM";
    v_auto_hint, "자동은 가속 시험 실패 시 소프트웨어로 시작합니다.", "Auto falls back to software if the hardware check fails.";
    v_mac_audio, "창을 선택해도 같은 앱의 다른 창 소리가 포함될 수 있습니다. 영역과 화면은 다른 앱 소리도 포함합니다.", "Window audio may include other windows of the same app. Region and display audio can include other apps.";
    video_range, "구간을 확인하세요. GIF는 최대 30초입니다.", "Check the range. GIFs can be up to 30 s.";
    video_storage, "저장 위치와 여유 공간을 확인하세요.", "Check the save folder and available space.";
    video_audio_error, "오디오 장치와 권한을 확인하세요.", "Check audio devices and permissions.";
    video_missing, "파일을 읽을 수 없습니다. 보관 폴더를 확인하세요.", "File unavailable. Check the captures folder.";
    video_saved, "저장 완료 · 미리보기를 끌어 놓으세요.", "Saved · Drag the preview to attach it.";
    video_start, "녹화 시작", "Start recording";
    video_stop, "정지 및 저장", "Stop and save";
    video_pause, "일시정지", "Pause";
    video_resume, "재개", "Resume";
    video_live, "녹화 중", "Recording";
    video_paused, "일시정지됨", "Paused";
    video_saving, "파일 저장 중…", "Saving file…";
    video_ready, "대상 선택 완료", "Selection ready";
    video_cancel, "녹화를 마칠까요?", "Finish recording?";
    video_back, "돌아가기", "Go back";
    video_audio, "시스템 소리", "System audio";
    video_mic, "마이크", "Microphone";
    video_mute, "소리 끔", "Muted";
    video_source, "시스템 소리에 다른 앱의 소리도 포함됩니다.", "System audio includes other apps.";
    video_hidden, "녹화 중 카드를 숨깁니다. 앱을 다시 열면 일시정지 후 제어할 수 있습니다.", "Controls hide during recording. Reopen SnapperDrop to pause and show them.";
    video_file, "정지하면 Captures 폴더에 저장됩니다. 최근 기록을 지워도 파일은 남습니다.", "Saves in Captures. Clearing recent history keeps the file.";
    video_recent, "최근 영상", "Recent video";
    video_original, "원본 보기", "Original";
    video_play, "재생", "Play";
    help_title, "도움말 및 관리", "Help and maintenance";
    welcome, "SnapperDrop 시작하기", "Get started with SnapperDrop";
    quick_guide, "사용법과 권한", "Guide and permissions";
    first_photo, "첫 캡처 시작", "Take a screenshot";
    skip_guide, "건너뛰기", "Skip for now";
    guide_copy, "화면을 선택한 뒤 미리보기를 폴더나 첨부 칸에 끌어 놓으세요. 녹화와 내보내기 결과는 Captures에 남습니다.", "Select what to capture, then drag the preview to a folder or attachment field. Recordings and exports stay in Captures.";
    guide_win, "단축키 충돌은 설정에서 변경하세요. 마이크가 거부되면 Windows 개인정보 설정에서 데스크톱 앱 권한을 확인하고 다시 시도하세요.", "Change conflicting shortcuts in Settings. If the mic is blocked, check desktop app access in Windows privacy settings and retry.";
    guide_mac, "개인정보 보호 및 보안에서 화면 기록, 마이크, 키 효과에 필요한 손쉬운 사용과 입력 모니터링을 확인한 뒤 다시 시도하세요.", "Check Screen Recording and Microphone in Privacy & Security. Shortcut effects also use Accessibility and Input Monitoring. Retry when ready.";
    guide_linux, "Wayland는 포털에서 공유할 대상을 승인하세요. X11 키 표시를 쓰려면 AT-SPI가 필요합니다. 거부하면 설정을 확인하고 다시 시도하세요.", "On Wayland, approve the target in the desktop portal. X11 shortcut badges need AT-SPI. If denied, review settings and retry.";
    guide_keys, "Tab으로 이동하고 Enter로 선택합니다. F1은 도움말을 엽니다.", "Use Tab to navigate and Enter to select. F1 opens help.";
    package_updates, "Store와 DEB는 설치한 경로에서 업데이트하세요. AppImage는 새 파일로 교체하세요.", "Update Store and DEB installations through their original source. Replace AppImage files manually.";
    whats_new, "업데이트 내역", "What's new";
    release_summary, "화면 녹화, 구간 저장, WebM 내보내기, 하드웨어 인코더 검사, 임시 파일 정리와 진단 보고서가 추가되었습니다.", "Record your screen, trim clips and export WebM. Check hardware encoders, review temporary files and save a local diagnostic report.";
    local_version, "개발 또는 시험 빌드", "Development or test build";
    all_changes, "GitHub 릴리스 보기", "All releases on GitHub";
    diag_title, "진단 보고서", "Diagnostic report";
    diag_help, "최근 동작의 결과 코드만 포함합니다. 파일 경로, 입력 내용, 화면과 소리는 제외합니다. 저장해도 전송되지 않습니다.", "Only recent result codes and app details are included. No paths, input, screen or audio. Saving does not send the report.";
    diag_save, "검토한 보고서 저장", "Save reviewed report";
    diag_saved, "진단 폴더에 JSON을 저장했습니다.", "Saved JSON in the diagnostics folder.";
    diag_open, "진단 폴더 열기", "Open diagnostics folder";
    issue_bug, "GitHub 오류 신고", "Report a bug on GitHub";
    issue_idea, "GitHub 기능 제안", "Request a feature on GitHub";
    disk_title, "저장 공간", "Storage";
    disk_saved, "보관 폴더의 미디어", "Media in Captures";
    disk_protected, "보호 중인 임시 PNG", "Protected temporary PNGs";
    disk_free, "저장 가능한 공간", "Available space";
    disk_cleanable, "정리 가능한 임시 PNG", "Eligible temporary PNGs";
    disk_confirm, "만료된 PNG 정리", "Remove expired PNGs";
    disk_intro, "확인한 만료 파일만 삭제합니다. 전달 후 15분 이내의 PNG, 사용 중인 파일, 저장한 캡처와 영상은 유지됩니다.", "Remove only the expired files shown here. Dropped PNGs stay protected for at least 15 minutes. Active files, saved photos and videos are kept.";
    disk_partial, "일부 항목을 확인하지 못했습니다.", "Some items could not be checked.";
    disk_freed, "삭제한 용량", "Removed";
    disk_skipped, "건너뜀", "Skipped";
    disk_refresh, "다시 확인", "Refresh";
    disk_busy, "확인 중…", "Checking…";
    support_error, "작업을 완료하지 못했습니다. 파일 또는 권한을 확인하세요.", "Could not complete this action. Check file access and permissions.";
    bad_preferences, "설정을 읽을 수 없어 원본을 유지합니다. 복구 후 다시 시작하세요.", "Settings could not be read. The original is preserved. Restore it and restart.";
    support_on, "선택됨", "Selected";
    support_off, "선택 안 됨", "Unselected";
    support_button, "버튼", "Button";
    video_gif_hint, "GIF · 무음, 최대 30초, 1280 × 720 이내", "GIF · Silent, up to 30 s, within 1280 × 720";
    video_quality, "화질", "Quality";
    video_small, "용량 절약", "Smaller";
    video_normal, "표준", "Standard";
    video_best, "고화질", "High";
    video_display, "전체 화면", "Display";
    video_seek, "탐색", "Seek";
    video_from, "시작", "From";
    video_to, "끝", "To";
    video_short, "녹화 중단 · 저장 가능한 구간만 보관했습니다.", "Interrupted · Only playable footage was saved.";
    video_drop, "일부 프레임이 누락되었습니다.", "Some frames were missed.";
    video_audio_late, "소리가 늦거나 일부 빠졌을 수 있습니다. 공유 전에 재생해 보세요.", "Audio may be late or incomplete. Play the clip before sharing.";
    video, "화면 녹화", "Record screen";
    video_key, "녹화 선택 / 정지", "Record / Stop";
    video_pause_key, "일시정지 / 재개", "Pause / Resume";
    video_key_failed, "단축키 저장 실패. 이전 값을 복원합니다.", "Could not save. Restoring the old shortcut.";
    capture, "새 캡처", "New capture";
    select_screen, "캡처할 화면을 선택하세요.", "Choose what to capture.";
    area, "영역", "Area";
    window, "창", "Window";
    check_keys, "사용할 수 없는 단축키가 있습니다. 설정에서 확인하세요.", "Shortcut unavailable. Check Settings.";
    settings, "설정", "Settings";
    forget, "기록 삭제", "Remove";
    horizontal, "가로", "Across";
    vertical, "세로", "Down";
    edit_image, "이미지 편집", "Edit image";
    mask, "가리기", "Mask";
    arrow, "화살표", "Arrow";
    undo, "실행 취소", "Undo";
    redo, "다시 실행", "Redo";
    apply, "편집 적용", "Apply edits";
    join_h, "가로로 합치기", "Join horizontally";
    join_v, "세로로 합치기", "Join vertically";
    restore_title, "원본으로 되돌릴까요?", "Restore original?";
    restore_body, "편집 내용이 사라지고 가렸던 부분이 다시 보입니다. 이후에는 원본을 복사하거나 드래그할 수 있습니다.", "Edits will be lost and hidden areas will be visible again. Copy and drag will use the original.";
    delete_edited, "원본과 편집한 이미지를 모두 지웁니다. 따로 저장한 파일은 그대로 남습니다.", "Remove the original and edited image. Saved files are unaffected.";
    delete_bundle, "이 묶음의 이미지를 모두 지웁니다. 따로 저장한 파일은 그대로 남습니다.", "Remove every image in this group. Saved files are unaffected.";
    delete_one, "이 이미지를 목록에서 지웁니다. 따로 저장한 파일은 그대로 남습니다.", "Remove this image from the list. Saved files are unaffected.";
    delete_title, "최근 캡처에서 삭제할까요?", "Remove from recent captures?";
    delete, "삭제", "Remove";
    cancel, "취소", "Cancel";
    resident, "×를 누르면 창만 닫히고 앱은 계속 실행됩니다.", "Closing the card keeps SnapperDrop running.";
    quit_app, "SnapperDrop 종료", "Quit SnapperDrop";
}

#[cfg(unix)]
messages! {
    desktop_capture_labels;
    video_screen, "전체 화면", "Screen";
}

#[cfg(target_os = "macos")]
messages! {
    mac_permission_labels;
    main_screen, "주 모니터 전체 캡처", "Capture entire main display";
    denied, "시스템 설정에서 화면 기록을 허용한 뒤 다시 시도하세요.", "Allow Screen Recording in System Settings and retry.";
    unavailable, "시스템 캡처 도구를 열 수 없습니다.", "Could not open the system capture tool.";
}

#[cfg(not(target_os = "macos"))]
messages! {
    capture_permission_labels;
    unavailable, "이 캡처 방식은 현재 사용할 수 없습니다.", "Capture mode unavailable.";
    denied, "캡처가 허용되지 않았습니다.", "Capture permission denied.";
}

#[cfg(target_os = "linux")]
messages! {
    wayland_labels;
    system_picker, "시스템 선택기 · 전체 화면 포함 가능", "System picker · may capture all screens";
    portal_area, "포털에서 이 캡처 방식을 지원하지 않습니다.", "The portal does not support this capture mode.";
    desktop_screen, "전체 화면 캡처 (모든 모니터)", "Capture entire desktop (all displays)";
    choose_monitor, "전체 화면 · 모니터 클릭", "Full screen · Click a monitor";
    portal_copy, "복사 실패. wl-clipboard 설치를 확인하세요.", "Copy failed. Check that wl-clipboard is installed.";
}

messages! {
    update_catalogs_are_complete;
    auto_check, "매일 자동 확인", "Check daily";
    check_update, "업데이트 확인", "Check for updates";
    checking, "확인 중…", "Checking…";
    update_source, "GitHub에서 새 버전을 확인합니다.", "Check for new releases on GitHub.";
    up_to_date, "최신 버전입니다.", "You’re up to date.";
    update_badge, "새 버전", "Update available";
    update_unavailable, "업데이트를 확인하지 못했습니다.", "Couldn’t check for updates.";
    download, "업데이트 받기", "Download update";
    downloading, "다운로드 및 검증 중…", "Downloading and verifying…";
    install_update, "설치 후 재시작", "Install and restart";
    restart_warning, "최근 목록이 비워집니다. 필요한 캡처를 먼저 저장하세요.", "Save captures first. Restarting clears recent items.";
    update_failed, "업데이트 실패. 연결과 폴더 쓰기 권한을 확인하세요.", "Update failed. Check connection and write access.";
    update_restored, "업데이트에 실패해 이전 버전으로 돌아왔습니다.", "Update failed. The previous version was restored.";
}

#[cfg(windows)]
messages! {
    windows_catalogs_are_complete;
    windows_integration, "Windows 통합", "Windows integration";
    print_capture, "Print Screen으로 새 캡처", "Use Print Screen to capture";
    while_running, "앱 실행 중에만 작동합니다. 기존 키", "While the app is running. Current key";
    print_ok, "등록됨. 다른 앱에서 Print Screen을 눌러 확인하세요.", "Registered. Try Print Screen in another app.";
    print_conflict, "Print Screen을 등록하지 못했습니다. 다른 캡처 앱과 키보드 설정을 확인하세요.", "Couldn’t register Print Screen. Check keyboard settings and other capture apps.";
    print_tip, "Windows 캡처 도구가 열리면 키보드 설정에서 Print Screen으로 화면 캡처를 여는 옵션을 끄고 다시 시도하세요.", "If Snipping Tool opens, turn off screen capture with Print Screen in Windows keyboard settings and retry.";
    print_release_failed, "해제하지 못해 키가 계속 등록되어 있습니다.", "Couldn’t release the key. It remains registered.";
    print_saved_error, "저장하지 못했습니다. 이전 설정으로 복구를 시도했습니다.", "Couldn’t save. Tried to restore the previous setting.";
    print_unavailable, "키를 변경할 수 없습니다. 앱을 다시 실행하세요.", "Can’t change the key. Restart the app.";
    active_now, "현재 등록됨", "Registered now";
    inactive_now, "현재 미등록", "Not registered now";
    on_restart, "재시작 시 등록 시도", "Will retry on restart";
    off_restart, "재시작 시 꺼짐", "Off on restart";
    turn_on, "켜기", "Turn on";
    turn_off, "끄기", "Turn off";
    retry_hotkey, "다시 시도", "Retry";
    keyboard_settings, "Windows 키보드 설정 열기", "Open Windows keyboard settings";
    keyboard_path, "설정 → 접근성 → 키보드", "Settings → Accessibility → Keyboard";
    login_title, "Windows 로그인 시 실행", "Start at sign-in";
    login_tray, "로그인 시 트레이에서 시작", "Start in the system tray at sign-in";
    login_off, "미등록. 로그인 시 자동으로 실행하지 않습니다.", "Off. No startup registration for this app.";
    login_enabled, "사용 중. 다음 로그인부터 적용됩니다.", "Enabled for your next sign-in.";
    login_registered, "현재 앱 등록됨. 실행 허용 여부는 시작 앱에서 확인하세요. 폴더 이동·삭제 전에 등록을 해제하세요.", "Registered. Check Startup apps for permission. Turn this off before moving or deleting the folder.";
    login_foreign, "다른 대상이거나 확인할 수 없습니다. Win + R에서 shell:startup을 열어 기존 SnapperDrop.lnk를 확인하세요.", "Shortcut belongs to another app or path. Use Win + R → shell:startup to check SnapperDrop.lnk.";
    login_disabled, "Windows에서 시작 앱을 껐습니다. 시작 앱에서 다시 켤 수 있습니다.", "Windows turned this off. You can turn it back on in Startup apps.";
    policy_on, "조직에서 관리함 · 사용 중", "Managed by your organization · On";
    policy_off, "조직에서 관리함 · 사용 안 함", "Managed by your organization · Off";
    login_unknown, "등록 상태를 확인할 수 없습니다.", "Couldn’t check startup status.";
    login_failed, "시작 등록을 변경하지 못했습니다.", "Couldn’t change startup registration.";
    login_tray_failed, "저장하지 못해 이전 선택을 유지했습니다.", "Couldn’t save. Your previous choice was kept.";
    startup_settings, "시작 앱 설정 열기", "Open Startup apps";
    startup_path, "설정 → 앱 → 시작 프로그램", "Settings → Apps → Startup";
    use_tray, "트레이", "Tray";
    use_card, "카드", "Card";
    screen, "전체 화면", "Screen";
    area_hint, "캡처할 영역을 드래그하세요.", "Drag to select an area.";
    window_hint, "창을 클릭하세요. 가려진 부분도 함께 캡처됩니다.", "Click a window. Covered parts are included.";
    screen_hint, "캡처할 화면을 클릭하세요.", "Click a screen to capture it.";
}

messages! {
    settings_and_history_catalogs_are_complete;
    recent_title, "최근 10분 동안 캡처한 이미지", "Captures from the last 10 minutes";
    no_history, "최근 캡처가 없습니다.", "No recent captures.";
    latest, "1  (최신)", "1  (latest)";
    result, "   ·   편집 결과", "   ·   Edited";
    number_hint, "숫자 키로도 항목을 선택할 수 있습니다.", "Press a number to open a capture.";
    unbound, "미등록", "Unbound";
    recent, "최근 캡처", "Recent";
    quit, "종료", "Quit";
    language, "언어", "Language";
    system_label, "시스템", "System";
    copy_key, "복사 (카드)", "Copy (card)";
    reset, "기본값", "Reset";
    record, "키 입력…", "Press keys…";
    shortcuts, "단축키", "Shortcuts";
    portal_keys, "전역 단축키는 시스템에서 관리합니다. 실행기에서도 캡처와 최근 캡처를 열 수 있습니다.", "Your desktop manages shortcuts. You can also use the app launcher.";
    launcher, "앱을 다시 실행하면 최근 캡처가 열립니다.", "Relaunch SnapperDrop to open recent captures.";
    shortcut_help, "키를 눌러 변경하세요. 복사는 마지막 사진에 적용됩니다.", "Click a shortcut to change it. Copy uses the last image on the focused card.";
    record_help, "Ctrl 또는 Alt와 함께 키를 누르세요. Esc로 취소합니다.", "Press Ctrl or Alt with a key. Esc cancels.";
    invalid_key, "Ctrl+Shift와 영문, 숫자 또는 F1~F11 조합을 시도하세요.", "Try Ctrl+Shift with a letter, digit or F1–F11.";
    duplicate, "이미 다른 동작에 지정된 단축키입니다.", "Another action already uses this shortcut.";
    busy_key, "이 키를 등록할 수 없습니다. 다른 조합을 선택하세요.", "Shortcut unavailable. Try another combination.";
    save_failed, "설정을 저장할 수 없어 이번 실행에만 적용됩니다.", "Could not save settings. Changes apply until exit.";
    saved, "설정을 저장했습니다.", "Settings saved.";
    pending, "단축키를 등록하는 중입니다.", "Registering shortcut…";
    clear_all, "모두 지우기", "Clear all";
    clear_title, "최근 캡처를 모두 지울까요?", "Clear all recent captures?";
    clear_body, "원본과 편집 결과를 목록에서 지웁니다. 이미 저장하거나 전달한 파일은 그대로 남습니다.", "Remove all originals and edits from the list. Saved and shared files are unaffected.";
    cleared, "최근 캡처를 모두 지웠습니다.", "Recent captures cleared.";
}

impl Language {
    pub fn system() -> Self {
        #[cfg(target_os = "macos")]
        if let Some(language) = objc2_foundation::NSLocale::preferredLanguages().firstObject() {
            return match language.to_string().split(['-', '_']).next() {
                Some("ko") => Self::Korean,
                _ => Self::English,
            };
        }
        #[cfg(windows)]
        {
            // SAFETY: This reads the current user's UI language and takes no pointers.
            let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
            if id & 0x03ff == 0x12 {
                return Self::Korean;
            }
        }
        #[cfg(not(windows))]
        if ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()))
            .is_some_and(|s| s.split(['_', '-', '.']).next() == Some("ko"))
        {
            return Self::Korean;
        }
        Self::English
    }

    pub fn shots(self, count: usize) -> String {
        match self {
            Self::Korean => format!("{count}장"),
            Self::English if count == 1 => "1 image".to_owned(),
            Self::English => format!("{count} images"),
        }
    }
    pub fn expand(self, count: usize) -> String {
        match self {
            Self::Korean => format!("{count}장 펼치기"),
            Self::English => format!("Show {}", self.shots(count)),
        }
    }
    pub fn drag_all(self, count: usize) -> String {
        match self {
            Self::Korean => format!("{count}장 모두 끌기"),
            Self::English => format!("Drag all {count}"),
        }
    }
    pub fn keys(self, a: String, b: String) -> String {
        match self {
            Self::Korean => format!("캡처 {a}    ·    최근 {b}"),
            Self::English => format!("New {a}    ·    Recent {b}"),
        }
    }
    pub fn marks(self, w: u32, h: u32, n: usize) -> String {
        match self {
            Self::Korean => format!("{w} × {h} px    ·    표시 {n} / 32"),
            Self::English => format!("{w} × {h} px    ·    {n} / 32 marks"),
        }
    }
}

#[cfg(target_os = "linux")]
messages! {
    linux_recording_labels;
    video_fx_x11, "X11에서는 선택한 창에만 적용합니다. AT-SPI가 포커스를 확인하지 못하면 표시되지 않습니다.", "X11 uses the selected window only. Badges stay hidden when AT-SPI cannot verify focus.";
    video_crop, "화면 가장자리 자르기", "Crop display edges";
    video_crop_help, "포털에서 모니터 한 대를 공유합니다. 제거할 가장자리 비율을 정하세요. 남은 영역만 영상에 저장합니다.", "Share one monitor in the portal. Set the percentage to remove from each edge. Only the remaining area is saved.";
    video_crop_empty, "한쪽 이상을 자르거나 자르기를 끄세요.", "Set at least one margin or turn off cropping.";
    video_crop_pick, "자를 모니터 선택", "Choose display to crop";
    video_edge_left, "왼쪽", "Left";
    video_edge_right, "오른쪽", "Right";
    video_edge_top, "위쪽", "Top";
    video_edge_bottom, "아래쪽", "Bottom";
}
