//! 선택한 HWND에만 연결한다. 화면 전체를 읽는 대체 경로와 창 캐시를 두지 않는다.
use super::window::Window;
use crate::domain::Code;
use image::RgbaImage;
use std::time::{Duration, Instant};
use windows::{
    core::{factory, Interface},
    Graphics::{
        Capture::{
            Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
        },
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        SizeInt32,
    },
    Win32::{
        Foundation::{E_ACCESSDENIED, HWND},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice},
        },
        System::WinRT::{
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
            RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
        },
    },
};

fn failed(e: windows::core::Error) -> Code {
    if e.code() == E_ACCESSDENIED {
        Code::PermissionDenied
    } else {
        Code::CaptureFailed
    }
}

pub(crate) struct Runtime(std::marker::PhantomData<*mut ()>);
impl Runtime {
    // windows 바인딩의 캡처 팩터리 캐시는 작업 스레드보다 오래 살아 있다.
    // 카드가 닫힌 동안에도 앱의 STA를 유지해 다음 촬영에서 캐시가 유효하게 한다.
    pub(crate) fn start() -> Result<Self, Code> {
        // SAFETY: UI 스레드의 기존 OLE와 같은 STA를 사용하고 종료 시 같은 스레드에서 반환한다.
        unsafe { RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED) }.map_err(failed)?;
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: 성공한 RoInitialize 호출과 같은 스레드에서 한 번만 해제한다.
        unsafe {
            RoUninitialize();
        }
    }
}

fn device() -> Result<(ID3D11Device, ID3D11DeviceContext, IDirect3DDevice), Code> {
    let (mut dev, mut ctx) = (None, None);
    // SAFETY: 출력은 초기화된 Option에만 받고 기본 어댑터를 사용한다.
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            Default::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )
        .map_err(failed)?;
        let dev = dev.ok_or(Code::CaptureFailed)?;
        let dxgi: IDXGIDevice = dev.cast().map_err(failed)?;
        let direct = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)
            .map_err(failed)?
            .cast()
            .map_err(failed)?;
        Ok((dev, ctx.ok_or(Code::CaptureFailed)?, direct))
    }
}

fn valid_size(size: SizeInt32) -> bool {
    (1..=16384).contains(&size.Width)
        && (1..=16384).contains(&size.Height)
        && i64::from(size.Width) * i64::from(size.Height) <= 48_000_000
}

fn rgba<'a>(mut rows: impl Iterator<Item = &'a [u8]>, size: SizeInt32) -> Result<RgbaImage, Code> {
    if !valid_size(size) {
        return Err(Code::CaptureFailed);
    }
    let (w, h) = (size.Width as usize, size.Height as usize);
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(w * h * 4)
        .map_err(|_| Code::StorageFailed)?;
    let mut visible = false;
    for _ in 0..h {
        let line = rows
            .next()
            .filter(|row| row.len() >= w * 4)
            .ok_or(Code::CaptureFailed)?;
        for pixel in line[..w * 4].chunks_exact(4) {
            let a = pixel[3];
            let channel = |v: u8| match a {
                0 => 0,
                255 => v,
                _ => ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8,
            };
            visible |= a != 0;
            pixels.extend_from_slice(&[channel(pixel[2]), channel(pixel[1]), channel(pixel[0]), a]);
        }
    }
    if !visible {
        return Err(Code::CaptureFailed);
    }
    RgbaImage::from_raw(w as u32, h as u32, pixels).ok_or(Code::CaptureFailed)
}

fn copy(
    dev: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    frame: &Direct3D11CaptureFrame,
    size: SizeInt32,
) -> Result<RgbaImage, Code> {
    let actual = frame.ContentSize().map_err(failed)?;
    if actual.Width != size.Width || actual.Height != size.Height {
        return Err(Code::WindowFailed);
    }
    let access: IDirect3DDxgiInterfaceAccess = frame.Surface().map_err(failed)?.cast().map_err(failed)?;
    // SAFETY: 같은 장치의 한 프레임을 같은 크기·형식의 읽기 전용 스테이징 텍스처로 복사한다.
    unsafe {
        let texture: ID3D11Texture2D = access.GetInterface().map_err(failed)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        if desc.Width != size.Width as u32
            || desc.Height != size.Height as u32
            || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
            || desc.SampleDesc.Count != 1
        {
            return Err(Code::CaptureFailed);
        }
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.MiscFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut staging = None;
        dev.CreateTexture2D(&desc, None, Some(&mut staging))
            .map_err(failed)?;
        let staging = staging.ok_or(Code::CaptureFailed)?;
        ctx.CopyResource(&staging, &texture);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .map_err(failed)?;
        let pitch = mapped.RowPitch as usize;
        let result = match pitch.checked_mul(desc.Height as usize) {
            Some(len)
                if !mapped.pData.is_null()
                    && len <= isize::MAX as usize
                    && pitch >= desc.Width as usize * 4 =>
            {
                // 행 패딩은 결과로 복사하지 않는다. Unmap 이후 참조를 보관하지 않는다.
                let rows = (0..desc.Height as usize).map(|y| {
                    std::slice::from_raw_parts(
                        mapped.pData.cast::<u8>().add(y * pitch),
                        desc.Width as usize * 4,
                    )
                });
                rgba(rows, size)
            }
            _ => Err(Code::CaptureFailed),
        };
        ctx.Unmap(&staging, 0);
        result
    }
}

pub(super) struct Stream {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    size: SizeInt32,
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    _runtime: Runtime,
}
impl Stream {
    pub fn start(target: Window, cursor: bool) -> Result<Self, Code> {
        target.verify()?;
        // SAFETY: the window belongs to the verified target. WinRT objects are
        // released before the apartment guard on the video worker.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(failed)?;
        let runtime = Runtime(std::marker::PhantomData);
        let (dev, ctx, direct) = device()?;
        let interop: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, _>().map_err(failed)?;
        let item: GraphicsCaptureItem =
            unsafe { interop.CreateForWindow(HWND(target.handle as *mut _)) }.map_err(failed)?;
        let size = item.Size().map_err(failed)?;
        if !valid_size(size) || i64::from(size.Width) * i64::from(size.Height) > 9_000_000 {
            return Err(Code::InvalidSelection);
        }
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &direct,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )
        .map_err(failed)?;
        let session = pool.CreateCaptureSession(&item).map_err(failed)?;
        if !cursor {session.SetIsCursorCaptureEnabled(false).map_err(failed)?;}
        session.StartCapture().map_err(failed)?;
        Ok(Self {
            session,
            pool,
            size,
            dev,
            ctx,
            _runtime: runtime,
        })
    }
    pub fn next(&self) -> Result<Option<RgbaImage>, Code> {
        match self.pool.TryGetNextFrame() {
            Ok(frame) => {
                let result = copy(&self.dev, &self.ctx, &frame, self.size);
                let _ = frame.Close();
                result.map(Some)
            }
            Err(e) if e.code() == E_ACCESSDENIED => Err(Code::PermissionDenied),
            Err(e) if e.code().0 == 0 => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

pub(super) fn read(target: Window) -> Result<RgbaImage, Code> {
    target.verify()?;
    // SAFETY: 촬영 전용 스레드에서 수명을 한정하고 하위 객체를 먼저 해제한다.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(failed)?;
    let _runtime = Runtime(std::marker::PhantomData);
    if !GraphicsCaptureSession::IsSupported().map_err(failed)? {
        return Err(Code::AreaUnavailable);
    }
    let (dev, ctx, direct) = device()?;
    let interop: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, _>().map_err(failed)?;
    target.verify()?;
    // SAFETY: 현재 최상위 창으로 재확인한 핸들을 호출 중에만 빌린다.
    let item: GraphicsCaptureItem =
        unsafe { interop.CreateForWindow(HWND(target.handle as *mut _)) }.map_err(failed)?;
    let size = item.Size().map_err(failed)?;
    if !valid_size(size) {
        return Err(Code::CaptureFailed);
    }
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &direct,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        1,
        size,
    )
    .map_err(failed)?;
    let result = (|| {
        let session = pool.CreateCaptureSession(&item).map_err(failed)?;
        let result = (|| {
            session.SetIsCursorCaptureEnabled(false).map_err(failed)?;
            target.verify()?;
            session.StartCapture().map_err(failed)?;
            let start = Instant::now();
            loop {
                match pool.TryGetNextFrame() {
                    Ok(frame) => {
                        let result = copy(&dev, &ctx, &frame, size);
                        let _ = frame.Close();
                        return result;
                    }
                    Err(e) if e.code() == E_ACCESSDENIED => return Err(Code::PermissionDenied),
                    Err(_) if start.elapsed() >= Duration::from_secs(3) => return Err(Code::CaptureFailed),
                    Err(_) => std::thread::sleep(Duration::from_millis(8)),
                }
            }
        })();
        let _ = session.Close();
        result
    })();
    let _ = pool.Close();
    target.verify()?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_excludes_row_padding_and_checks_empty_or_invalid_buffers() {
        let size = SizeInt32 { Width: 1, Height: 2 };
        let bytes = [1, 2, 3, 255, 11, 22, 33, 44, 32, 0, 128, 128, 99, 99, 99, 99];
        assert_eq!(
            rgba(bytes.chunks_exact(8), size).unwrap().as_raw(),
            &[3, 2, 1, 255, 255, 0, 64, 128]
        );
        assert!(rgba(bytes.chunks_exact(3), size).is_err());
        assert!(rgba(bytes[..9].chunks_exact(8), size).is_err());
        assert!(rgba([0; 16].chunks_exact(8), size).is_err());
        assert!(!valid_size(SizeInt32 { Width: 0, Height: 1 }));
        assert!(!valid_size(SizeInt32 {
            Width: 8192,
            Height: 8192
        }));
    }
}
