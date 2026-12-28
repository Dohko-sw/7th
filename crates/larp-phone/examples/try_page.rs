//! Shows a page over a window of its own with a flip-model picture under it, off the desktop, does
//! what a script file says and writes pictures: `try_page <page folder> <script> <out folder>`.
//!
//! The script, one order a line: `size W H`, `full` (the page has the whole window), `beside FOLDER`
//! (that page in the phone's corner at the same time, shown), `show`, `hide`, `click X Y`, `move X Y`, `wheel N`,
//! `text ...`, `key NAME CODE`, `say JSON`, `wait MS`, `shot NAME`, `answer ROUTE JSON` (what the
//! page's request of that route is answered with; the others are answered with a failure).

#[cfg(windows)]
fn main() {
    imp::main()
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use larp_phone::{Heard, Key, Phone, Place, Setup, Tell};
    use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows_core::{Interface, w};

    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    struct Picture {
        context: ID3D11DeviceContext,
        chain: IDXGISwapChain1,
        view: ID3D11RenderTargetView,
        n: u32,
    }

    impl Picture {
        unsafe fn new(hwnd: HWND, w: i32, h: i32) -> Picture {
            unsafe {
                let (mut device, mut context) = (None, None);
                D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
                let device = device.unwrap();
                let factory: IDXGIFactory2 = CreateDXGIFactory1().unwrap();
                let desc = DXGI_SWAP_CHAIN_DESC1 {
                    Width: w as u32,
                    Height: h as u32,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 3,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    ..Default::default()
                };
                let chain = factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None).unwrap();
                let back: ID3D11Texture2D = chain.GetBuffer(0).unwrap();
                let mut view = None;
                device.CreateRenderTargetView(&back.cast::<ID3D11Resource>().unwrap(), None, Some(&mut view)).unwrap();
                Picture { context: context.unwrap(), chain, view: view.unwrap(), n: 0 }
            }
        }

        fn present(&mut self) {
            self.n += 1;
            let g = 0.35 + 0.05 * ((self.n % 60) as f32 / 60.0);
            unsafe {
                self.context.ClearRenderTargetView(&self.view, &[0.25, g, 0.5, 1.0]);
                self.chain.Present(1, DXGI_PRESENT(0)).unwrap();
            }
        }
    }

    unsafe fn shot(hwnd: HWND, (w, h): (i32, i32), file: &Path) {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bitmap.into());
            // 2: PW_RENDERFULLCONTENT, 1: PW_CLIENTONLY.
            let ok = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(3)).as_bool();
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut px = vec![0u8; (w * h * 4) as usize];
            GetDIBits(dc, bitmap, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
            let mut e = png::Encoder::new(std::fs::File::create(file).unwrap(), w as u32, h as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
            println!("shot {} ok={ok}", file.display());
        }
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().collect();
        let (page, script, out) = (PathBuf::from(&args[1]), std::fs::read_to_string(&args[2]).unwrap(), PathBuf::from(&args[3]));
        let mut size = (1280, 720);
        if let Some(l) = script.lines().find_map(|l| l.strip_prefix("size ")) {
            let mut n = l.split(' ').map(|n| n.parse().unwrap());
            size = (n.next().unwrap(), n.next().unwrap());
        }
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let module = GetModuleHandleW(None).unwrap();
            let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: w!("7th-try-page"), ..Default::default() };
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("7th-try-page"), w!("try"), WS_POPUP, -9000, 0, size.0, size.1, None, None, Some(module.into()), None).unwrap();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let mut picture = Picture::new(hwnd, size.0, size.1);
            let front = GetForegroundWindow();
            let mut last = front;
            let started = Instant::now();
            let full = script.lines().any(|l| l == "full");
            let phone = Phone::start(Setup { window: hwnd.0 as isize, page, profile: out.join("profile"), place: if full { Place::Full } else { Place::Corner } }).unwrap();
            phone.tell(Tell::Window(size.0, size.1));
            let beside = script.lines().find_map(|l| l.strip_prefix("beside ")).map(|page| {
                let p = Phone::start(Setup { window: hwnd.0 as isize, page: page.into(), profile: out.join("profile-beside"), place: Place::Corner }).unwrap();
                p.tell(Tell::Window(size.0, size.1));
                p.tell(Tell::Show(true));
                p
            });
            let mut answers: HashMap<String, String> = HashMap::new();
            let mut turn = |ms: u64, answers: &HashMap<String, String>| {
                let until = Instant::now() + Duration::from_millis(ms);
                loop {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                    picture.present();
                    let now = GetForegroundWindow();
                    if now != last {
                        last = now;
                        let mut name = [0u16; 64];
                        let n = GetClassNameW(now, &mut name) as usize;
                        let mut owner = 0;
                        GetWindowThreadProcessId(now, Some(&mut owner));
                        println!(
                            "[{:>5}] now in front: {} (ours {}, the picture's {})",
                            started.elapsed().as_millis(),
                            String::from_utf16_lossy(&name[..n]),
                            owner == std::process::id(),
                            now == hwnd
                        );
                    }
                    while let Some(h) = beside.as_ref().and_then(Phone::heard) {
                        println!("[{:>5}] beside: {}", started.elapsed().as_millis(), format!("{h:?}").chars().take(200).collect::<String>());
                    }
                    while let Some(h) = phone.heard() {
                        let Heard::Said(s) = h else {
                            println!("{h:?}");
                            std::process::exit(1);
                        };
                        println!("[{:>5}] page: {}", started.elapsed().as_millis(), s.chars().take(400).collect::<String>());
                        let v: serde_json::Value = serde_json::from_str(&s).unwrap_or_default();
                        if let (Some(n), Some(route)) = (v["n"].as_u64(), v["route"].as_str()) {
                            phone.tell(Tell::Say(match answers.get(route) {
                                Some(body) => format!(r#"{{"n":{n},"answer":{body}}}"#),
                                None => format!(r#"{{"n":{n},"error":"not enough money"}}"#),
                            }));
                        }
                    }
                    if Instant::now() >= until {
                        break;
                    }
                }
            };
            for line in script.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let (order, rest) = line.split_once(' ').unwrap_or((line, ""));
                let two = || {
                    let mut n = rest.split(' ').map(|n| n.parse::<i32>().unwrap());
                    (n.next().unwrap(), n.next().unwrap())
                };
                match order {
                    "size" | "full" | "beside" => {}
                    // The picture's window in front, as the game's is; `back` gives the place back.
                    "front" => println!("asked for the front: {}", SetForegroundWindow(hwnd).as_bool()),
                    "focus" => {
                        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                        GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, None), &mut info).unwrap();
                        println!("the picture's window: in front {}, active {}, with the keyboard {}", GetForegroundWindow() == hwnd, info.hwndActive == hwnd, info.hwndFocus == hwnd);
                    }
                    "back" => drop(SetForegroundWindow(front)),
                    "answer" => {
                        let (route, body) = rest.split_once(' ').unwrap();
                        let body = body.strip_prefix('@').map_or_else(|| body.to_string(), |f| std::fs::read_to_string(f).unwrap());
                        answers.insert(route.into(), body);
                    }
                    "show" => drop(phone.tell(Tell::Show(true))),
                    "hide" => drop(phone.tell(Tell::Show(false))),
                    "move" => {
                        let (x, y) = two();
                        phone.tell(Tell::Pointer { x, y, down: false });
                        println!("the page wants the pointer: {}, the keyboard: {}", phone.wants(x, y, false), phone.typing());
                    }
                    "click" => {
                        let (x, y) = two();
                        for down in [false, true, false] {
                            phone.tell(Tell::Pointer { x, y, down });
                            turn(40, &answers);
                        }
                    }
                    "drag" => {
                        let n: Vec<i32> = rest.split(' ').map(|n| n.parse().unwrap()).collect();
                        for i in 0..=12 {
                            let at = |a: i32, b: i32| a + (b - a) * i / 12;
                            phone.tell(Tell::Pointer { x: at(n[0], n[2]), y: at(n[1], n[3]), down: true });
                            turn(16, &answers);
                        }
                        phone.tell(Tell::Pointer { x: n[2], y: n[3], down: false });
                    }
                    "wheel" => drop(phone.tell(Tell::Wheel(rest.parse().unwrap()))),
                    "text" => drop(phone.tell(Tell::Text(rest.into()))),
                    "key" => {
                        let key = Key::of(u8::from_str_radix(rest, 16).unwrap()).unwrap();
                        phone.tell(Tell::Key(key, true));
                        phone.tell(Tell::Key(key, false));
                    }
                    "say" => {
                        let body = rest.strip_prefix('@').map_or_else(|| rest.to_string(), |f| std::fs::read_to_string(f).unwrap());
                        phone.tell(Tell::Say(body));
                    }
                    "wait" => turn(rest.parse().unwrap(), &answers),
                    "shot" => {
                        turn(60, &answers);
                        shot(hwnd, size, &out.join(format!("{rest}.png")));
                    }
                    other => panic!("{other}?"),
                }
                turn(20, &answers);
            }
            // The user's own switching aside, neither the window nor the browser may take the front.
            let now = GetForegroundWindow();
            let mut owner = 0;
            GetWindowThreadProcessId(now, Some(&mut owner));
            println!("in front: the same {}, ours {}", front == now, owner == std::process::id());
            drop(phone);
            println!("done in {} ms", started.elapsed().as_millis());
        }
    }
}
