//! The page's thread: the browser, its visual over the game's picture, and what goes in and out.

use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2CompositionControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{E_POINTER, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, IsWindow, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    TranslateMessage, WINDOW_EX_STYLE, WM_APP, WS_POPUP,
};
use windows_core::{Interface, PCWSTR, PWSTR, w};

use crate::{Areas, Heard, Key, Place, Setup, Tell, files, keys};

/// Wakes the thread: something was told.
const WAKE: u32 = WM_APP + 7;

/// The most characters of one message of the page.
const LONGEST: usize = 64 * 1024;

const ARGUMENTS: PCWSTR = w!(
    "--disable-background-networking --disable-component-update --disable-features=msSmartScreenProtection,msWebOOUI,msPdfOOUI --host-resolver-rules=\"MAP * ~NOTFOUND\" --autoplay-policy=no-user-gesture-required"
);

pub struct Phone {
    tx: Sender<Tell>,
    rx: Receiver<Heard>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
    areas: Mutex<Areas>,
}

impl Phone {
    /// Starts the thread; the page is loaded there, out of sight.
    pub fn start(setup: Setup) -> Result<Phone, String> {
        if !setup.page.join("index.html").is_file() {
            return Err(format!("no page in {}", setup.page.display()));
        }
        let (tx, told) = channel();
        let (say, rx) = channel();
        let (id_tx, id_rx) = channel();
        let thread = std::thread::Builder::new()
            .name("7th-phone".into())
            .spawn(move || {
                // SAFETY: reads this thread's id; the peek makes its message queue, so that it can be woken.
                unsafe {
                    let mut msg = MSG::default();
                    let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                    let _ = id_tx.send(GetCurrentThreadId());
                }
                if let Err(e) = run(&setup, &told, &say) {
                    let _ = say.send(Heard::Failed(e));
                }
            })
            .map_err(|e| e.to_string())?;
        let thread_id = id_rx.recv().map_err(|e| e.to_string())?;
        Ok(Phone { tx, rx, thread_id, thread: Some(thread), areas: Mutex::default() })
    }

    /// `false` once the thread is gone.
    pub fn tell(&self, what: Tell) -> bool {
        if let Tell::Show(on) = what {
            self.areas().show(on);
        }
        // SAFETY: posts a message to a thread of ours, or to none.
        self.tx.send(what).is_ok() && unsafe { PostThreadMessageW(self.thread_id, WAKE, WPARAM(0), LPARAM(0)) }.is_ok()
    }

    /// What the page said next, but for which parts of the window are its own.
    pub fn heard(&self) -> Option<Heard> {
        self.rx.try_iter().find(|h| !matches!(h, Heard::Said(s) if self.areas().hears(s)))
    }

    /// For a page that has the whole window: whether the pointer is its own there (then it is told
    /// [`Tell::Pointer`], else [`Tell::PointerGone`]). A drag stays whose it began.
    pub fn wants(&self, x: i32, y: i32, down: bool) -> bool {
        self.areas().wants(x, y, down)
    }

    /// Whether one of its fields has the keyboard.
    pub fn typing(&self) -> bool {
        self.areas().typing()
    }

    fn areas(&self) -> std::sync::MutexGuard<'_, Areas> {
        self.areas.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.tell(Tell::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matches the thread's CoInitializeEx.
        unsafe { CoUninitialize() }
    }
}

/// A window of ours that the browser takes for its parent, so that the game's own stays apart from
/// it. A message-only one: a click on the page gives its parent the focus, and any other window
/// would then come before the game's.
struct Parent(HWND);

impl Drop for Parent {
    fn drop(&mut self) {
        // SAFETY: made by this thread.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

fn run(setup: &Setup, told: &Receiver<Tell>, say: &Sender<Heard>) -> Result<(), String> {
    // SAFETY: this thread's own apartment, left when it ends.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }.map_err(|e| e.to_string())?;
    let _apartment = Apartment;
    // SAFETY: a window of a system class.
    let parent = unsafe {
        let module = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 16, 16, Some(HWND_MESSAGE), None, Some(module.into()), None)
    }
    .map(Parent)
    .map_err(|e| e.to_string())?;
    let game = HWND(setup.window as *mut _);
    let mut view = View::open(parent.0, game, setup, say).map_err(|e| e.to_string())?;
    let mut msg = MSG::default();
    loop {
        for what in told.try_iter() {
            if what == Tell::Stop {
                return Ok(());
            }
            let input = matches!(what, Tell::Pointer { .. } | Tell::PointerGone | Tell::Wheel(_) | Tell::Key(..) | Tell::Text(_));
            match view.told(what) {
                Err(e) if input => tracing::debug!("phone: an input was not taken: {e}"),
                done => done.map_err(|e| e.to_string())?,
            }
        }
        // SAFETY: this thread's messages; ends with the game's window.
        unsafe {
            if !IsWindow(Some(game)).as_bool() || GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                return Ok(());
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn environment(profile: &Path) -> Result<ICoreWebView2Environment3, webview2_com::Error> {
    let profile = wide(&profile.to_string_lossy());
    let options: ICoreWebView2EnvironmentOptions = {
        let o = CoreWebView2EnvironmentOptions::default();
        // SAFETY: a constant string, copied by the options.
        unsafe { o.set_additional_browser_arguments(ARGUMENTS.to_string().unwrap_or_default()) };
        o.into()
    };
    let (tx, rx) = channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |done| {
            // SAFETY: the strings and the options live through the call.
            unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), PCWSTR(profile.as_ptr()), &options, &done) }
                .map_err(Into::into)
        }),
        Box::new(move |status, made| {
            status?;
            let _ = tx.send(made);
            Ok(())
        }),
    )?;
    let made = rx.recv().ok().flatten().ok_or_else(|| windows_core::Error::from(E_POINTER))?;
    Ok(made.cast()?)
}

struct View {
    device: IDCompositionDevice,
    target: IDCompositionTarget,
    visual: IDCompositionVisual,
    controller: ICoreWebView2Controller,
    composition: ICoreWebView2CompositionController,
    core: ICoreWebView2,
    place: Place,
    window: (i32, i32),
    shown: bool,
    /// The pointer's last place on the page.
    pointer: Option<POINT>,
    down: bool,
}

impl View {
    fn open(parent: HWND, game: HWND, setup: &Setup, say: &Sender<Heard>) -> Result<View, webview2_com::Error> {
        let env = environment(&setup.profile)?;
        let (tx, rx) = channel();
        let maker = env.clone();
        CreateCoreWebView2CompositionControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |done| {
                // SAFETY: this thread's window.
                unsafe { maker.CreateCoreWebView2CompositionController(parent, &done) }.map_err(Into::into)
            }),
            Box::new(move |status, made| {
                status?;
                let _ = tx.send(made);
                Ok(())
            }),
        )?;
        let composition = rx.recv().ok().flatten().ok_or_else(|| windows_core::Error::from(E_POINTER))?;
        // SAFETY: COM calls on this thread's own objects; `game` is a window of this process, only
        // given a visual above its picture.
        unsafe {
            let controller: ICoreWebView2Controller = composition.cast()?;
            controller.SetIsVisible(false)?;
            if let Ok(c) = controller.cast::<ICoreWebView2Controller3>() {
                // One pixel of the page is one of the screen.
                c.SetShouldDetectMonitorScaleChanges(false)?;
                c.SetRasterizationScale(1.0)?;
                c.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
            }
            controller
                .cast::<ICoreWebView2Controller2>()?
                .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 0, R: 0, G: 0, B: 0 })?;
            let device: IDCompositionDevice = DCompositionCreateDevice(None::<&IDXGIDevice>)?;
            // A window has two places for visuals, both over its picture: the phone's is the upper.
            let target = device.CreateTargetForHwnd(game, setup.place == Place::Corner)?;
            let visual = device.CreateVisual()?;
            composition.SetRootVisualTarget(&visual)?;
            device.Commit()?;
            let core = controller.CoreWebView2()?;
            close_off(&core, &env.cast()?, setup, say)?;
            let view = View {
                device,
                target,
                visual,
                controller,
                composition,
                core,
                place: setup.place,
                window: (0, 0),
                shown: false,
                pointer: None,
                down: false,
            };
            // The page takes itself for the one in front, though the keyboard stays the game's.
            view.protocol("Emulation.setFocusEmulationEnabled", r#"{"enabled":true}"#)?;
            let address = wide(files::ROOT);
            view.core.Navigate(PCWSTR(address.as_ptr()))?;
            Ok(view)
        }
    }

    /// One command of the browser's own protocol.
    fn protocol(&self, method: &str, parameters: &str) -> windows_core::Result<()> {
        let (method, parameters) = (wide(method), wide(parameters));
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        // SAFETY: the strings live through the call.
        unsafe { self.core.CallDevToolsProtocolMethod(PCWSTR(method.as_ptr()), PCWSTR(parameters.as_ptr()), &done) }
    }

    fn told(&mut self, what: Tell) -> windows_core::Result<()> {
        match what {
            Tell::Window(w, h) if (w, h) != self.window && w > 0 && h > 0 => {
                self.window = (w, h);
                let (left, top, wide, high) = self.place.of(self.window);
                // SAFETY: this thread's objects.
                unsafe {
                    self.controller.SetBounds(RECT { left: 0, top: 0, right: wide, bottom: high })?;
                    self.visual.SetOffsetX2(left as f32)?;
                    self.visual.SetOffsetY2(top as f32)?;
                    self.device.Commit()
                }
            }
            Tell::Window(..) | Tell::Stop => Ok(()),
            Tell::Show(on) => self.show(on),
            Tell::Pointer { x, y, down } => self.pointer(x, y, down),
            Tell::PointerGone => self.pointer_gone(),
            Tell::Wheel(notches) => {
                let Some(at) = self.pointer else { return Ok(()) };
                self.mouse(COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, (notches.clamp(-20, 20) * 120) as u32, at)
            }
            Tell::Key(key, down) => self.key(key, down),
            Tell::Text(s) => self.protocol("Input.insertText", &keys::text(&s)),
            Tell::Say(json) => {
                let json = wide(&json);
                // SAFETY: the string lives through the call. A message that is not JSON is dropped.
                if let Err(e) = unsafe { self.core.PostWebMessageAsJson(PCWSTR(json.as_ptr())) } {
                    tracing::warn!("phone: a message did not reach the page: {e}");
                }
                Ok(())
            }
        }
    }

    fn show(&mut self, on: bool) -> windows_core::Result<()> {
        if on == self.shown {
            return Ok(());
        }
        self.shown = on;
        // SAFETY: this thread's objects. Off the screen the visual leaves the window: the game's
        // picture goes to the screen as if there were no page.
        unsafe {
            if on {
                self.controller.SetIsVisible(true)?;
                self.target.SetRoot(&self.visual)?;
                self.device.Commit()
            } else {
                self.pointer_gone()?;
                self.target.SetRoot(None)?;
                self.device.Commit()?;
                self.controller.SetIsVisible(false)
            }
        }
    }

    fn mouse(&self, kind: COREWEBVIEW2_MOUSE_EVENT_KIND, data: u32, at: POINT) -> windows_core::Result<()> {
        let held =
            if self.down { COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON } else { COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE };
        // SAFETY: this thread's object.
        unsafe { self.composition.SendMouseInput(kind, held, data, at) }
    }

    fn pointer(&mut self, x: i32, y: i32, down: bool) -> windows_core::Result<()> {
        let (left, top, wide, high) = self.place.of(self.window);
        let at = POINT { x: x - left, y: y - top };
        let inside = at.x >= 0 && at.y >= 0 && at.x < wide && at.y < high;
        // A drag goes on outside.
        if !self.shown || (!inside && !self.down) {
            return self.pointer_gone();
        }
        if self.pointer != Some(at) {
            self.pointer = Some(at);
            self.mouse(COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, 0, at)?;
        }
        if down != self.down {
            self.down = down;
            let kind = if down { COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN } else { COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP };
            self.mouse(kind, 0, at)?;
        }
        Ok(())
    }

    fn pointer_gone(&mut self) -> windows_core::Result<()> {
        if self.pointer.take().is_none() {
            return Ok(());
        }
        if std::mem::take(&mut self.down) {
            self.mouse(COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP, 0, POINT { x: -1, y: -1 })?;
        }
        // It takes no place.
        self.mouse(COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE, 0, POINT::default())
    }

    fn key(&self, key: Key, down: bool) -> windows_core::Result<()> {
        self.protocol("Input.dispatchKeyEvent", &key.event(down))
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: this thread's objects, let go in the order they were tied.
        unsafe {
            let _ = self.target.SetRoot(None);
            let _ = self.device.Commit();
            let _ = self.composition.SetRootVisualTarget(None);
            let _ = self.controller.Close();
        }
    }
}

/// The page keeps to itself: its files, its messages, nothing else.
///
/// # Safety
/// On the thread that made `core`.
unsafe fn close_off(
    core: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    setup: &Setup,
    say: &Sender<Heard>,
) -> windows_core::Result<()> {
    // SAFETY: the caller's promise; every handler runs on this thread.
    unsafe {
        let settings = core.Settings()?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        if let Ok(s) = settings.cast::<ICoreWebView2Settings3>() {
            s.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(s) = settings.cast::<ICoreWebView2Settings4>() {
            s.SetIsPasswordAutosaveEnabled(false)?;
            s.SetIsGeneralAutofillEnabled(false)?;
        }
        let mut token = 0;
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(|_, a| {
                let Some(a) = a else { return Ok(()) };
                let mut to = PWSTR::null();
                a.Uri(&mut to)?;
                a.SetCancel(take_pwstr(to) != files::ROOT)
            })),
            &mut token,
        )?;
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, a| a.map_or(Ok(()), |a| a.SetHandled(true)))),
            &mut token,
        )?;
        core.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, a| {
                a.map_or(Ok(()), |a| a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY))
            })),
            &mut token,
        )?;
        let failed = say.clone();
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, a| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(a) = a {
                    a.ProcessFailedKind(&mut kind)?;
                }
                // Its helpers start again by themselves.
                if matches!(
                    kind,
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                ) {
                    let _ = failed.send(Heard::Failed(format!("the browser stopped (kind {})", kind.0)));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let said = say.clone();
        core.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let mut text = PWSTR::null();
                if a.TryGetWebMessageAsString(&mut text).is_ok() {
                    let text = take_pwstr(text);
                    if text.len() <= LONGEST {
                        let _ = said.send(Heard::Said(text));
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        let (env, folder) = (env.clone(), setup.page.clone());
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let request = a.Request()?;
                let (mut to, mut method) = (PWSTR::null(), PWSTR::null());
                request.Uri(&mut to)?;
                request.Method(&mut method)?;
                let (to, method) = (take_pwstr(to), take_pwstr(method));
                if to.starts_with("data:") || to.starts_with("blob:") {
                    return Ok(());
                }
                let answer = match files::read(&folder, &method, &to) {
                    Some((bytes, kind)) => {
                        let body = SHCreateMemStream(Some(&bytes));
                        let headers = wide(&files::headers(kind));
                        env.CreateWebResourceResponse(body.as_ref(), 200, w!("OK"), PCWSTR(headers.as_ptr()))?
                    }
                    None => {
                        tracing::warn!("phone: the page asked for {} and was refused", to.chars().take(120).collect::<String>());
                        env.CreateWebResourceResponse(None, 404, w!("Not Found"), PCWSTR::null())?
                    }
                };
                a.SetResponse(&answer)
            })),
            &mut token,
        )
    }
}
