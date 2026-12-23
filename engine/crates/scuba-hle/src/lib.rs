//! Our implementation of the Xbox system API surface.
//!
//! A title imports from three kinds of DLLs, and each gets its own policy:
//!
//! | kind | examples | handled by |
//! |------|----------|------------|
//! | Windows API sets the console shares with PC | `api-ms-win-core-synch-*`, `ws2_32.dll` | host pass-through, overridden here where console behaviour differs (paths, memory) |
//! | console-only system APIs | `xgameruntime.dll`, `xmem.dll`, `d3d12_xs.dll` | implemented here, in [`modules`] |
//! | anything else | | an unimplemented-import stub from the loader |
//!
//! Resolution order for every import: an implementation in [`modules`],
//! then the host if [`HostPolicy`] allows that DLL, then `Missing`.

/// Asserts a struct's size and field offsets against the Xbox console ABI.
#[cfg(test)]
macro_rules! assert_layout {
    ($t:ty, $size:expr, { $($field:ident: $offset:expr),* $(,)? }) => {{
        assert_eq!(::core::mem::size_of::<$t>(), $size, "size of {}", stringify!($t));
        $(
            assert_eq!(
                ::core::mem::offset_of!($t, $field),
                $offset,
                "{}.{}",
                stringify!($t),
                stringify!($field)
            );
        )*
    }};
}

pub mod achievements;
mod benchmark;
pub mod crashguard;
pub mod discord;
pub mod firstperson;
pub mod rtultra;
pub mod rrtitle;
mod host;
pub mod joinwake;
pub mod mousehook;
pub mod modules;
mod registry;
pub mod rainrange;
pub mod recguard;
pub mod runtime;
pub mod scriptevents;
pub mod mapmouse;
pub mod native_pause;
pub mod population;
pub mod settings;
pub mod spatial_fallback;
pub mod spin_floor;
pub mod water_order;
pub mod vehicle;

pub use host::HostPolicy;
pub use registry::{HleExport, HleModule, registry};
pub use scuba_gpu::on_frame_present;
pub use scuba_gpu::set_defer_heap_pass;
pub use scuba_gpu::bvh;
pub use scuba_gpu::cardmem;
pub use scuba_gpu::cardzones;
pub use scuba_gpu::dlss;
pub use scuba_gpu::dlssfg;
pub use scuba_gpu::mfg;
pub use scuba_gpu::ffx;
pub use scuba_gpu::fsr;
pub use scuba_gpu::xess;
pub use scuba_gpu::xefg;
pub use scuba_gpu::sharpen;
pub use scuba_gpu::slfg;
pub use scuba_gpu::console;
pub use scuba_gpu::copyback;
pub use scuba_gpu::descriptor::translate_as_host;
pub use scuba_gpu::reflex;
pub use scuba_gpu::framewarp;
pub use scuba_gpu::nr;
pub use scuba_gpu::{fence::wait_on_address, opt_fence_wait};
pub use modules::xmem::alias_pool_pages;
pub use scuba_gpu::title_wc_heap;
pub use scuba_gpu::wcdemand;
pub use scuba_gpu::descriptor::view_slot_freed;
pub use scuba_gpu::descriptor::view_slot_freeing;
pub use scuba_gpu::heapfeed;
pub use scuba_gpu::mips;
pub use scuba_gpu::slotfree;
#[cfg(feature = "diagnostics")]
pub use scuba_gpu::tableslots;
pub use scuba_gpu::rootsize;
pub use scuba_gpu::pager;
pub use scuba_gpu::pieces;
pub use scuba_gpu::streamed;
pub use scuba_gpu::list::{thin_drain, thin_on};
pub use scuba_gpu::tablefill;
pub use scuba_gpu::texevents;
pub use scuba_gpu::wcheap;

use scuba_loader::{ImportResolver, Provenance, Resolution};
use scuba_pe::ImportSymbol;

/// Resolves a title's imports against our runtime and the host.
#[derive(Debug, Default)]
pub struct HleResolver {
    pub host: HostPolicy,
}

impl HleResolver {
    pub fn new(host: HostPolicy) -> Self {
        HleResolver { host }
    }

    /// Where an import would come from, without binding anything.
    pub fn classify(&self, dll: &str, symbol: &ImportSymbol) -> Option<Provenance> {
        match self.resolve(dll, symbol) {
            Resolution::Found { provenance, .. } => Some(provenance),
            Resolution::Missing => None,
        }
    }
}

impl ImportResolver for HleResolver {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        // Ordinal imports look up `#n`.
        if let Some(address) = registry::lookup(dll, &symbol.to_string()) {
            return Resolution::Found {
                address,
                provenance: Provenance::Hle,
            };
        }
        match self.host.resolve(dll, symbol) {
            Some(address) => Resolution::Found {
                address: spin_floor::enter_override(dll, symbol).unwrap_or(address),
                provenance: Provenance::Host,
            },
            None => Resolution::Missing,
        }
    }
}
