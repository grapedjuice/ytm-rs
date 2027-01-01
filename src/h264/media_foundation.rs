//! Windows' own H.264 decoder (Media Foundation's), on the CPU. It shares a picture's work
//! out among several threads, which OpenH264 can't.
//!
//! The N editions of Windows come without Media Foundation, so nothing here links to it: its
//! functions are looked up when a video first plays, and without them [`Decoder::new`] fails.

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::ops::ControlFlow;
use std::sync::OnceLock;

use anyhow::Context;
use windows::Win32::Media::MediaFoundation::{
    CLSID_MSH264DecoderMFT, CODECAPI_AVDecNumWorkerThreads, IMFMediaBuffer, IMFMediaType, IMFSample, IMFTransform, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE, MF_LOW_LATENCY, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE,
    MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE, MF_VERSION, MFMediaType_Video, MFSTARTUP_LITE, MFT_MESSAGE_COMMAND_DRAIN, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_OUTPUT_DATA_BUFFER, MFVideoArea,
    MFVideoFormat_H264, MFVideoFormat_IYUV,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{HRESULT, Interface, PCSTR, s, w};

use super::Planes;

/// More didn't make it any faster.
const MAX_THREADS: usize = 4;
/// So many sent since the last picture came out, there's something wrong with it. H.264 has
/// at most 16 to wait for.
const SILENT: u32 = 32;

/// How many threads it decodes on: as many as the PC has, up to [`MAX_THREADS`].
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).min(MAX_THREADS)
}

/// Media Foundation's functions, from its DLL.
struct Functions {
    startup: unsafe extern "system" fn(u32, u32) -> HRESULT,
    shutdown: unsafe extern "system" fn() -> HRESULT,
    media_type: unsafe extern "system" fn(*mut *mut c_void) -> HRESULT,
    sample: unsafe extern "system" fn(*mut *mut c_void) -> HRESULT,
    buffer: unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT,
}

/// They stay loaded once found.
fn functions() -> anyhow::Result<&'static Functions> {
    static FOUND: OnceLock<windows::core::Result<Functions>> = OnceLock::new();
    let found = FOUND.get_or_init(|| {
        // SAFETY: a system DLL, from Windows' own folder only, that's never unloaded; the
        // functions have these signatures (mfapi.h).
        unsafe {
            let dll = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let find = |name: PCSTR| GetProcAddress(dll, name).ok_or_else(windows::core::Error::from_thread);
            Ok(Functions {
                startup: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(u32, u32) -> HRESULT>(find(s!("MFStartup"))?),
                shutdown: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn() -> HRESULT>(find(s!("MFShutdown"))?),
                media_type: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(*mut *mut c_void) -> HRESULT>(find(s!("MFCreateMediaType"))?),
                sample: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(*mut *mut c_void) -> HRESULT>(find(s!("MFCreateSample"))?),
                buffer: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT>(find(s!("MFCreateMemoryBuffer"))?),
            })
        }
    });
    found.as_ref().map_err(Clone::clone).context("no Media Foundation")
}

impl Functions {
    /// What one of the functions makes.
    fn make<T: Interface>(&self, call: impl FnOnce(*mut *mut c_void) -> HRESULT) -> windows::core::Result<T> {
        let mut made = std::ptr::null_mut();
        // SAFETY: on success the function has put a `T` there, whose reference is ours.
        unsafe { call(&mut made).and_then(|| windows::core::Type::from_abi(made)) }
    }

    fn sample(&self, buffer: &IMFMediaBuffer) -> windows::core::Result<IMFSample> {
        // SAFETY: writes the sample where it's told to.
        let sample: IMFSample = self.make(|at| unsafe { (self.sample)(at) })?;
        // SAFETY: both are alive.
        unsafe { sample.AddBuffer(buffer)? };
        Ok(sample)
    }

    fn buffer(&self, size: u32) -> windows::core::Result<IMFMediaBuffer> {
        // SAFETY: writes the buffer where it's told to.
        self.make(|at| unsafe { (self.buffer)(size, at) })
    }
}

/// Whether an error of [`Decoder::new`] is that this Windows comes without it.
#[cfg(test)]
pub fn missing(e: &anyhow::Error) -> bool {
    use windows::Win32::Foundation::{ERROR_MOD_NOT_FOUND, REGDB_E_CLASSNOTREG};
    e.downcast_ref::<windows::core::Error>().is_some_and(|e| [ERROR_MOD_NOT_FOUND.to_hresult(), REGDB_E_CLASSNOTREG].contains(&e.code()))
}

/// COM and Media Foundation, running for as long as a decoder does. Both count how often
/// they were started, so a decoder that takes another's place keeps them going.
struct Running {
    functions: &'static Functions,
    com: bool,
}

impl Running {
    fn start() -> anyhow::Result<Self> {
        let functions = functions()?;
        // SAFETY: undone when dropped, on this same thread: a decoder can't leave it.
        unsafe {
            // Refused where the thread has COM another way already, which does as well.
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let running = (functions.startup)(MF_VERSION, MFSTARTUP_LITE).ok();
            if running.is_err() && com {
                CoUninitialize();
            }
            running.context("Media Foundation didn't start")?;
            Ok(Self { functions, com })
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // SAFETY: started in `start`, and everything made since is gone (see `Decoder`).
        unsafe {
            let _ = (self.functions.shutdown)();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

/// How the decoder lays out a picture: rows `stride` bytes apart, `tall` of them, with the
/// part to show at `at` in it.
#[derive(Clone, Copy, Debug, Default)]
struct Layout {
    stride: usize,
    tall: usize,
    at: (usize, usize),
    size: (usize, usize),
}

/// The memory a picture comes in, used over and over.
struct Output {
    sample: IMFSample,
    buffer: IMFMediaBuffer,
    size: u32,
    /// Handed out, and not to be written to until the next one's asked for.
    locked: bool,
}

impl Output {
    fn unlock(&mut self) {
        if std::mem::take(&mut self.locked) {
            // SAFETY: locked by `Decoder::next`, whose picture is gone.
            let _ = unsafe { self.buffer.Unlock() };
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.unlock();
    }
}

/// See [`super::Decoder`].
pub struct Decoder {
    // (Let go of in this order: all that Media Foundation made, then Media Foundation.)
    transform: IMFTransform,
    output: Option<Output>,
    running: Running,
    layout: Layout,
    /// The times of the pictures inside: as Media Foundation counts them (100 ns), and exact.
    times: Vec<(i64, f64)>,
    /// Pictures sent since the last one came out.
    silent: u32,
}

impl Decoder {
    pub fn new(params: &[u8]) -> anyhow::Result<Self> {
        let running = Running::start()?;
        // SAFETY: COM runs on this thread, and every object passed is alive.
        unsafe {
            let transform: IMFTransform = CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER).context("no H.264 decoder")?;
            // Before anything else, or it's too late. One that doesn't take them still works.
            // Low latency: each picture as soon as it can show. Otherwise it decodes several
            // side by side, twice as fast again, but holds back some 18: while a song goes on
            // that's as long as a slow connection takes to get ahead by them, which can be
            // seconds without a picture.
            if let Err(e) = transform.GetAttributes().and_then(|a| {
                a.SetUINT32(&MF_LOW_LATENCY, 1)?;
                a.SetUINT32(&CODECAPI_AVDecNumWorkerThreads, threads() as u32)
            }) {
                log::info!("video: Windows' decoder decodes its own way: {e}");
            }
            let input: IMFMediaType = running.functions.make(|at| (running.functions.media_type)(at))?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            transform.SetInputType(0, &input, 0).context("H.264 turned down")?;
            // Before `decoder`, which stops Media Foundation if it's dropped below.
            drop(input);
            let mut decoder = Self { transform, output: None, running, layout: Layout::default(), times: Vec::new(), silent: 0 };
            decoder.lay_out()?;
            decoder.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            // By themselves: in front of the first picture's bytes they'd take its time from
            // it where those start with a delimiter, as in HLS segments.
            if !params.is_empty() {
                decoder.put(params, None)?;
            }
            Ok(decoder)
        }
    }

    /// Asks for pictures as their light, then each colour, as OpenH264 has them, and notes
    /// how they come. Again once the stream has said how big they are, and if that changes.
    fn lay_out(&mut self) -> anyhow::Result<()> {
        self.output = None;
        // SAFETY: every object passed is alive, and `area` is as big as said.
        unsafe {
            for n in 0.. {
                let kind = self.transform.GetOutputAvailableType(0, n).context("no pictures it can make are of use")?;
                if kind.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_IYUV {
                    continue;
                }
                self.transform.SetOutputType(0, &kind, 0)?;
                let size = kind.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (w, h) = ((size >> 32) as usize, size as u32 as usize);
                // (Below zero for rows from the bottom up, which these never are.)
                let stride = kind.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w, |s| usize::try_from(s as i32).unwrap_or(0));
                let mut area = MFVideoArea::default();
                let bytes = std::slice::from_raw_parts_mut(std::ptr::from_mut(&mut area).cast::<u8>(), size_of::<MFVideoArea>());
                let cut = kind.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, bytes, None).is_ok();
                let (at, size) = if cut { ((area.OffsetX.value as usize, area.OffsetY.value as usize), (area.Area.cx as usize, area.Area.cy as usize)) } else { ((0, 0), (w, h)) };
                anyhow::ensure!(stride >= w && at.0 + size.0 <= w && at.1 + size.1 <= h, "pictures laid out in a way it can't be: {w}x{h}, {stride} a row, {size:?} at {at:?}");
                self.layout = Layout { stride, tall: h, at, size };
                return Ok(());
            }
        }
        unreachable!("the types run out before the numbers do")
    }

    pub fn go_on<B>(&mut self, next: Option<(&[u8], f64)>, mut each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> anyhow::Result<ControlFlow<B>> {
        match next {
            Some((picture, pts)) => self.send(picture, pts)?,
            None => self.drain()?,
        }
        while let Some((picture, pts)) = self.next()? {
            if let ControlFlow::Break(b) = each(picture, pts) {
                return Ok(ControlFlow::Break(b));
            }
        }
        Ok(ControlFlow::Continue(()))
    }

    fn send(&mut self, picture: &[u8], pts: f64) -> anyhow::Result<()> {
        self.silent += 1;
        anyhow::ensure!(self.silent <= SILENT, "nothing came of the last {SILENT} pictures");
        let time = (pts * 1e7).round() as i64;
        self.times.push((time, pts));
        self.put(picture, Some(time))
    }

    /// Puts bytes in, a picture's with its time.
    fn put(&mut self, bytes: &[u8], time: Option<i64>) -> anyhow::Result<()> {
        let size = u32::try_from(bytes.len())?;
        // SAFETY: the buffer is as long as `bytes`, and only ours while it's locked.
        unsafe {
            let buffer = self.running.functions.buffer(size)?;
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(size)?;
            let sample = self.running.functions.sample(&buffer)?;
            if let Some(time) = time {
                sample.SetSampleTime(time)?;
            }
            Ok(self.transform.ProcessInput(0, &sample, 0)?)
        }
    }

    /// The next finished picture, until there's none left without more bytes.
    fn next(&mut self) -> anyhow::Result<Option<(Planes<'_>, f64)>> {
        // SAFETY: every object passed is alive; the buffer stays locked for as long as the
        // picture borrows this decoder, and is as long as it says.
        unsafe {
            loop {
                let size = self.transform.GetOutputStreamInfo(0)?.cbSize;
                if self.output.as_ref().is_none_or(|o| o.size < size) {
                    let buffer = self.running.functions.buffer(size)?;
                    self.output = Some(Output { sample: self.running.functions.sample(&buffer)?, buffer, size, locked: false });
                }
                let output = self.output.as_mut().expect("just made");
                output.unlock();
                output.buffer.SetCurrentLength(0)?;
                let mut filled = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(Some(output.sample.clone())), ..Default::default() }];
                let made = self.transform.ProcessOutput(0, &mut filled, &mut 0);
                let [filled] = &mut filled;
                ManuallyDrop::drop(&mut filled.pSample);
                ManuallyDrop::drop(&mut filled.pEvents);
                match made {
                    Ok(()) => break,
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.lay_out()?,
                    Err(e) => return Err(e.into()),
                }
            }
            self.silent = 0;
            let output = self.output.as_mut().expect("just filled");
            let time = output.sample.GetSampleTime()?;
            let pts = self.times.iter().find(|t| t.0 == time).context("a picture lost its time")?.1;
            self.times.retain(|t| t.0 > time);
            let (mut from, mut length) = (std::ptr::null_mut(), 0);
            output.buffer.Lock(&mut from, None, Some(&mut length))?;
            output.locked = true;
            let bytes = std::slice::from_raw_parts(from, length as usize);
            Ok(Some((self.layout.planes(bytes).context("a picture cut short")?, pts)))
        }
    }

    fn drain(&mut self) -> anyhow::Result<()> {
        // SAFETY: the transform is alive.
        unsafe {
            self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
            self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        }
        Ok(())
    }
}

impl Layout {
    /// The picture in `bytes`: the light, then the two colours at half the size each way.
    fn planes(self, bytes: &[u8]) -> Option<Planes<'_>> {
        let Self { stride, tall, at: (x, y), size } = self;
        let half = stride / 2;
        let (light, colors) = bytes.split_at_checked(stride * tall)?;
        let (u, v) = colors.split_at_checked(half * (tall / 2))?;
        let skip = y / 2 * half + x / 2;
        Some(Planes { size, y: light.get(y * stride + x..)?, u: u.get(skip..)?, v: v.get(..half * (tall / 2))?.get(skip..)?, strides: (stride, half, half) })
    }
}
