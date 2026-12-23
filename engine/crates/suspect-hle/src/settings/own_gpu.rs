//! The live `[suspect]` options that the graphics side carries out, handed to it at the start and at each change.

use super::own;

/// Before the title runs, once the options are read.
pub(super) fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        own::on_change("frame_warp_reach", |def, word| {
            // At its default the variable's own number, which may be none of the option's, still holds.
            suspect_gpu::framewarp::set_reach(def.number(word).filter(|_| word != def.default));
        });
        own::on_change("dark_edges", |_, word| {
            suspect_gpu::tonemap::ask_dark_edges(match word {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            });
        });
        own::on_change("neural_rendering_scale", |def, word| suspect_gpu::nr::ask_scale(def.number(word)));
        own::on_change("texture_thinning", |_, word| suspect_gpu::cardmem::ask_thinning(word == "on"));
        // Off, unless the variable names lines of its own.
        own::on_change("vram_zones", |def, word| suspect_gpu::vramzones::ask(if word == def.default { "" } else { word }));
    });
}