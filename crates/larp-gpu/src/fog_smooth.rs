//! Evens out the title's fog and smoke right after its temporal reconstruction.
//!
//! The title traces one fog texel in four in a frame and takes the other three
//! from the frames before. Where the light or the camera moves, new and old
//! texels differ in a grid that repeats every four texels. Two passes of a
//! depth-aware five-tap filter (a row, then a column) remove that grid; what
//! stands in the fog keeps its edges. The history the title keeps for itself
//! is another texture and is left alone, and no shader key changes.
//!
//! After upstream PR 1403 (itself after PengVIn's fog.comp, GPL-3.0-or-later).
//! The filter is compiled here from the source below. On unless
//! `LARP_FOG_SMOOTHING=0`.

use super::*;

const LIGHT_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R32_UINT;
const CLEAR_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R10G10B10A2_UNORM;
/// Entries of the reconstruction's table (32 bytes each), of the whole-picture programs.
const DEPTH_ENTRY: u64 = 14;
const LIGHT_ENTRY: u64 = 21;
const CLEAR_ENTRY: u64 = 24;
/// The root slot of that table.
pub(crate) const TABLE: usize = 1;

static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
static BETWEEN: Mutex<Option<Arc<Between>>> = Mutex::new(None);

struct Between {
    size: [u32; 2],
    light: ID3D12Resource,
    clear: ID3D12Resource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bound {
    pub(crate) depth: usize,
    pub(crate) light: usize,
    pub(crate) clear: usize,
}

fn enabled_from(value: Option<&str>) -> bool {
    value.is_none_or(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| enabled_from(std::env::var("LARP_FOG_SMOOTHING").ok().as_deref()))
}

/// Dword offsets of depth, light and clear in the table, if `program` is the last of
/// the title's fog reconstruction passes (the classified one has a buffer before them).
pub(crate) fn table_dwords(program: &str) -> Option<[u64; 3]> {
    let moved = match program {
        "db967f7b25eba39a" | "e1a4af1d3785a7ab" => 0,
        "982f3cccd5c04294" => 1,
        _ => return None,
    };
    Some([DEPTH_ENTRY, LIGHT_ENTRY, CLEAR_ENTRY].map(|entry| (entry + moved) * 8))
}

/// The pass, once made on its own thread: no frame waits for the compiler.
fn pass(device: &ID3D12Device) -> Result<&'static Pass, &'static str> {
    static ASKED: AtomicBool = AtomicBool::new(false);
    if let Some(made) = PASS.get() {
        return made.as_ref().map_err(|_| "its pass was not made");
    }
    if !ASKED.swap(true, Relaxed) {
        let device = device.clone();
        let spawned = std::thread::Builder::new().name("larp-fog-pass".into()).spawn(move || {
            PASS.get_or_init(|| make(&device).inspect_err(|error| tracing::warn!(%error, "fog smoothing: its pass was not made")));
        });
        if spawned.is_err() {
            return Err("no thread to make its pass");
        }
    }
    Err(WAITING)
}

const WAITING: &str = "its pass is being made";

fn make(device: &ID3D12Device) -> Result<Pass, String> {
    compile_live_pass(device, SOURCE, s!("even"))
}

fn between(device: &ID3D12Device, size: [u32; 2]) -> Result<Arc<Between>, &'static str> {
    let mut held = BETWEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(between) = held.as_ref().filter(|between| between.size == size) {
        return Ok(between.clone());
    }
    let made = Between { size, light: output_as(device, size, LIGHT_FORMAT)?, clear: output_as(device, size, CLEAR_FORMAT)? };
    Ok(held.insert(Arc::new(made)).clone())
}

/// The size the three share and the depth's format to read it in.
fn fits(light: &D3D12_RESOURCE_DESC, clear: &D3D12_RESOURCE_DESC, depth: &D3D12_RESOURCE_DESC) -> Result<([u32; 2], DXGI_FORMAT), &'static str> {
    let size = [light.Width as u32, light.Height];
    let same = |d: &D3D12_RESOURCE_DESC| [d.Width as u32, d.Height] == size;
    if size.contains(&0) || !same(clear) || !same(depth) {
        return Err("its textures have different sizes");
    }
    if !matches!(light.Format, DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_UINT)
        || !matches!(clear.Format, DXGI_FORMAT_R10G10B10A2_TYPELESS | DXGI_FORMAT_R10G10B10A2_UNORM)
    {
        return Err("its textures have other formats");
    }
    let depth = match depth.Format {
        DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT | DXGI_FORMAT_D32_FLOAT => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
        _ => return Err("its depth has another format"),
    };
    Ok((size, depth))
}

/// Called right after the reconstruction's dispatch. True if commands of ours were
/// recorded: the list then has none of the title's state.
pub(crate) fn smooth(list: &HostList, bound: Bound) -> bool {
    static SAID: AtomicBool = AtomicBool::new(false);
    static MISSED: AtomicU64 = AtomicU64::new(0);
    match record(list, bound) {
        Ok(size) => {
            if !SAID.swap(true, Relaxed) {
                tracing::info!(width = size[0], height = size[1], "fog smoothing: the fog's four-texel grid is evened out");
            }
            true
        }
        Err(WAITING) => false,
        Err(why) => {
            let frames = MISSED.fetch_add(1, Relaxed) + 1;
            if frames.is_power_of_two() {
                tracing::warn!(frames, why, "fog smoothing: a frame's fog was left as the title made it");
            }
            false
        }
    }
}

fn record(list: &HostList, bound: Bound) -> Result<[u32; 2], &'static str> {
    if list.is_compute() {
        // Our textures rest in a state a compute list cannot name.
        return Err("the fog is on a compute list");
    }
    let device = &crate::host::host().ok_or("no device")?.device;
    let pass = pass(device)?;
    let [Some(light), Some(clear), Some(depth)] = Surface::get_many([bound.light, bound.clear, bound.depth]) else {
        return Err("a texture of it is gone");
    };
    let (size, depth_format) = fits(&light.desc(), &clear.desc(), &depth.desc())?;
    if !light.usable(size, true) || !clear.usable(size, true) || !light.usable(size, false) || !clear.usable(size, false) || !depth.usable(size, false) {
        return Err("a texture of it has another shape");
    }
    // The dispatch before this one wrote both, so in this list they are in a layout for that.
    let written = |s: &Surface| {
        list.layout_from(&s.host, 0, Some(barriers::LAYOUT_UNORDERED_ACCESS))
            .filter(|&layout| layout != barriers::LAYOUT_KEEP && barriers::holds(layout, barriers::ACCESS_UNORDERED_ACCESS))
            .ok_or("its layout is not known")
    };
    let layouts = [written(&light)?, written(&clear)?];
    let read = plane_layout(list, &depth, 0, Some(barriers::LAYOUT_SHADER_RESOURCE)).ok_or("its depth cannot be read here")?;
    let between = between(device, size)?;
    let mut leases = [
        private_heap(device, Table::Reset).map_err(|_| "no descriptors")?,
        private_heap(device, Table::Reset).map_err(|_| "no descriptors")?,
    ];
    let extent = size.map(u64::from);
    let views = |lease: &mut Lease, reads: [(&ID3D12Resource, Owner); 2], writes: [(&ID3D12Resource, Owner); 2]| {
        let slot = lease.get();
        for (i, ((texture, owner), format)) in reads.into_iter().zip([LIGHT_FORMAT, CLEAR_FORMAT]).enumerate() {
            slot.bind(device, i, Some(texture), format, extent, 0, false, Some(owner));
        }
        slot.bind(device, 2, Some(depth.texture()), depth_format, extent, 0, false, Some(identity(&depth.host)));
        for (i, ((texture, owner), format)) in writes.into_iter().zip([LIGHT_FORMAT, CLEAR_FORMAT]).enumerate() {
            slot.bind(device, 3 + i, Some(texture), format, extent, 0, true, Some(owner));
        }
    };
    let title = || [(light.texture(), identity(&light.host)), (clear.texture(), identity(&clear.host))];
    let ours = || [(&between.light, identity(&between)), (&between.clear, identity(&between))];
    views(&mut leases[0], title(), ours());
    views(&mut leases[1], ours(), title());
    let mut title_reads = Brackets::default();
    title_reads.add(&light, 0, layouts[0]);
    title_reads.add(&clear, 0, layouts[1]);
    let mut depth_read = Brackets::default();
    depth_read.add(&depth, 0, read);
    light.use_on(list, true);
    clear.use_on(list, true);
    depth.use_on(list, false);
    barriers::flush(list);
    list.mark_work();
    list.foreign(|| {
        let [row, column] = [[1u32, 0], [0, 1]];
        depth_read.emit(list, 0);
        title_reads.emit(list, 0);
        glass::dispatch(list, pass, leases[0].slot.as_ref().unwrap(), &row, size, &[&between.light, &between.clear]);
        title_reads.emit(list, 1);
        glass::dispatch(list, pass, leases[1].slot.as_ref().unwrap(), &column, size, &[]);
        depth_read.emit(list, 1);
    });
    list.hold(Box::new((leases, between)));
    Ok(size)
}

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=2,b0), DescriptorTable(SRV(t0,numDescriptors=3), UAV(u0,numDescriptors=2))"
cbuffer Constants : register(b0) { int2 along; };
Texture2D<uint> light : register(t0);
Texture2D<float4> clear_in : register(t1);
Texture2D<float> depths : register(t2);
RWTexture2D<uint> light_out : register(u0);
RWTexture2D<unorm float4> clear_out : register(u1);

static const float SHARES[5] = { 0.125, 0.25, 0.25, 0.25, 0.125 };
// How far a texel may be before or behind: a part of its distance, and at least (metres).
static const float FURTHER = 0.1;
static const float LEAST = 0.05;
// From here on it is the sky.
static const float SKY = 1e4;

// R9G9B9E5, as the title has it.
float3 unpacked(uint p) {
    return float3(uint3(p, p >> 9u, p >> 18u) & 511u) * asfloat(((p >> 27u) + 103u) << 23u);
}

uint packed(float3 c) {
    c = clamp(c, 0.0, 65408.0);
    float peak = max(asfloat(0x37800000u), max(c.r, max(c.g, c.b)));
    uint bias = (asuint(peak) + 0x07804000u) & 0x7f800000u;
    precise float3 mantissa = c + asfloat(bias);
    uint3 m = asuint(mantissa) & 511u;
    return m.r | (m.g << 9u) | (m.b << 18u) | ((bias << 4u) + 0x10000000u);
}

[RootSignature(RS)]
[numthreads(8,8,1)]
void even(uint3 id : SV_DispatchThreadID) {
    uint2 size;
    light.GetDimensions(size.x, size.y);
    if (any(id.xy >= size)) return;
    int2 q = int2(id.xy);
    int2 last = int2(size) - 1;
    float depth = depths[q];
    float reach = max(depth * FURTHER, LEAST);
    float4 own = clear_in[q];
    float3 lit = 0.0;
    float3 through = 0.0;
    float total = 0.0;
    [unroll] for (int i = -2; i <= 2; ++i) {
        int2 p = clamp(q + along * i, int2(0, 0), last);
        float there = depths[p];
        bool near = i == 0 || abs(there - depth) < reach || min(there, depth) > SKY;
        float share = near ? SHARES[i + 2] : 0.0;
        lit += share * unpacked(light[p]);
        through += share * clear_in[p].rgb;
        total += share;
    }
    light_out[q] = packed(lit / total);
    // The last number says how sure the title is of a texel, and stays its own.
    clear_out[q] = float4(through / total, own.a);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: usize = 16;
    const HIGH: usize = 8;
    const SIZE: [u32; 2] = [WIDE as u32, HIGH as u32];
    const PITCH: usize = 256;
    const PLANE: usize = PITCH * HIGH;
    type Grid = [[u32; WIDE]; HIGH];

    #[test]
    fn it_is_on_unless_it_is_switched_off() {
        for (value, on) in [(None, true), (Some("1"), true), (Some(""), true), (Some("0"), false), (Some(" OFF "), false), (Some("no"), false)] {
            assert_eq!(enabled_from(value), on, "{value:?}");
        }
    }

    #[test]
    fn only_the_last_reconstruction_programs_are_followed() {
        assert_eq!(table_dwords("db967f7b25eba39a"), Some([112, 168, 192]));
        assert_eq!(table_dwords("e1a4af1d3785a7ab"), Some([112, 168, 192]));
        assert_eq!(table_dwords("982f3cccd5c04294"), Some([120, 176, 200]));
        assert_eq!(table_dwords("0000000000000000"), None);
    }

    #[test]
    fn textures_of_another_size_or_format_are_left_alone() {
        let made = |size: [u32; 2], format| D3D12_RESOURCE_DESC { Width: u64::from(size[0]), Height: size[1], Format: format, ..Default::default() };
        let light = made([640, 360], DXGI_FORMAT_R32_TYPELESS);
        let clear = made([640, 360], DXGI_FORMAT_R10G10B10A2_TYPELESS);
        let depth = made([640, 360], DXGI_FORMAT_R32_FLOAT);
        assert_eq!(fits(&light, &clear, &depth), Ok(([640, 360], DXGI_FORMAT_R32_FLOAT)));
        assert!(fits(&light, &clear, &made([1280, 720], DXGI_FORMAT_R32_FLOAT)).is_err());
        assert!(fits(&light, &made([640, 360], DXGI_FORMAT_R8G8B8A8_UNORM), &depth).is_err());
        assert!(fits(&made([640, 360], DXGI_FORMAT_R16_FLOAT), &clear, &depth).is_err());
        assert!(fits(&light, &clear, &made([640, 360], DXGI_FORMAT_R8_UNORM)).is_err());
    }

    /// 9 bits a channel and the exponent 16: a channel is its number / 256.
    fn grey(value: u32) -> u32 {
        value | (value << 9) | (value << 18) | (16 << 27)
    }

    fn red(word: u32) -> f32 {
        (word & 511) as f32 * 2f32.powi((word >> 27) as i32 - 24)
    }

    fn evened_on_the_card(light: Grid, clear: Grid, depth: [[f32; WIDE]; HIGH]) -> [Grid; 2] {
        // SAFETY: a device, list and textures of the test's own; the card is waited for before the read.
        unsafe {
            let device = crate::host::test_device();
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).unwrap();
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            let buffer = |heap, state| {
                let mut out: Option<ID3D12Resource> = None;
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: (3 * PLANE) as u64,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
                device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut out).unwrap();
                out.unwrap()
            };
            let upload = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            let read = buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
            let texture_at = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let buffer_at = |buffer: &ID3D12Resource, plane: usize, format| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(buffer),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: (plane * PLANE) as u64,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: SIZE[0], Height: SIZE[1], Depth: 1, RowPitch: PITCH as u32 },
                    },
                },
            };
            let mut mapped = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut mapped)).unwrap();
            let filled = |plane: usize, format, rows: &Grid| {
                for (y, row) in rows.iter().enumerate() {
                    std::ptr::copy_nonoverlapping(row.as_ptr(), mapped.cast::<u8>().add(plane * PLANE + y * PITCH).cast(), WIDE);
                }
                let texture = output_as(&device, SIZE, format).unwrap();
                let copied = D3D12_RESOURCE_STATE_COPY_DEST;
                list.ResourceBarrier(&[crate::host::transition(&texture, READ, copied)]);
                list.CopyTextureRegion(&texture_at(&texture), 0, 0, 0, &buffer_at(&upload, plane, format), None);
                list.ResourceBarrier(&[crate::host::transition(&texture, copied, READ)]);
                texture
            };
            let title = [filled(0, LIGHT_FORMAT, &light), filled(1, CLEAR_FORMAT, &clear)];
            let depth = filled(2, DXGI_FORMAT_R32_FLOAT, &depth.map(|row| row.map(f32::to_bits)));
            let ours = [LIGHT_FORMAT, CLEAR_FORMAT].map(|format| output_as(&device, SIZE, format).unwrap());
            let pass = make(&device).unwrap();
            let run = |reads: &[ID3D12Resource; 2], writes: &[ID3D12Resource; 2], along: [u32; 2]| {
                let mut lease = private_heap(&device, Table::Reset).unwrap();
                let slot = lease.get();
                let extent = SIZE.map(u64::from);
                for (i, format) in [LIGHT_FORMAT, CLEAR_FORMAT].into_iter().enumerate() {
                    slot.bind(&device, i, Some(&reads[i]), format, extent, 0, false, None);
                    slot.bind(&device, 3 + i, Some(&writes[i]), format, extent, 0, true, None);
                }
                slot.bind(&device, 2, Some(&depth), DXGI_FORMAT_R32_FLOAT, extent, 0, false, None);
                let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
                list.ResourceBarrier(&writes.each_ref().map(|t| crate::host::transition(t, READ, uav)));
                list.SetDescriptorHeaps(&[Some(slot.heap.clone())]);
                list.SetComputeRootSignature(&pass.root);
                list.SetPipelineState(&pass.pso);
                list.SetComputeRoot32BitConstants(0, 2, along.as_ptr().cast(), 0);
                list.SetComputeRootDescriptorTable(1, slot.gpu);
                list.Dispatch(SIZE[0].div_ceil(GROUP), SIZE[1].div_ceil(GROUP), 1);
                list.ResourceBarrier(&writes.each_ref().map(|t| crate::host::transition(t, uav, READ)));
                lease
            };
            let leases = [run(&title, &ours, [1, 0]), run(&ours, &title, [0, 1])];
            for (i, format) in [LIGHT_FORMAT, CLEAR_FORMAT].into_iter().enumerate() {
                list.ResourceBarrier(&[crate::host::transition(&title[i], READ, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                list.CopyTextureRegion(&buffer_at(&read, i, format), 0, 0, 0, &texture_at(&title[i]), None);
            }
            upload.Unmap(0, None);
            list.Close().unwrap();
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            queue.Signal(&fence, 1).unwrap();
            let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while fence.GetCompletedValue() == 0 {
                assert!(std::time::Instant::now() < end);
                std::thread::yield_now();
            }
            device.GetDeviceRemovedReason().unwrap();
            drop(leases);
            read.Map(0, None, Some(&mut mapped)).unwrap();
            let got = std::array::from_fn(|i| {
                std::array::from_fn(|y| {
                    std::array::from_fn(|x| mapped.cast::<u8>().add(i * PLANE + y * PITCH).cast::<u32>().add(x).read())
                })
            });
            read.Unmap(0, None);
            got
        }
    }

    /// One texel in four is new and twice as bright, as in moving light.
    #[test]
    fn the_four_texel_grid_goes_and_an_edge_in_the_fog_stays_on_d3d12() {
        const SURE: u32 = 2 << 30;
        let near = |x: usize| x < WIDE / 2;
        let bright = |x: usize, y: usize| if (x + 2 * (y % 2)).is_multiple_of(4) { 2 } else { 1 };
        let light: Grid = std::array::from_fn(|y| std::array::from_fn(|x| grey(if near(x) { 100 } else { 10 } * bright(x, y))));
        let clear: Grid = std::array::from_fn(|y| std::array::from_fn(|x| (if near(x) { 400 } else { 200 } * bright(x, y)) | SURE));
        let depth = [std::array::from_fn(|x| if near(x) { 5.0 } else { 50.0 }); HIGH];
        let [lit, through] = evened_on_the_card(light, clear, depth);
        for y in 2..HIGH - 2 {
            for (x, (word, clear)) in lit[y].iter().zip(&through[y]).enumerate() {
                // A side's mean is 1.25 of its dark texels; two texels at an edge average fewer.
                let (l, c) = if near(x) { (125.0, 500.0) } else { (12.5, 250.0) };
                let inside = (2..WIDE / 2 - 2).contains(&x) || (WIDE / 2 + 2..WIDE - 2).contains(&x);
                let slack = if inside { 0.02 } else { 0.25 };
                let (l, got) = (l / 256.0, red(*word));
                assert!((got - l).abs() <= l * slack, "light {x},{y}: {got} for {l}");
                let got = (clear & 1023) as f32;
                assert!((got - c).abs() <= c * slack, "clear {x},{y}: {got} for {c}");
                assert_eq!(clear >> 30, SURE >> 30, "how sure the title is, {x},{y}");
            }
        }
    }
}
