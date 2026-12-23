//! Copies of the water's depth and the glass's ray distance, made where the title reads them: the live `[scuba]`
//! option `steady_reflections`, off unless asked for.
//!
//! Raw reflections read both when the frame is upscaled. The title may have given their memory up by then (its
//! barrier leaves them with no defined layout), and that frame's water or glass is left out of the guides: water
//! that flickers. The copies are read through a shader-resource view right after the title's own dispatch read the
//! same view, so they need no barrier on the title's texture, whatever its layout is.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::super::distance::depth_view;
use super::super::energy::{ComputePass, OutputState, Prepared, ReadView, WriteView, cached_pass, groups, texture_desc};
use super::Target;
use crate::host::HostList;

const ROOT: &str = "RootConstants(num32BitConstants=2, b0), DescriptorTable(SRV(t0), UAV(u0))";
const SOURCE: &str = r#"
cbuffer Constants : register(b0) { uint2 size; };
Texture2D<float2> from : register(t0);
RWTexture2D<float2> to : register(u0);
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint2 at : SV_DispatchThreadID) {
    if (all(at < size)) to[at] = from[at];
}
"#;
static PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();

static ON: AtomicBool = AtomicBool::new(false);
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Turns the option on or off, also while the title runs.
pub(crate) fn set(on: bool) {
    ON.store(on, Relaxed);
}

pub(crate) fn on() -> bool {
    ON.load(Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    WaterDepth,
    GlassDistance,
}

static WATER_DEPTH: Target = Target::new();
static GLASS_DISTANCE: Target = Target::new();

pub(crate) fn clear() {
    WATER_DEPTH.clear();
    GLASS_DISTANCE.clear();
}

fn plan<'a>(
    what: What,
    from: &'a ID3D12Resource,
    to: &'a ID3D12Resource,
    size: [u32; 2],
) -> Result<Prepared<'a, 1, 1, 2>, &'static str> {
    let (read, format) = match what {
        What::WaterDepth => (depth_view(from, size)?, DXGI_FORMAT_R32_FLOAT),
        What::GlassDistance => (ReadView::texture(from, DXGI_FORMAT_R16G16_FLOAT), DXGI_FORMAT_R16G16_FLOAT),
    };
    cached_pass(&PASS, ROOT, "", SOURCE)?.plan(
        [read],
        [WriteView::texture(to, size, format)?],
        size,
        groups(size, 8),
        OutputState::Read,
    )
}

fn copy(list: &HostList, what: What, from: &ID3D12Resource, least: [u32; 2]) -> Result<ID3D12Resource, &'static str> {
    // One texture for every frame: only the direct queue runs the copies in the order the frames read them.
    super::super::hit::list2(&list.list)?;
    let desc = texture_desc(from, least)?;
    let size = [u32::try_from(desc.Width).map_err(|_| "the texture is too wide")?, desc.Height];
    let to = match what {
        What::WaterDepth => WATER_DEPTH.acquire(size, DXGI_FORMAT_R32_FLOAT)?,
        What::GlassDistance if desc.Format != DXGI_FORMAT_R16G16_FLOAT => return Err("the distance has another format"),
        What::GlassDistance => GLASS_DISTANCE.acquire(size, DXGI_FORMAT_R16G16_FLOAT)?,
    };
    plan(what, from, &to, size)?.record(list);
    Ok(to)
}

/// The copy of `from`, recorded in `list`, or `None` (counted) and the title's own texture is read as before.
pub(crate) fn keep(list: &HostList, what: What, from: &ID3D12Resource, least: [u32; 2]) -> Option<ID3D12Resource> {
    copy(list, what, from, least)
        .inspect_err(|why| {
            let n = REFUSED.fetch_add(1, Relaxed) + 1;
            if n <= 8 || n.is_power_of_two() {
                tracing::warn!("SCUBA_RR_RAW_NOT_KEPT what={what:?} n={n} why=\"{why}\"");
            }
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rrraw::energy::{
        GUIDES_READ,
        tests::{Fixture, READ, bytes_u16, bytes_u32},
    };

    fn kept(what: What, format: DXGI_FORMAT, data: &[u8]) -> Result<Vec<u8>, &'static str> {
        let host = crate::host::host().unwrap();
        let list = host.new_list().unwrap();
        let mut f = Fixture::on_device(host.device.clone());
        let size = [11, 3];
        let from = f.texture(size, format, 4, data, READ, false);
        let to = copy(&list, what, &from, size)?;
        let upload = std::mem::replace(&mut f.list, list.list.clone());
        let got = f.read(&to, 4, GUIDES_READ);
        f.run_lists(&[&upload, &f.list]);
        Ok(got.u16_words().into_iter().flat_map(u16::to_le_bytes).collect())
    }

    #[test]
    fn rrraw_kept_copies_hold_every_texel() {
        let depth = bytes_u32((0..33).map(|n| (n as f32 / 40.0).to_bits()));
        assert_eq!(kept(What::WaterDepth, DXGI_FORMAT_R32_FLOAT, &depth).unwrap(), depth);
        // Ray misses are infinite.
        let distance = bytes_u16((0..66).map(|n| if n == 5 { 0x7c00 } else { 0x3c00 + n }));
        assert_eq!(kept(What::GlassDistance, DXGI_FORMAT_R16G16_FLOAT, &distance).unwrap(), distance);
        assert!(kept(What::GlassDistance, DXGI_FORMAT_R32_FLOAT, &depth).is_err());
        clear();
    }

    #[test]
    fn rrraw_kept_refuses_a_texture_smaller_than_the_picture() {
        let host = crate::host::host().unwrap();
        let list = host.new_list().unwrap();
        let small = crate::rrraw::stable_texture([8, 4], DXGI_FORMAT_R32_FLOAT).unwrap();
        assert!(keep(&list, What::WaterDepth, &small, [16, 8]).is_none());
        list.close();
    }
}
