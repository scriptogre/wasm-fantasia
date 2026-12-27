// Draws every short-lived combat effect. `MeshTag` carries the progress from 0 to 1.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions::{get_tag, get_world_from_local, mesh_position_local_to_world},
    view_transformations::position_world_to_clip,
};

// These match `Shape` in `glow.rs`.
const SLASH: u32 = 0u;
const RING: u32 = 1u;
const STAR: u32 = 2u;
const SHARDS: u32 = 3u;
const SHADOW: u32 = 4u;

const FLOOR: f32 = 0.04;
const FALL: f32 = 4.0;
const WHITE_HOT: vec3<f32> = vec3<f32>(5.0, 4.4, 3.4);

struct GlowParams {
    color: vec4<f32>,
    shape: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: GlowParams;

struct GlowOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) progress: f32,
}

fn hash(x: f32) -> f32 {
    return fract(sin(x * 91.17) * 43758.55);
}

fn rotate_about(p: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    return p * c + cross(axis, p) * sin(angle) + axis * dot(axis, p) * (1.0 - c);
}

@vertex
fn vertex(vertex_in: Vertex) -> GlowOutput {
    let source = decompress_vertex(vertex_in, vertex_in.instance_index);
    let t = f32(get_tag(vertex_in.instance_index)) / 65535.0;

    var local = source.position;
    if params.shape == SHARDS {
        // The normal holds the launch velocity and uv.x a random seed per shard.
        let seed = source.uv.x;
        let axis = normalize(vec3<f32>(seed - 0.5, 0.6, hash(seed) - 0.5));
        let travel = 1.0 - (1.0 - t) * (1.0 - t);
        local = rotate_about(local * (1.0 - t * t), axis, t * (5.0 + 16.0 * seed));
        local += source.normal * travel - vec3<f32>(0.0, FALL * t * t, 0.0);
    }

    var world = mesh_position_local_to_world(
        get_world_from_local(vertex_in.instance_index),
        vec4<f32>(local, 1.0),
    );
    if params.shape == SHARDS {
        // Shards bounce off the floor.
        world.y = abs(world.y - FLOOR) + FLOOR;
    }

    var out: GlowOutput;
    out.position = position_world_to_clip(world.xyz);
    out.uv = source.uv;
    out.progress = t;
    return out;
}

@fragment
fn fragment(in: GlowOutput) -> @location(0) vec4<f32> {
    let t = in.progress;
    let u = in.uv.x;
    let v = in.uv.y;
    let fade = (1.0 - t) * (1.0 - t);

    if params.shape == SHADOW {
        let distance = length(in.uv * 2.0 - 1.0);
        return vec4<f32>(0.0, 0.0, 0.0, 0.7 * (1.0 - smoothstep(0.1, 1.0, distance)));
    }

    // `light` is the brightness and `heat` burns the tint to white.
    var light = 0.0;
    var heat = 0.0;
    if params.shape == SLASH {
        // The head races along u and leaves a tail of streaks behind it.
        let head = 1.3 * (1.0 - fade * (1.0 - t));
        let behind = head - u;
        let tail = step(0.0, behind) * exp(-2.4 * behind);
        let streak = 0.45 + 0.55 * hash(floor(v * 22.0));
        light = 2.6 * tail * v * v * streak * sqrt(fade);
        heat = smoothstep(0.7, 1.0, v) * exp(-5.0 * max(behind, 0.0));
    } else if params.shape == RING {
        let spoke = 0.4 + 0.6 * hash(floor(u * 80.0));
        light = 2.4 * v * v * v * spoke * fade;
        heat = 0.8 * pow(v, 8.0) * (1.0 - t);
    } else if params.shape == STAR {
        let p = in.uv * 2.0 - 1.0;
        let distance = length(p);
        let spike = pow(abs(cos(atan2(p.y, p.x) * 2.5)), 7.0);
        let rim = mix(0.22, 1.0, spike) * (0.55 + 0.45 * t);
        light = 2.2 * (1.0 - smoothstep(rim * 0.3, rim, distance)) * fade;
        heat = 1.0 - smoothstep(0.0, 0.55, distance);
    } else {
        light = mix(0.5, 1.7, v) * (1.0 - t);
        heat = max(1.0 - 6.0 * t, 0.0);
    }
    let color = mix(params.color.rgb, WHITE_HOT, heat);
    return vec4<f32>(color * light, 0.0);
}
