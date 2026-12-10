//! macOS AVFoundation audio output (`AVSampleBufferAudioRenderer`) so AirPods
//! system Spatial Audio ("Spatialize Stereo": Off / Fixed / Head Tracked) works
//! natively in Control Center.

use std::ffi::{CString, c_char, c_void};

type FillFn = unsafe extern "C" fn(ctx: *mut c_void, out_samples: *mut f32, sample_count: usize) -> usize;
type LostFn = unsafe extern "C" fn(ctx: *mut c_void);

unsafe extern "C" {
    fn ytm_spatial_open(
        sample_rate: u32,
        channels: u16,
        device_uid: *const c_char,
        fill_fn: FillFn,
        lost_fn: LostFn,
        ctx: *mut c_void,
    ) -> *mut c_void;
    fn ytm_spatial_flush(handle: *mut c_void);
    fn ytm_spatial_close(handle: *mut c_void);
}

struct Context<S> {
    source: S,
    on_lost: Box<dyn Fn() + Send>,
}

unsafe extern "C" fn fill_callback<S: Iterator<Item = f32>>(
    ctx: *mut c_void,
    out_samples: *mut f32,
    sample_count: usize,
) -> usize {
    let ctx = unsafe { &mut *(ctx as *mut Context<S>) };
    let slice = unsafe { std::slice::from_raw_parts_mut(out_samples, sample_count) };
    for slot in slice.iter_mut() {
        *slot = ctx.source.next().unwrap_or(0.0);
    }
    sample_count
}

unsafe extern "C" fn lost_callback<S>(ctx: *mut c_void) {
    let ctx = unsafe { &*(ctx as *const Context<S>) };
    (ctx.on_lost)();
}

pub(super) struct SpatialSink {
    handle: *mut c_void,
    ctx: *mut c_void,
    drop_ctx: unsafe fn(*mut c_void),
}

// `SpatialSink` is owned by the single audio thread; Objective-C teardown synchronizes
// with the serial dispatch queue before freeing `ctx`.
unsafe impl Send for SpatialSink {}

impl SpatialSink {
    pub(super) fn open<S, F>(
        source: S,
        sample_rate: u32,
        channels: u16,
        device_uid: Option<&str>,
        on_lost: F,
    ) -> Option<Self>
    where
        S: Iterator<Item = f32> + Send + 'static,
        F: Fn() + Send + 'static,
    {
        let c_uid = device_uid.and_then(|s| CString::new(s).ok());
        let uid_ptr = c_uid.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());

        let boxed = Box::new(Context { source, on_lost: Box::new(on_lost) });
        let ctx_ptr = Box::into_raw(boxed) as *mut c_void;

        let handle = unsafe {
            ytm_spatial_open(
                sample_rate,
                channels,
                uid_ptr,
                fill_callback::<S>,
                lost_callback::<S>,
                ctx_ptr,
            )
        };

        if handle.is_null() {
            unsafe {
                drop(Box::from_raw(ctx_ptr as *mut Context<S>));
            }
            return None;
        }

        unsafe fn drop_typed<S>(ptr: *mut c_void) {
            unsafe {
                drop(Box::from_raw(ptr as *mut Context<S>));
            }
        }

        Some(Self { handle, ctx: ctx_ptr, drop_ctx: drop_typed::<S> })
    }

    pub(super) fn flush(&self) {
        if !self.handle.is_null() {
            unsafe { ytm_spatial_flush(self.handle) };
        }
    }
}

impl Drop for SpatialSink {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { ytm_spatial_close(self.handle) };
            self.handle = std::ptr::null_mut();
        }
        if !self.ctx.is_null() {
            unsafe { (self.drop_ctx)(self.ctx) };
            self.ctx = std::ptr::null_mut();
        }
    }
}
