// A tiled floor. Impacts roll rings of light through its grid.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// These match `floor.rs`.
const RIPPLES: u32 = 16u;
const LIFETIME: f32 = 1.1;

const TILE: f32 = 2.0;
const SLAB: f32 = 10.0;
const EMBER: vec3<f32> = vec3<f32>(1.0, 0.12, 0.03);
const GOLD: vec3<f32> = vec3<f32>(1.0, 0.50, 0.12);

// Centre xz, start time, strength from 0 to 1. Zero strength is an empty slot.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ripples: array<vec4<f32>, 16>;

// One-pixel lines that fade out before they can shimmer.
fn draw_grid(p: vec2<f32>, width: f32) -> f32 {
    let footprint = max(fwidth(p), vec2<f32>(0.0001));
    let gap = abs(fract(p - 0.5) - 0.5) / (footprint * width);
    let density = max(footprint.x, footprint.y);
    return (1.0 - min(min(gap.x, gap.y), 1.0)) * (1.0 - smoothstep(0.15, 0.5, density));
}

fn shade_tile(tile: vec2<f32>) -> f32 {
    return fract(sin(dot(tile, vec2<f32>(12.98, 78.23))) * 43758.55);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let place = in.world_position.xz;
    let tile = shade_tile(floor(place / TILE));
    let seams = draw_grid(place / TILE, 1.4);
    let slabs = draw_grid(place / SLAB, 2.2);

    let base = pbr_input.material.base_color.rgb * (0.7 + 0.6 * tile);
    pbr_input.material.base_color = vec4<f32>(base * (1.0 + 0.9 * seams + 2.0 * slabs), 1.0);

    var glow = vec3<f32>(0.0);
    for (var i: u32 = 0u; i < RIPPLES; i++) {
        let ripple = ripples[i];
        let age = (globals.time - ripple.z) / LIFETIME;
        if ripple.w <= 0.0 || age < 0.0 || age >= 1.0 {
            continue;
        }
        let distance = length(place - ripple.xy);
        let front = (2.0 + 11.0 * ripple.w) * (1.0 - pow(1.0 - age, 2.5));
        let ahead = distance - front;
        let crest = exp(-6.0 * ahead * ahead);
        // Seams stay lit for a moment after the crest has passed.
        let wake = step(ahead, 0.0) * exp(0.55 * ahead);
        let fade = (1.0 - age) * (1.0 - age) * (0.35 + ripple.w);
        let tint = mix(EMBER, GOLD, saturate(ripple.w * 1.5));
        glow += tint * fade * (crest * (0.10 + 0.22 * tile) + (crest + wake) * seams * 1.6);
    }

    var out: FragmentOutput;
    let lit = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(lit.rgb + glow, 1.0));
    return out;
}
