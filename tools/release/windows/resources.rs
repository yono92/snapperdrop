//! Verify the extracted PE resources without loading executable code.
use crate::{invalid, Result, VERSION};
use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut, slice};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::LibraryLoader::*,
    },
};

pub(super) fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

pub(crate) fn verify(path: &Path, candidate: bool) -> Result<()> {
    let path = wide(path);
    let description = if candidate { "SnapperDrop candidate" } else { "SnapperDrop" };
    // SAFETY: the path and the aligned version block outlive all synchronous calls.
    // Each version string is checked before its owning block is released.
    unsafe {
        let n = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        if n == 0 || n > 1024 * 1024 {
            return Err(invalid());
        }
        let mut block = vec![0u32; (n as usize).div_ceil(4)];
        if GetFileVersionInfoW(path.as_ptr(), 0, n, block.as_mut_ptr().cast()) == 0 {
            return Err(invalid());
        }
        for (field, expected) in [
            (w!("\\StringFileInfo\\040904B0\\ProductName"), "SnapperDrop"),
            (w!("\\StringFileInfo\\040904B0\\ProductVersion"), VERSION),
            (w!("\\StringFileInfo\\040904B0\\FileDescription"), description),
        ] {
            let mut data = null_mut();
            let mut len = 0;
            if VerQueryValueW(block.as_ptr().cast(), field, &mut data, &mut len) == 0
                || data.is_null()
                || len as usize != expected.encode_utf16().count() + 1
                || !slice::from_raw_parts(data.cast::<u16>(), len as usize)
                    .iter()
                    .copied()
                    .eq(expected.encode_utf16().chain([0]))
            {
                return Err(io::Error::other("Incorrect Windows product, build type or version"));
            }
        }
        let module = LoadLibraryExW(
            path.as_ptr(),
            null_mut(),
            LOAD_LIBRARY_AS_DATAFILE_EXCLUSIVE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        );
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        let icons = icons(module);
        FreeLibrary(module);
        icons
    }
}

fn resource(module: HMODULE, id: u16, kind: usize) -> Result<Vec<u8>> {
    // SAFETY: module is a live read-only mapping, the integer IDs are MAKEINTRESOURCE values.
    // Copy the resource before releasing its module.
    unsafe {
        let info = FindResourceW(module, id as usize as *const u16, kind as *const u16);
        if info.is_null() {
            return Err(invalid());
        }
        let size = SizeofResource(module, info) as usize;
        let handle = LoadResource(module, info);
        if handle.is_null() || size == 0 || size > 1024 * 1024 {
            return Err(invalid());
        }
        let data = LockResource(handle).cast::<u8>();
        if data.is_null() {
            return Err(invalid());
        }
        Ok(slice::from_raw_parts(data, size).to_vec())
    }
}

fn icons(module: HMODULE) -> Result<()> {
    let ico = include_bytes!("../../../icons/SnapperDrop.ico");
    let group = resource(module, 1, 14)?; // RT_GROUP_ICON
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if count == 0 || group.len() != 6 + 14 * count || group[..6] != ico[..6] {
        return Err(invalid());
    }
    for i in 0..count {
        let entry = &group[6 + i * 14..];
        let expected = ico.get(6 + i * 16..6 + (i + 1) * 16).ok_or_else(invalid)?;
        let pos = u32::from_le_bytes(expected[12..16].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(expected[8..12].try_into().unwrap()) as usize;
        let data = resource(module, u16::from_le_bytes([entry[12], entry[13]]), 3)?;
        if entry[..2] != expected[..2] || ico.get(pos..pos + len) != Some(data.as_slice()) {
            return Err(io::Error::other("Packaged icon does not match SnapperDrop.ico"));
        }
        if expected[0] == 32 {
            let bitmap = image::load_from_memory(&data).map_err(|_| invalid())?.into_rgba8();
            let count = |rgb: [u8; 3]| bitmap.pixels().filter(|p| p[3] >= 240 && p.0[..3] == rgb).count();
            if count([115, 239, 176]) < 256 || count([4, 47, 51]) < 62 {
                return Err(io::Error::other("Unexpected icon palette"));
            }
        }
    }
    Ok(())
}
