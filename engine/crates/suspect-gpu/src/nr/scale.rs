//! The size DLSS 5 neural rendering works at (`[suspect] neural_rendering_scale`): 100 % is the engine's own way and
//! nothing of this runs; at 75, 50 or 25 % of each side the model is shown a smaller picture, and what it changed is
//! laid on the full one (`scale.hlsl`). The card's work and the model's memory fall with the size, and so does the
//! model's fine detail; the picture keeps its own.
//!
//! After VIctory Suspect 2.0.0's `dlss::nr` (GPL-3.0-or-later; resolution scaling by Jx275), which ran on the finished
//! picture at the present.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};

/// The most a pixel's light is raised by a change made at a smaller size: a highlight in a part the model brightened as
/// a whole.
const MOST: f32 = 2.0;
/// The parts of each side offered, the largest first.
const SCALES: [f32; 4] = [1.0, 0.75, 0.5, 0.25];

/// The state each small picture rests in: what the model reads, and what it writes.
const SHOWN_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const GIVEN_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

static ASKED: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
/// The passes or their pictures could not be made: full size for the rest of the run.
static BROKEN: AtomicBool = AtomicBool::new(false);

/// The working size from now on, each side as a part of the picture's; `None`: all of it. The nearest one offered.
pub fn ask(scale: Option<f64>) {
    let wanted = scale.filter(|v| v.is_finite()).map_or(1.0, |v| v as f32);
    let nearest = SCALES.into_iter().min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs())).unwrap_or(1.0);
    ASKED.store(nearest.to_bits(), Relaxed);
}

/// The scale in use, which follows the asked one once that has stood for a moment: every size is a model feature of its
/// own, made anew.
struct Settled {
    applied: f32,
    pending: Option<(f32, Instant)>,
}

impl Settled {
    fn follow(&mut self, asked: f32, now: Instant) -> f32 {
        const WAIT: Duration = Duration::from_millis(250);
        match self.pending {
            _ if asked == self.applied => self.pending = None,
            Some((value, since)) if value == asked => {
                if now.duration_since(since) >= WAIT {
                    self.applied = asked;
                    self.pending = None;
                }
            }
            _ => self.pending = Some((asked, now)),
        }
        self.applied
    }
}

/// The scale this frame works at.
pub(super) fn now() -> f32 {
    static SETTLED: Mutex<Option<Settled>> = Mutex::new(None);
    if BROKEN.load(Relaxed) {
        return 1.0;
    }
    let asked = f32::from_bits(ASKED.load(Relaxed));
    let mut settled = SETTLED.lock().unwrap_or_else(|e| e.into_inner());
    settled.get_or_insert(Settled { applied: asked, pending: None }).follow(asked, Instant::now())
}

/// The model's working size for a picture of `size`: even, and at least 64 pixels a side.
pub(super) fn work_size(size: [u32; 2], scale: f32) -> [u32; 2] {
    if scale >= 1.0 {
        return size;
    }
    size.map(|side| (((side as f32 * scale).round() as u32) & !1).clamp(64.min(side), side))
}

fn broken(why: &str) {
    if !BROKEN.swap(true, Relaxed) {
        tracing::warn!("DLSS 5 neural rendering: works at the picture's size for the rest of the run: {why}");
    }
}

/// The two pictures at the working size.
#[derive(Clone)]
pub(super) struct Small {
    pub(super) shown: ID3D12Resource,
    pub(super) given: ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
}

static SMALL: Mutex<Option<Small>> = Mutex::new(None);

/// The small pictures for this working size and the picture's format, made when either changes; `None` when they cannot
/// be (then [`now`] is 1 from the next frame on).
pub(super) fn small(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> Option<Small> {
    let mut slot = SMALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(small) = slot.as_ref().filter(|small| small.size == size && small.format == format) {
        return Some(small.clone());
    }
    if !crate::sharpen::usable(device, format) {
        broken(&format!("shaders cannot sample and store the picture's format {}", format.0));
        return None;
    }
    let make = |state| {
        let made = texture(device, size, format, state);
        made.map_err(|e| broken(&format!("its pictures of {}x{} ({e})", size[0], size[1]))).ok()
    };
    let small = Small { shown: make(SHOWN_REST)?, given: make(GIVEN_REST)?, size, format };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    for picture in [&small.shown, &small.given] {
        crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, picture);
        crate::residency::set_resource(device, picture, crate::residency::Priority::Critical);
    }
    tracing::info!(size = format_args!("{}x{}", size[0], size[1]), "DLSS 5 neural rendering: works at a smaller size (neural_rendering_scale)");
    if let Some(old) = slot.replace(small.clone()) {
        crate::host::retire(old);
    }
    Some(small)
}

/// With the model's feature, once the upscaler is gone.
pub(super) fn clear() {
    if let Some(old) = SMALL.lock().unwrap_or_else(|e| e.into_inner()).take() {
        crate::host::retire(old);
    }
}

fn texture(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT, state: D3D12_RESOURCE_STATES) -> windows::core::Result<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a plain creation from a live description.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }?;
    made.ok_or_else(windows::core::Error::empty)
}

#[repr(C)]
struct Constants {
    lay: u32,
    full: [u32; 2],
    work: [u32; 2],
    most: f32,
}

const CONSTANTS: u32 = (size_of::<Constants>() / 4) as u32;
/// A pass's views: three to read, one to write.
const TABLE: u32 = 4;
/// Our heap's views, used as a ring: a frame writes two tables, which last until its list has run.
const VIEWS: u32 = 64 * TABLE;

/// What the passes record with. They live as long as the process.
pub(super) struct Passes {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Passes {}
// SAFETY: as above.
unsafe impl Sync for Passes {}

pub(super) fn passes(device: &ID3D12Device) -> Option<&'static Passes> {
    static PASSES: OnceLock<Option<Passes>> = OnceLock::new();
    PASSES.get_or_init(|| Passes::new(device).map_err(|e| broken(&format!("its shader passes ({e})"))).ok()).as_ref()
}

impl Passes {
    fn new(device: &ID3D12Device) -> windows::core::Result<Passes> {
        use windows::core::s;
        let range = |kind, count, at| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: count,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: at,
        };
        // t0 to t2, then u0.
        let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 3, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1, 3)];
        let params = [
            crate::host::root_param_constants(0, CONSTANTS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: ranges.len() as u32, pDescriptorRanges: ranges.as_ptr() },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        let code = crate::host::compile(include_str!("scale.hlsl"), s!("main"), s!("cs_5_1"))?;
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: the descriptions point at live data through each call; plain creations and queries.
        unsafe {
            let mut blob = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob: windows::Win32::Graphics::Direct3D::ID3DBlob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let pipeline = device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Passes {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                pipeline,
            })
        }
    }

    /// One pass into `out`: it reads `read` at t0 on.
    ///
    /// # Safety
    /// `list` must be an open list; every picture must live until it has run, `read` readable by compute shaders and
    /// `out` in the unordered access state, all of `format`.
    unsafe fn dispatch(&self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList, format: DXGI_FORMAT, read: &[&ID3D12Resource], out: &ID3D12Resource, constants: &Constants, size: [u32; 2]) {
        let slot = self.next.fetch_add(1, Relaxed) % (VIEWS / TABLE) * TABLE;
        let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu + ((slot + at) * self.step) as usize };
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() } },
        };
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
        };
        // SAFETY: slots of our heap; live pictures and an open list, by the caller; constants of the signature's count.
        unsafe {
            for at in 0..TABLE - 1 {
                // A view with no picture reads as zero.
                device.CreateShaderResourceView(read.get(at as usize).copied(), Some(&srv), cpu(at));
                crate::shows::wrote(cpu(at), read.get(at as usize).copied(), "as neural rendering's view of a picture");
            }
            device.CreateUnorderedAccessView(out, None::<&ID3D12Resource>, Some(&uav), cpu(TABLE - 1));
            crate::shows::wrote(cpu(TABLE - 1), Some(out), "as neural rendering's view of what it writes");
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(&self.pipeline);
            list.SetComputeRoot32BitConstants(0, CONSTANTS, std::ptr::from_ref(constants).cast(), 0);
            list.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu + u64::from(slot * self.step) });
            list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        }
    }

    /// Makes what the model is shown from `picture`, of `full` pixels, readable by compute shaders.
    ///
    /// # Safety
    /// As [`Self::dispatch`]; the small pictures at rest, where they are left.
    pub(super) unsafe fn down(&self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList, picture: &ID3D12Resource, full: [u32; 2], small: &Small) {
        let constants = Constants { lay: 0, full, work: small.size, most: MOST };
        let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        // SAFETY: the caller's.
        unsafe {
            list.ResourceBarrier(&[crate::host::transition(&small.shown, SHOWN_REST, write)]);
            self.dispatch(device, list, small.format, &[picture], &small.shown, &constants, small.size);
            list.ResourceBarrier(&[crate::host::transition(&small.shown, write, SHOWN_REST)]);
        }
    }

    /// Lays the model's answer on `picture` into `out`, both of `full` pixels.
    ///
    /// # Safety
    /// As [`Self::down`]; `out` in the unordered access state and not `picture`.
    pub(super) unsafe fn lay(&self, device: &ID3D12Device, list: &ID3D12GraphicsCommandList, picture: &ID3D12Resource, out: &ID3D12Resource, full: [u32; 2], small: &Small) {
        let constants = Constants { lay: 1, full, work: small.size, most: MOST };
        let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        // SAFETY: the caller's.
        unsafe {
            list.ResourceBarrier(&[crate::host::transition(&small.given, GIVEN_REST, read)]);
            self.dispatch(device, list, small.format, &[picture, &small.shown, &small.given], out, &constants, full);
            list.ResourceBarrier(&[crate::host::transition(&small.given, read, GIVEN_REST)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_working_size_is_even_and_never_tiny() {
        assert_eq!(work_size([3840, 2160], 1.0), [3840, 2160]);
        assert_eq!(work_size([3840, 2160], 0.75), [2880, 1620]);
        assert_eq!(work_size([2560, 1440], 0.5), [1280, 720]);
        assert_eq!(work_size([1366, 769], 0.25), [342, 192]);
        assert_eq!(work_size([100, 60], 0.25), [64, 60]);
    }

    #[test]
    fn a_new_scale_waits_until_it_stands() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut settled = Settled { applied: 1.0, pending: None };
        assert_eq!(settled.follow(0.5, at(0)), 1.0);
        assert_eq!(settled.follow(0.25, at(200)), 1.0, "changed again: waits anew");
        assert_eq!(settled.follow(0.25, at(440)), 1.0);
        assert_eq!(settled.follow(0.25, at(450)), 0.25);
        assert_eq!(settled.follow(1.0, at(500)), 0.25);
        assert_eq!(settled.follow(0.25, at(900)), 0.25, "taken back: nothing changes");
        assert!(settled.pending.is_none());
    }

    #[test]
    fn the_nearest_scale_offered_is_taken() {
        ask(Some(0.6));
        assert_eq!(f32::from_bits(ASKED.load(Relaxed)), 0.5);
        ask(None);
        assert_eq!(f32::from_bits(ASKED.load(Relaxed)), 1.0);
    }

    mod on_the_device {
        use super::super::*;
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_UNKNOWN};
        use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

        type Pixel = [f32; 4];

        fn buffer(device: &ID3D12Device, kind: D3D12_HEAP_TYPE, bytes: u64) -> ID3D12Resource {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: bytes,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let state = if kind == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
            let mut made: Option<ID3D12Resource> = None;
            unsafe { device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.unwrap();
            made.unwrap()
        }

        fn placed(resource: &ID3D12Resource, size: [u32; 2], pitch: u32) -> D3D12_TEXTURE_COPY_LOCATION {
            D3D12_TEXTURE_COPY_LOCATION {
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: FORMAT, Width: size[0], Height: size[1], Depth: 1, RowPitch: pitch },
                    },
                },
            }
        }

        fn whole(resource: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
            D3D12_TEXTURE_COPY_LOCATION {
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            }
        }

        const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R32G32B32A32_FLOAT;

        /// Runs a picture through "down", a stand-in for the model that writes `model` of what it was shown, and "lay".
        fn through(size: [u32; 2], scale: f32, pixel: impl Fn(u32, u32) -> Pixel, model: impl Fn(Pixel) -> Pixel) -> (Vec<Pixel>, Vec<Pixel>) {
            suspect_core::logging::init();
            let device = &crate::host::host().expect("a D3D12 device").device;
            let passes = passes(device).expect("the passes");
            let work = work_size(size, scale);
            let small = Small {
                shown: texture(device, work, FORMAT, SHOWN_REST).unwrap(),
                given: texture(device, work, FORMAT, GIVEN_REST).unwrap(),
                size: work,
                format: FORMAT,
            };
            let picture = texture(device, size, FORMAT, D3D12_RESOURCE_STATE_COPY_DEST).unwrap();
            let out = texture(device, size, FORMAT, D3D12_RESOURCE_STATE_UNORDERED_ACCESS).unwrap();
            let pitch = |side: u32| (side * 16).next_multiple_of(256);
            let bytes = |size: [u32; 2]| u64::from(pitch(size[0])) * u64::from(size[1]);
            let write = |to: &ID3D12Resource, size: [u32; 2], pixel: &dyn Fn(u32, u32) -> Pixel| unsafe {
                let mut at = std::ptr::null_mut();
                to.Map(0, None, Some(&mut at)).unwrap();
                for y in 0..size[1] {
                    for x in 0..size[0] {
                        at.cast::<u8>().add((y * pitch(size[0]) + x * 16) as usize).cast::<Pixel>().write_unaligned(pixel(x, y));
                    }
                }
                to.Unmap(0, None);
            };
            let read = |from: &ID3D12Resource, size: [u32; 2]| unsafe {
                let mut at = std::ptr::null_mut();
                from.Map(0, None, Some(&mut at)).unwrap();
                let pixels: Vec<Pixel> = (0..size[1])
                    .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
                    .map(|(x, y)| at.cast::<u8>().add((y * pitch(size[0]) + x * 16) as usize).cast::<Pixel>().read_unaligned())
                    .collect();
                from.Unmap(0, None);
                pixels
            };
            let run = |record: &dyn Fn(&ID3D12GraphicsCommandList)| unsafe {
                let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).unwrap();
                let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
                let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
                record(&list);
                list.Close().unwrap();
                queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&list).unwrap())]);
                let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
                queue.Signal(&fence, 1).unwrap();
                let event = CreateEventW(None, false, false, None).unwrap();
                fence.SetEventOnCompletion(1, event).unwrap();
                WaitForSingleObject(event, INFINITE);
                device.GetDeviceRemovedReason().expect("the device is well");
            };
            let transition = |what: &ID3D12Resource, from, to| crate::host::transition(what, from, to);
            let source = buffer(device, D3D12_HEAP_TYPE_UPLOAD, bytes(size));
            write(&source, size, &pixel);
            let shown_back = buffer(device, D3D12_HEAP_TYPE_READBACK, bytes(work));
            run(&|list| unsafe {
                list.CopyTextureRegion(&whole(&picture), 0, 0, 0, &placed(&source, size, pitch(size[0])), None);
                list.ResourceBarrier(&[transition(&picture, D3D12_RESOURCE_STATE_COPY_DEST, SHOWN_REST)]);
                passes.down(device, list, &picture, size, &small);
                list.ResourceBarrier(&[transition(&small.shown, SHOWN_REST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                list.CopyTextureRegion(&placed(&shown_back, work, pitch(work[0])), 0, 0, 0, &whole(&small.shown), None);
                list.ResourceBarrier(&[transition(&small.shown, D3D12_RESOURCE_STATE_COPY_SOURCE, SHOWN_REST)]);
            });
            let shown = read(&shown_back, work);
            let answer = buffer(device, D3D12_HEAP_TYPE_UPLOAD, bytes(work));
            write(&answer, work, &|x, y| model(shown[(y * work[0] + x) as usize]));
            let out_back = buffer(device, D3D12_HEAP_TYPE_READBACK, bytes(size));
            run(&|list| unsafe {
                list.ResourceBarrier(&[transition(&small.given, GIVEN_REST, D3D12_RESOURCE_STATE_COPY_DEST)]);
                list.CopyTextureRegion(&whole(&small.given), 0, 0, 0, &placed(&answer, work, pitch(work[0])), None);
                list.ResourceBarrier(&[transition(&small.given, D3D12_RESOURCE_STATE_COPY_DEST, GIVEN_REST)]);
                passes.lay(device, list, &picture, &out, size, &small);
                list.ResourceBarrier(&[transition(&out, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                list.CopyTextureRegion(&placed(&out_back, size, pitch(size[0])), 0, 0, 0, &whole(&out), None);
            });
            (shown, read(&out_back, size))
        }

        /// A picture with fine detail, dark to far above white, and a little colour outside BT.709.
        fn detailed(x: u32, y: u32) -> Pixel {
            let checker = if (x + y) % 2 == 0 { 1.0 } else { 0.2 };
            let ramp = x as f32 / 255.0;
            [ramp * checker * 6.0, 0.02 + checker * 0.3, if x % 7 == 0 { -0.01 } else { y as f32 / 200.0 }, 0.5]
        }

        #[test]
        fn a_model_that_changes_nothing_leaves_the_full_picture_with_its_detail() {
            let size = [256, 144];
            for scale in [0.75, 0.5, 0.25] {
                let (_, out) = through(size, scale, detailed, |p| p);
                for (i, pixel) in out.iter().enumerate() {
                    let was = detailed(i as u32 % size[0], i as u32 / size[0]);
                    for c in 0..4 {
                        assert!((pixel[c] - was[c]).abs() <= 1e-3 * was[c].abs().max(1.0), "{scale} at {i}, {c}: {} was {}", pixel[c], was[c]);
                    }
                }
            }
        }

        #[test]
        fn the_model_is_shown_the_mean_of_each_part() {
            // 2x2 and 4x4 blocks of a checkerboard average to its mean.
            for scale in [0.5, 0.25] {
                let (shown, _) = through([256, 144], scale, |x, y| if (x + y) % 2 == 0 { [1.0; 4] } else { [0.0, 0.5, 1.0, 1.0] }, |p| p);
                for pixel in shown {
                    assert!((pixel[0] - 0.5).abs() < 1e-3 && (pixel[1] - 0.75).abs() < 1e-3 && (pixel[2] - 1.0).abs() < 1e-3, "{scale}: {pixel:?}");
                }
            }
        }

        #[test]
        fn the_models_change_reaches_the_full_picture_and_brightening_is_held() {
            let grey = |v: f32| move |_: u32, _: u32| [v, v, v, 1.0];
            let times = |f: f32| move |p: Pixel| [p[0] * f, p[1] * f, p[2] * f, 1.0];
            let (_, darker) = through([128, 128], 0.5, grey(0.8), times(0.5));
            assert!(darker.iter().all(|p| (p[0] - 0.4).abs() < 1e-3), "{:?}", darker[0]);
            let (_, brighter) = through([128, 128], 0.5, grey(0.8), times(1.5));
            assert!(brighter.iter().all(|p| (p[1] - 1.2).abs() < 1e-3), "{:?}", brighter[0]);
            let (_, held) = through([128, 128], 0.5, grey(0.8), times(10.0));
            assert!(held.iter().all(|p| (p[2] - (0.8 * MOST + 0.02)).abs() < 1e-3), "{:?}", held[0]);
        }
    }
}