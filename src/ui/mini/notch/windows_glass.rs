//! A native Composition backdrop behind the painted player, separate from OpenGL.
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_HOSTBACKDROPBRUSH, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, MA_NOACTIVATE, RegisterClassW,
    IsIconic, IsWindowVisible, SIZE_MINIMIZED, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
    WM_DESTROY, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_SHOWWINDOW, WM_SIZE, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use super::Region;

#[derive(Default)]
pub(super) struct Glass {
    hwnd: Option<HWND>,
    material: Option<composition::Material>,
    failed: bool,
    next_preferences: Option<Instant>,
    enabled: bool,
    block: Option<&'static str>,
    no_gpu: bool,
    placed: Option<(i32, i32, i32, i32)>,
}

impl Glass {
    pub(super) fn hide(&mut self) {
        if let Some(hwnd) = self.hwnd {
            // SAFETY: this helper belongs to the same UI thread as the player.
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
        self.placed = None;
        crate::backdrop::set_floating_glass(false);
    }

    pub(super) fn sync(&mut self, player: HWND, region: Region) {
        // SAFETY: the player's HWND is live on this UI thread.
        if unsafe { IsIconic(player).as_bool() || !IsWindowVisible(player).as_bool() } {
            self.hide();
            return;
        }
        let now = Instant::now();
        if self.next_preferences.is_none_or(|next| now >= next) {
            let block = crate::backdrop::transparency_block();
            if block != self.block {
                self.block = block;
                if let Some(reason) = block {
                    log::warn!("top-edge mini player: glass is off ({reason})");
                }
            }
            let no_gpu = !crate::backdrop::hardware_gpu_available();
            if no_gpu && !self.no_gpu {
                self.no_gpu = true;
                log::info!("top-edge mini player: no hardware GPU to blur with; the glass surface is skipped and the pill stays translucent");
            }
            self.enabled = block.is_none() && !no_gpu;
            self.next_preferences = Some(now + Duration::from_millis(500));
        }
        if !self.enabled || self.failed {
            self.hide();
            return;
        }
        let hwnd = match self.hwnd {
            Some(hwnd) => hwnd,
            None => match create(player) {
                Ok((hwnd, material)) => {
                    self.hwnd = Some(hwnd);
                    self.material = Some(material);
                    log::info!("top-edge mini player: the glass surface is live");
                    hwnd
                }
                Err(error) => {
                    self.failed = true;
                    log::warn!("top-edge mini player: couldn't create the glass surface: {error}");
                    self.hide();
                    return;
                }
            },
        };
        let mut origin = POINT { x: region.left, y: region.top };
        // SAFETY: the player is live and the output is correctly sized.
        if !unsafe { ClientToScreen(player, &mut origin) }.as_bool() {
            self.hide();
            return;
        }
        let bounds = (origin.x, origin.y, region.right - region.left, region.bottom - region.top);
        if let Some(material) = self.material.as_mut()
            && let Err(error) = material.resize(bounds.2, bounds.3, region.radius)
        {
            log::warn!("top-edge mini player: couldn't update the Composition backdrop: {error}");
            self.hide();
            return;
        }
        // The native callback can hide it while the app stops painting in the tray.
        if self.placed != Some(bounds) || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            // The compositor clips the blur to the exact rounded surface. Keeping it
            // behind the OpenGL canvas avoids replacing egui's rendering pipeline.
            // SAFETY: both windows belong to this thread; the helper never takes focus.
            if let Err(error) = unsafe {
                SetWindowPos(hwnd, Some(player), bounds.0, bounds.1, bounds.2, bounds.3, SWP_NOACTIVATE | SWP_SHOWWINDOW)
            } {
                log::warn!("top-edge mini player: couldn't place the glass surface: {error}");
                self.hide();
                return;
            }
            if self.placed.is_none() {
                log::info!("top-edge mini player: glass bounds: {}, {} ({} x {} pixels)", bounds.0, bounds.1, bounds.2, bounds.3);
            }
            self.placed = Some(bounds);
        }
        crate::backdrop::set_floating_glass(true);
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        self.material.take();
        if let Some(hwnd) = self.hwnd {
            // SAFETY: the helper is destroyed on the thread that created it.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
    }
}

fn create(player: HWND) -> windows::core::Result<(HWND, composition::Material)> {
    static CLASS: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    // SAFETY: the process module stays loaded for the helper's lifetime.
    let instance = HINSTANCE(unsafe { GetModuleHandleW(None)? }.0);
    let class = CLASS.get_or_init(|| {
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: w!("YtmFloatingGlass"),
            ..Default::default()
        };
        // SAFETY: the callback has process lifetime and the class name is static.
        unsafe { RegisterClassW(&class) }
    });
    if *class == 0 {
        return Err(windows::core::Error::from_thread());
    }
    // SAFETY: the registered class and callback outlive this unowned, non-activating
    // helper. It is deliberately not owned by the player: owned windows stay above it.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
            w!("YtmFloatingGlass"), w!(""), WS_POPUP,
            0, 0, 1, 1, None, None, Some(instance), None,
        )?
    };
    let host_backdrop = windows::core::BOOL::from(true);
    let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    // SAFETY: the window was created here; DWM reads these correctly sized values.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const host_backdrop).cast(), size_of_val(&host_backdrop) as u32);
    }
    let material = match composition::Material::new(hwnd) {
        Ok(material) => material,
        Err(error) => {
            // SAFETY: the helper has not been shown or handed to the player yet.
            let _ = unsafe { DestroyWindow(hwnd) };
            return Err(error);
        }
    };
    // SAFETY: the callback has process lifetime; its data is the live helper HWND.
    if !unsafe { SetWindowSubclass(player, Some(player_message), 0, hwnd.0 as usize) }.as_bool() {
        let _ = unsafe { DestroyWindow(hwnd) };
        return Err(windows::core::Error::from_thread());
    }
    Ok((hwnd, material))
}

unsafe extern "system" fn player_message(player: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _: usize, data: usize) -> LRESULT {
    // Native minimize/hide messages still arrive when eframe no longer paints.
    if message == WM_DESTROY || message == WM_SHOWWINDOW && wparam.0 == 0
        || message == WM_SIZE && wparam.0 == SIZE_MINIMIZED as usize
    {
        // SAFETY: data is the helper window belonging to this player's UI thread.
        let _ = unsafe { ShowWindow(HWND(data as *mut _), SW_HIDE) };
    }
    // SAFETY: preserve the app's other subclasses and normal event handling.
    unsafe { DefSubclassProc(player, message, wparam, lparam) }
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // The compositor paints this window; a GDI background would cover the blur.
        WM_ERASEBKGND => LRESULT(1),
        // SAFETY: unhandled messages retain the normal native window behavior.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

mod composition {
    //! A rounded, live desktop backdrop rendered by Windows Composition.
    use std::cell::RefCell;
    use std::sync::RwLock;
    use windows::core::{implement, Interface, GUID, HSTRING, PCWSTR};
    use windows::Foundation::{IPropertyValue, PropertyValue};
    use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
    use windows::System::{DispatcherQueue, DispatcherQueueController};
    use windows::UI::Composition::Desktop::DesktopWindowTarget;
    use windows::UI::Composition::{CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
    use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_POINTER, HWND};
    use windows::Win32::Graphics::Direct2D::{CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation};
    use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
    use windows::Win32::System::WinRT::Graphics::Direct2D::{IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT};
    use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};

    // A single immutable effect-node adapter lets Composition consume native D2D effects
    // without a rendering framework dependency. Property order follows each D2D CLSID.
    #[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
    struct EffectNode {
        id: GUID,
        name: RwLock<HSTRING>,
        values: Vec<IPropertyValue>,
        names: &'static [&'static str],
        input: IGraphicsEffectSource,
    }

    impl EffectNode {
        fn graph(id: GUID, values: Vec<IPropertyValue>, names: &'static [&'static str], input: IGraphicsEffectSource) -> IGraphicsEffect {
            Self { id, name: RwLock::new(HSTRING::new()), values, names, input }.into()
        }
    }

    impl IGraphicsEffectSource_Impl for EffectNode_Impl {}

    impl IGraphicsEffect_Impl for EffectNode_Impl {
        fn Name(&self) -> windows::core::Result<HSTRING> {
            self.name.read().map(|name| name.clone()).map_err(|_| E_FAIL.into())
        }

        fn SetName(&self, value: &HSTRING) -> windows::core::Result<()> {
            *self.name.write().map_err(|_| windows::core::Error::from(E_FAIL))? = value.clone();
            Ok(())
        }
    }

    impl IGraphicsEffectD2D1Interop_Impl for EffectNode_Impl {
        fn GetEffectId(&self) -> windows::core::Result<GUID> {
            Ok(self.id)
        }

        fn GetNamedPropertyMapping(&self, name: &PCWSTR, index: *mut u32, mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> windows::core::Result<()> {
            if name.is_null() || index.is_null() || mapping.is_null() {
                return Err(E_POINTER.into());
            }
            // SAFETY: the caller supplies a terminated property name and valid out-pointers.
            let name = unsafe { name.to_string()? };
            let slot = self.names.iter().position(|candidate| *candidate == name).ok_or_else(|| windows::core::Error::from(E_INVALIDARG))?;
            unsafe {
                *index = slot as u32;
                *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
            }
            Ok(())
        }

        fn GetPropertyCount(&self) -> windows::core::Result<u32> {
            Ok(self.values.len() as u32)
        }

        fn GetProperty(&self, index: u32) -> windows::core::Result<IPropertyValue> {
            self.values.get(index as usize).cloned().ok_or_else(|| E_INVALIDARG.into())
        }

        fn GetSourceCount(&self) -> windows::core::Result<u32> {
            Ok(1)
        }

        fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
            (index == 0).then(|| self.input.clone()).ok_or_else(|| E_INVALIDARG.into())
        }
    }

    thread_local! {
        // The compositor uses the UI event loop. Keep its queue alive for that thread.
        static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
    }

    fn ensure_queue() -> windows::core::Result<()> {
        QUEUE.with_borrow_mut(|queue| {
            if queue.is_none() && DispatcherQueue::GetForCurrentThread().is_err() {
                let options = DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                };
                // SAFETY: creates a queue for this UI thread, using its existing COM apartment.
                *queue = Some(unsafe { CreateDispatcherQueueController(options)? });
            }
            Ok(())
        })
    }

    pub(super) struct Material {
        compositor: Compositor,
        target: DesktopWindowTarget,
        visual: SpriteVisual,
        clip: CompositionRoundedRectangleGeometry,
        last_size: Option<(i32, i32, i32)>,
    }

    impl Material {
        pub(super) fn new(hwnd: HWND) -> windows::core::Result<Self> {
            ensure_queue()?;
            let compositor = Compositor::new()?;
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            // SAFETY: the helper HWND belongs to this thread and has no other composition target.
            let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? };
            let parameter = CompositionEffectSourceParameter::Create(&HSTRING::from("desktop"))?;
            let blur = EffectNode::graph(
                CLSID_D2D1GaussianBlur,
                vec![
                    PropertyValue::CreateSingle(4.5)?.cast()?,
                    PropertyValue::CreateUInt32(1)?.cast()?,
                    PropertyValue::CreateUInt32(1)?.cast()?,
                ],
                &["StandardDeviation", "Optimization", "BorderMode"],
                parameter.cast()?,
            );
            let effect = EffectNode::graph(
                CLSID_D2D1Saturation,
                vec![PropertyValue::CreateSingle(1.55)?.cast()?],
                &["Saturation"],
                blur.cast()?,
            );
            let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
            brush.SetSourceParameter(&HSTRING::from("desktop"), &compositor.CreateHostBackdropBrush()?)?;
            let visual = compositor.CreateSpriteVisual()?;
            visual.SetBrush(&brush)?;
            let clip = compositor.CreateRoundedRectangleGeometry()?;
            visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&clip)?)?;
            target.SetRoot(&visual)?;
            log::info!("top-edge mini player: Composition HostBackdrop Gaussian blur initialized (sigma 4.5, saturation 1.55)");
            Ok(Self { compositor, target, visual, clip, last_size: None })
        }

        pub(super) fn resize(&mut self, width: i32, height: i32, radius: i32) -> windows::core::Result<()> {
            if self.last_size == Some((width, height, radius)) {
                return Ok(());
            }
            let mut size = self.visual.Size()?;
            size.X = width.max(1) as f32;
            size.Y = height.max(1) as f32;
            self.visual.SetSize(size)?;
            self.clip.SetSize(size)?;
            let r = (radius.max(0) as f32).min(size.X / 2.0).min(size.Y / 2.0);
            let mut corners = size;
            corners.X = r;
            corners.Y = r;
            self.clip.SetCornerRadius(corners)?;
            self.last_size = Some((width, height, radius));
            Ok(())
        }
    }

    impl Drop for Material {
        fn drop(&mut self) {
            // Release the target before destroying/recreating its native helper window.
            let _ = self.target.Close();
            let _ = self.compositor.Close();
        }
    }
}
