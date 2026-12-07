use crate::error::CliplyError;
use crate::platform::ClipboardWritePayload;
use image::DynamicImage;
use std::path::Path;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};

use super::clipboard_listener;

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const BI_RGB: u32 = 0;
/// Size of the DROPFILES header that precedes the double-null-terminated wide
/// path list inside a CF_HDROP payload.
const DROPFILES_HEADER_BYTES: usize = 20;

#[link(name = "kernel32")]
extern "system" {
    fn GlobalFree(hmem: HGLOBAL) -> HGLOBAL;
}

pub fn write_payload(
    payload: ClipboardWritePayload,
    owner_window: Option<isize>,
) -> Result<(), CliplyError> {
    clipboard_listener::suppress_clipboard_events_for(Duration::from_millis(700));

    if let Some(image_path) = payload.image_path {
        return write_image_file(&image_path, payload.image_file_fallback, owner_window);
    }

    let text = payload
        .text
        .or(payload.html)
        .ok_or_else(|| CliplyError::PlatformUnavailable("剪贴板内容为空，无法写入".into()))?;

    write_unicode_text(&text, owner_window)
}

fn write_unicode_text(value: &str, owner_window: Option<isize>) -> Result<(), CliplyError> {
    let _clipboard = ClipboardGuard::open_with_retry(owner_window)?;
    let mut encoded = value.encode_utf16().collect::<Vec<_>>();
    encoded.push(0);

    let byte_len = encoded.len() * std::mem::size_of::<u16>();
    let handle = allocate_clipboard_bytes(encoded.as_ptr() as *const u8, byte_len)?;

    let emptied = unsafe { EmptyClipboard() } != 0;
    if !emptied {
        unsafe {
            GlobalFree(handle);
        }
        return Err(CliplyError::PlatformUnavailable("无法清空剪贴板".into()));
    }

    let set_handle = unsafe { SetClipboardData(CF_UNICODETEXT, handle as HANDLE) };
    if set_handle.is_null() {
        unsafe {
            GlobalFree(handle);
        }
        return Err(CliplyError::PlatformUnavailable(
            "无法写入剪贴板文本".into(),
        ));
    }

    Ok(())
}

fn write_image_file(
    image_path: &str,
    include_file_fallback: bool,
    owner_window: Option<isize>,
) -> Result<(), CliplyError> {
    let image = image::open(Path::new(image_path))
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let dib = image_to_dib(&image)?;
    let _clipboard = ClipboardGuard::open_with_retry(owner_window)?;

    let emptied = unsafe { EmptyClipboard() } != 0;
    if !emptied {
        return Err(CliplyError::PlatformUnavailable("无法清空剪贴板".into()));
    }

    set_clipboard_format(CF_DIB, &dib)?;

    if include_file_fallback {
        // The DIB is already on the clipboard, so the file formats are
        // best-effort extras: image-aware apps keep using the bitmap while
        // terminals and CLIs pick the path text or the file itself.
        let _ = set_clipboard_format(CF_HDROP, &build_hdrop_bytes(image_path));
        let _ = set_clipboard_format(CF_UNICODETEXT, &utf16le_bytes(image_path));
    }

    Ok(())
}

fn set_clipboard_format(format: u32, bytes: &[u8]) -> Result<(), CliplyError> {
    let handle = allocate_clipboard_bytes(bytes.as_ptr(), bytes.len())?;

    let set_handle = unsafe { SetClipboardData(format, handle as HANDLE) };
    if set_handle.is_null() {
        unsafe {
            GlobalFree(handle);
        }
        return Err(CliplyError::PlatformUnavailable(
            "无法写入剪贴板数据".into(),
        ));
    }

    Ok(())
}

/// Builds a CF_HDROP payload holding a single file. Layout: DROPFILES header
/// (pFiles offset, POINT pt, BOOL fNC, BOOL fWide) followed by the wide path
/// and a double null terminator.
fn build_hdrop_bytes(path: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(DROPFILES_HEADER_BYTES + (path.len() + 2) * 2);
    bytes.extend_from_slice(&(DROPFILES_HEADER_BYTES as u32).to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    for unit in path.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes
}

/// UTF-16LE bytes for CF_UNICODETEXT, null-terminated.
fn utf16le_bytes(value: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity((value.len() + 1) * 2);
    for unit in value.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn image_to_dib(image: &DynamicImage) -> Result<Vec<u8>, CliplyError> {
    let rgba = image.to_rgba8();
    let width = rgba.width();
    let height = rgba.height();
    let pixel_bytes = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| CliplyError::PlatformUnavailable("图片尺寸过大".into()))?;
    let row_bytes = (width as usize) * 4;
    let mut dib = Vec::with_capacity(40 + pixel_bytes as usize);

    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(width as i32).to_le_bytes());
    dib.extend_from_slice(&(height as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&BI_RGB.to_le_bytes());
    dib.extend_from_slice(&pixel_bytes.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    // Copy row-by-row (DIB is bottom-up) and swizzle RGBA -> BGRA in place,
    // avoiding a per-pixel get_pixel call for multi-megapixel images.
    let raw = rgba.as_raw();
    let header_len = dib.len();
    dib.resize(header_len + pixel_bytes as usize, 0);
    let pixels = &mut dib[header_len..];
    for (dib_row, src_y) in (0..height).rev().enumerate() {
        let src_start = (src_y as usize) * row_bytes;
        let dst_start = dib_row * row_bytes;
        let src_row = &raw[src_start..src_start + row_bytes];
        let dst_row = &mut pixels[dst_start..dst_start + row_bytes];
        dst_row.copy_from_slice(src_row);
        let (row_pixels, _) = dst_row.as_chunks_mut::<4>();
        for pixel in row_pixels {
            pixel.swap(0, 2);
        }
    }

    Ok(dib)
}

fn allocate_clipboard_bytes(source: *const u8, byte_len: usize) -> Result<HGLOBAL, CliplyError> {
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, byte_len) };
    if handle.is_null() {
        return Err(CliplyError::PlatformUnavailable(
            "无法分配剪贴板内存".into(),
        ));
    }

    let locked = unsafe { GlobalLock(handle) } as *mut u8;
    if locked.is_null() {
        unsafe {
            GlobalFree(handle);
        }
        return Err(CliplyError::PlatformUnavailable(
            "无法锁定剪贴板内存".into(),
        ));
    }

    unsafe {
        copy_nonoverlapping(source, locked, byte_len);
        GlobalUnlock(handle);
    }

    Ok(handle)
}

struct ClipboardGuard;

impl ClipboardGuard {
    fn open_with_retry(owner_window: Option<isize>) -> Result<Self, CliplyError> {
        let owner = owner_window
            .map(|handle| handle as HWND)
            .unwrap_or_else(null_mut);
        let retry_delays = [
            Duration::from_millis(15),
            Duration::from_millis(30),
            Duration::from_millis(60),
            Duration::from_millis(100),
            Duration::from_millis(160),
            Duration::from_millis(240),
        ];

        for delay in retry_delays {
            let opened = unsafe { OpenClipboard(owner) } != 0;
            if opened {
                return Ok(Self);
            }

            thread::sleep(delay);
        }

        let opened = unsafe { OpenClipboard(owner) } != 0;
        if opened {
            return Ok(Self);
        }

        Err(CliplyError::PlatformUnavailable(
            "Windows 剪贴板暂时不可用，请稍后重试".into(),
        ))
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
