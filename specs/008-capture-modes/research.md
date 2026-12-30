# 008 · 기술 결정

## 창 단위 캡처

선택한 최상위 창의 핸들로 [CreateForWindow](https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.capture.interop/nf-windows-graphics-capture-interop-igraphicscaptureiteminterop-createforwindow)를 호출해 [Windows Graphics Capture](https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/screen-capture) 한 프레임을 받는다. 프레임 대기를 제한하고 대상별 세션을 즉시 닫는다. 다른 창 뒤의 내용도 포함할 수 있으므로 사용자에게 안내한다.

현재 고정된 xcap 0.11.0의 Windows GDI 창 구현은 PrintWindow 실패 후 BitBlt를 시도한다. 가려진 창과 바탕화면이 섞이지 않도록 이 경로와 모니터에서 사각형을 잘라내는 방법을 제외했다. xcap의 wgc 기능을 통째로 켜면 영역·모니터 경로와 핸들 캐시까지 달라진다. 기존 xcap 영역 구현을 유지하고 창에만 별도 세션을 쓴다. 설치된 windows 0.62.2 바인딩을 재사용한다.

## 연속 촬영

첫 합성 창 시험에서 작업 스레드 종료 후 두 번째 캡처가 실패했다. Windows 바인딩의 공용 팩터리와 [RoUninitialize의 자원 정리](https://learn.microsoft.com/en-us/windows/win32/api/roapi/nf-roapi-rouninitialize)를 대조했다. 앱 UI 스레드의 Windows 런타임을 상주 기간에 유지하고 창별 캡처 작업마다 초기화와 해제를 짝지었다. 사용자가 확정한 창의 실제 세션이나 프레임은 다음 촬영까지 유지하지 않는다.

## 선택과 표시

[EnumWindows](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumwindows)로 선택 창 아래의 최상위 창을 찾고, [실제 창 테두리](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowrect)를 물리 좌표로 표시한다. 창 제목과 내용은 읽지 않는다. 숨김·최소화·다른 가상 데스크톱 창은 후보에서 제외하고, 표시된 촬영 제한 창은 뒤쪽 대상을 선택하지 않도록 차단한다. 클릭 전후와 촬영 전후에 대상 일치를 검사한다.

선택 창을 숨겨서 포인터 아래의 창을 찾는 방식은 깜빡임과 입력 누출 위험이 있다. 입력을 받는 층과 선택 윤곽을 그리는 층을 분리한다. 영역과 전체는 검증된 모니터 한 대를 사용하고 전체를 선택하는 입력과 실제 촬영 클릭을 분리한다.
