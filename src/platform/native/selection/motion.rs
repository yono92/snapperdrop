//! 영역 드래그 중 한 프레임 안의 이동만 합친다. 버튼·취소·화면 변경은 대기시키지 않는다.
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, WAIT_OBJECT_0},
    Graphics::Gdi::*,
    System::Threading::{
        CreateWaitableTimerExW, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
        SYNCHRONIZATION_SYNCHRONIZE, TIMER_MODIFY_STATE,
    },
    UI::WindowsAndMessaging::*,
};

pub(super) struct DragFrames {
    timer: OwnedHandle,
    period: Duration,
    due: Instant,
    pending: Option<MSG>,
}

impl DragFrames {
    pub fn start(input: HWND) -> Option<Self> {
        // SAFETY: 입력 창이 속한 모니터를 클릭 시 한 번만 조회한다.
        unsafe {
            let monitor = MonitorFromWindow(input, MONITOR_DEFAULTTONULL);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            if monitor.is_null()
                || GetMonitorInfoW(monitor, (&raw mut info).cast()) == 0
                || EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) == 0
            {
                return None;
            }
            Self::new(mode.dmDisplayFrequency)
        }
    }

    fn new(hz: u32) -> Option<Self> {
        // Windows는 주사율을 알 수 없는 경우 0 또는 1을 보고한다.
        if hz <= 1 {
            return None;
        }
        // SAFETY: 이름 없는 타이머를 만들고 성공 시 OwnedHandle에 소유권을 넘긴다.
        unsafe {
            let timer = CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
            );
            if timer.is_null() {
                return None;
            }
            Some(Self {
                timer: OwnedHandle::from_raw_handle(timer),
                period: Duration::from_secs(1) / hz,
                due: Instant::now(),
                pending: None,
            })
        }
    }

    fn advance(&mut self, now: Instant) {
        // 타이머가 조금씩 늦게 깨어나도 오차를 누적하거나 밀린 프레임을 재생하지 않는다.
        self.due = if now >= self.due + self.period { now + self.period } else { self.due + self.period };
    }

    fn defer(&mut self, msg: MSG, now: Instant) -> bool {
        if self.pending.is_none() {
            if now >= self.due {
                self.advance(now);
                return false;
            }
            let delay = self.due - now;
            // 음수는 현재부터의 상대 시간이며 단위는 100ns다. 첫 이동에만 예약한다.
            let ticks = -(delay.as_nanos().div_ceil(100) as i64);
            // SAFETY: 생성한 타이머에 한 번만 신호를 요청한다. 콜백을 등록하지 않는다.
            if unsafe { SetWaitableTimer(self.timer.as_raw_handle(), &ticks, 0, None, null(), 0) } == 0 {
                return false;
            }
        }
        self.pending = Some(msg);
        true
    }
}

pub(super) fn next_message(mut drag: Option<&mut DragFrames>) -> Option<MSG> {
    let mut msg = MSG::default();
    loop {
        // SAFETY: 이 스레드의 메시지만 꺼낸다. 대기 중에는 타이머의 소유권을 유지한다.
        unsafe {
            if let Some(frames) = drag.as_deref_mut().filter(|frames| frames.pending.is_some()) {
                let timer = frames.timer.as_raw_handle();
                let ready =
                    MsgWaitForMultipleObjectsEx(1, &timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                if ready != WAIT_OBJECT_0 + 1 {
                    // 타이머 만료 또는 대기 실패 시 마지막 이동을 즉시 표시한다.
                    frames.advance(Instant::now());
                    return frames.pending.take();
                }
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    continue;
                }
                if msg.message == WM_QUIT {
                    return None;
                }
            } else if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                return None;
            }
        }
        if msg.message == WM_MOUSEMOVE && drag.as_deref_mut().is_some_and(|f| f.defer(msg, Instant::now())) {
            continue;
        }
        return Some(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;

    #[test]
    #[ignore = "Times the real Windows timer and message queue, without moving the cursor"]
    fn profile_drag_dispatch() {
        for hz in [60, 144, 240] {
            let mut frames = DragFrames::new(hz).unwrap();
            let mut intervals = Vec::with_capacity(180);
            let mut previous = Instant::now();
            frames.advance(previous);
            for n in 0..180 {
                // Simulate a burst between presentations and then a stationary pointer.
                for i in 0..8 {
                    let event = MSG { message: WM_MOUSEMOVE, lParam: n * 8 + i, ..MSG::default() };
                    if !frames.defer(event, Instant::now()) {
                        assert_eq!(i, 0);
                    }
                }
                let event = next_message(Some(&mut frames)).unwrap();
                let now = Instant::now();
                assert_eq!(event.lParam, n * 8 + 7);
                intervals.push(now - previous);
                previous = now;
            }
            intervals.sort_unstable();
            let late = intervals.iter().filter(|&&t| t > frames.period * 3 / 2).count();
            eprintln!("{hz} Hz dispatch, median {:?}, p95 {:?}, late {late}/180", intervals[90], intervals[171]);
        }
    }

    #[test]
    fn cadence_follows_the_monitor_and_skips_missed_frames() {
        assert!(DragFrames::new(0).is_none());
        assert!(DragFrames::new(1).is_none());
        for hz in [60, 144, 240] {
            let mut frames = DragFrames::new(hz).unwrap();
            let start = frames.due;
            let period = Duration::from_secs(1) / hz;
            frames.advance(start + Duration::from_micros(250));
            assert_eq!(frames.due, start + period);
            frames.advance(start + period * 5);
            assert_eq!(frames.due, start + period * 6);
        }
    }

    #[test]
    fn queued_motion_keeps_the_latest_point_and_does_not_delay_release_or_cancel() {
        // SAFETY: 시험 스레드 자체의 큐에만 합성 메시지를 넣는다. 실제 포인터는 움직이지 않는다.
        unsafe {
            let thread = GetCurrentThreadId();
            PeekMessageW(&mut MSG::default(), null_mut(), 0, 0, PM_NOREMOVE);
            let mut frames = DragFrames::new(144).unwrap();
            assert!(!frames.defer(MSG { message: WM_MOUSEMOVE, ..MSG::default() }, frames.due));
            frames.due = Instant::now() + Duration::from_secs(2);
            for (message, value) in
                [(WM_MOUSEMOVE, 1), (WM_MOUSEMOVE, 2), (WM_LBUTTONUP, 3), (WM_RBUTTONDOWN, 4)]
            {
                assert_ne!(PostThreadMessageW(thread, message, 0, value), 0);
            }
            let release = next_message(Some(&mut frames)).unwrap();
            assert_eq!((release.message, release.lParam), (WM_LBUTTONUP, 3));
            assert_eq!(frames.pending.unwrap().lParam, 2);
            let cancel = next_message(Some(&mut frames)).unwrap();
            assert_eq!((cancel.message, cancel.lParam), (WM_RBUTTONDOWN, 4));
        }
    }

    #[test]
    fn last_move_is_delivered_even_if_the_pointer_stops() {
        let mut frames = DragFrames::new(144).unwrap();
        let now = Instant::now();
        frames.due = now + frames.period;
        assert!(frames.defer(MSG { message: WM_MOUSEMOVE, lParam: 1, ..MSG::default() }, now));
        assert!(frames.defer(MSG { message: WM_MOUSEMOVE, lParam: 2, ..MSG::default() }, now));
        let last = next_message(Some(&mut frames)).unwrap();
        assert_eq!(last.lParam, 2);
        assert!(frames.pending.is_none());
    }
}
