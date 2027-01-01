//! Read a CEF D3D11 NT shared texture back into BGRA8 bytes for OSR frames.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::c_void;

use windows::Win32::Foundation::{HANDLE, HMODULE};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, ID3D11Device, ID3D11Device1, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::Interface;

struct Readback {
    device: ID3D11Device1,
    context: ID3D11DeviceContext,
    staging: Option<(u32, u32, ID3D11Texture2D)>,
}

impl Readback {
    fn new() -> Result<Self, String> {
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        // SAFETY: D3D11CreateDevice initializes COM and returns owned interface pointers.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|e| format!("D3D11CreateDevice failed: {e}"))?;
        }
        let device = device.ok_or_else(|| "D3D11CreateDevice returned no device".to_string())?;
        let context = context.ok_or_else(|| "D3D11CreateDevice returned no context".to_string())?;
        let device: ID3D11Device1 = device
            .cast()
            .map_err(|e| format!("ID3D11Device1 unavailable: {e}"))?;
        Ok(Self {
            device,
            context,
            staging: None,
        })
    }

    fn read(&mut self, handle: *mut c_void, width: u32, height: u32) -> Result<Vec<u8>, String> {
        if handle.is_null() || width == 0 || height == 0 {
            return Err("shared texture handle or dimensions invalid".to_string());
        }
        // SAFETY: the handle comes from CEF's accelerated paint callback, dimensions are validated above, and all COM calls run on the captured D3D11 device/context on this thread.
        unsafe {
            let source: ID3D11Texture2D = self
                .device
                .OpenSharedResource1(HANDLE(handle))
                .map_err(|e| format!("OpenSharedResource1 failed: {e}"))?;
            let reuse = matches!(
                &self.staging,
                Some((cached_w, cached_h, _)) if *cached_w == width && *cached_h == height
            );
            if !reuse {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: width,
                    Height: height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                };
                let mut staging: Option<ID3D11Texture2D> = None;
                self.device
                    .CreateTexture2D(&desc, None, Some(&mut staging))
                    .map_err(|e| format!("CreateTexture2D staging failed: {e}"))?;
                let staging =
                    staging.ok_or_else(|| "CreateTexture2D returned no texture".to_string())?;
                self.staging = Some((width, height, staging));
            }
            let staging = &self.staging.as_ref().expect("staging created above").2;
            self.context.CopyResource(staging, &source);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| format!("Map staging failed: {e}"))?;
            let row_bytes = width as usize * 4;
            let pitch = mapped.RowPitch as usize;
            let mut out = vec![0u8; row_bytes * height as usize];
            for row in 0..height as usize {
                let src = (mapped.pData as *const u8).add(row * pitch);
                let dst = out.as_mut_ptr().add(row * row_bytes);
                std::ptr::copy_nonoverlapping(src, dst, row_bytes);
            }
            self.context.Unmap(staging, 0);
            Ok(out)
        }
    }
}

/// Copy a CEF-owned D3D11 NT shared texture into BGRA8 bytes.
pub fn read_shared_texture(
    handle: *mut c_void,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    thread_local! {
        static READBACK: RefCell<Option<Readback>> = const { RefCell::new(None) };
    }
    READBACK.with(|cell| {
        let mut guard = cell.borrow_mut();
        let readback = match guard.as_mut() {
            Some(readback) => readback,
            None => {
                let readback = Readback::new()?;
                guard.insert(readback)
            }
        };
        readback.read(handle, width, height)
    })
}
