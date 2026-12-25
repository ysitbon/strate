// Opens foreground geometry around the region that has to stay readable.
//
// `opening` mirrors `Lobe::opening` on the CPU. Shadow maps are drawn without this fragment
// stage and keep the whole building.
//
// The prepass leaves out every fragment that is open at all. Ambient occlusion then reads the
// surface behind instead of a grain of near and far pixels, which it would darken. The main
// pass draws the grain in front of that depth and tests against it as usual. At those pixels
// the prepass normal and the ambient occlusion belong to the surface behind, so the grain uses
// its own normal and the occlusion of an open plane.

import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_functions::get_tag,
    mesh_view_bindings::view,
};

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::VertexOutput;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(BINDLESS)
enable wgpu_binding_array;

const LOBES: u32 = 20u;
const NOISE_SIDE: u32 = 64u;

// Ambient occlusion measured on a wide flat surface, so that the grain blends into it.
const PLAIN_OCCLUSION: f32 = 0.87;

const PROTECTED: u32 = 0x10000u;
const BODY_ONLY: u32 = 0x20000u;

const VIEW_MASK: u32 = 2u;
const VIEW_PROTECTED: u32 = 3u;
const VIEW_CANDIDATES: u32 = 4u;

struct Lobe {
    // Ends of the axis, then the scale of both radii at that end.
    a: vec4<f32>,
    b: vec4<f32>,
    // Height of each end above its ground, then the weight.
    more: vec4<f32>,
}

struct Mask {
    // Inner radius, outer radius, share of both kept by tight sections, count of lobes.
    shape: vec4<f32>,
    // Noise intensity, pixels per noise cell, diagnostic view.
    grain: vec4<f32>,
    lobes: array<Lobe, 20>,
}

struct Noise {
    cells: array<f32, 4096>,
}

@if(BINDLESS) {
struct DissolveIndices {
    mask: u32,
    noise: u32,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> dissolve_indices: array<DissolveIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> masks: binding_array<Mask>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<storage> noises: binding_array<Noise>;
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<storage> mask: Mask;
@group(constants::MATERIAL_BIND_GROUP) @binding(51) var<storage> noise: Noise;
}

struct Look {
    // Share of this fragment to remove.
    removal: f32,
    discarded: bool,
    view: u32,
}

fn opening(shape: vec4<f32>, lobe: Lobe, eye: vec3<f32>, ray: vec3<f32>, point: vec3<f32>, tight: f32) -> f32 {
    // Closest approach between the view ray and the axis. The distance is in meters at the
    // depth of the target, whatever the field of view.
    let axis = lobe.b.xyz - lobe.a.xyz;
    let offset = eye - lobe.a.xyz;
    let slope = dot(ray, axis);
    let spread = max(dot(axis, axis) - slope * slope, 1e-5);
    let s = clamp((dot(axis, offset) - slope * dot(ray, offset)) / spread, 0.0, 1.0);
    let target_point = lobe.a.xyz + axis * s;
    let along = dot(ray, target_point - eye);
    if along <= 0.0 {
        return 0.0;
    }
    let distance = length(eye + ray * along - target_point);
    let scale = mix(lobe.a.w, lobe.b.w, s) * mix(1.0, shape.z, tight);
    let cover = 1.0 - smoothstep(shape.x * scale, shape.y * scale, distance);
    // Walls behind the target and floors at its level are not in the way.
    let nearer = dot(target_point.xz - point.xz, normalize(ray.xz));
    let rise = point.y - (target_point.y - mix(lobe.more.x, lobe.more.y, s));
    return lobe.more.z * cover * smoothstep(0.15, 0.45, nearer) * smoothstep(0.5, 0.9, rise);
}

fn look(instance: u32, frag_coord: vec2<f32>, point: vec3<f32>) -> Look {
@if(BINDLESS)
    let slot = mesh[instance].material_and_lightmap_bind_group_slot & 0xffffu;
@if(BINDLESS)
    let index = dissolve_indices[slot].mask;
@if(BINDLESS)
    let shape = masks[index].shape;
@else
    let shape = mask.shape;
@if(BINDLESS)
    let grain = masks[index].grain;
@else
    let grain = mask.grain;
    var out = Look(0.0, false, u32(grain.z));
    let tag = get_tag(instance);
    let strength = f32(tag & 0xffu) / 255.0;
    // The body comes first.
    let count = min(u32(shape.w), select(LOBES, 1u, (tag & BODY_ONLY) != 0u));
    // Orthographic views are shadow maps.
    if strength == 0.0 || count == 0u || view.clip_from_view[3].w == 1.0 {
        return out;
    }
    let eye = view.world_position;
    let ray = normalize(point - eye);
    let tight = f32((tag >> 8u) & 0xffu) / 255.0;
    for (var i = 0u; i < count; i++) {
@if(BINDLESS)
        let lobe = masks[index].lobes[i];
@else
        let lobe = mask.lobes[i];
        out.removal = max(out.removal, opening(shape, lobe, eye, ray, point, tight));
        if out.removal >= 1.0 {
            break;
        }
    }
    out.removal *= strength;
    let cell = vec2<u32>(frag_coord / max(grain.y, 1.0)) % NOISE_SIDE;
@if(BINDLESS)
    let sample = noises[dissolve_indices[slot].noise].cells[cell.y * NOISE_SIDE + cell.x];
@else
    let sample = noise.cells[cell.y * NOISE_SIDE + cell.x];
    let threshold = mix(0.5, sample, grain.x);
    out.discarded = out.view != VIEW_MASK && threshold < out.removal;
    return out;
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let seen = look(in.instance_index, in.position.xy, in.world_position.xyz);
    if seen.view != VIEW_MASK && seen.removal > 0.0 {
        discard;
    }
    var out: FragmentOutput;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}

// Shadows of translucent materials. Everything drawn here casts one.
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let seen = look(in.instance_index, in.position.xy, in.world_position.xyz);
    if seen.discarded {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    if seen.view != VIEW_MASK && seen.removal > 0.0 {
        pbr_input.N = normalize(pbr_input.world_normal);
        pbr_input.clearcoat_N = pbr_input.N;
        pbr_input.diffuse_occlusion = vec3(PLAIN_OCCLUSION);
        pbr_input.specular_occlusion = PLAIN_OCCLUSION;
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    let tag = get_tag(in.instance_index);
    var tint = vec4(0.0);
    if seen.view == VIEW_MASK {
        tint = vec4(1.0, 0.1, 0.05, 0.85 * seen.removal);
    } else if seen.view == VIEW_PROTECTED && (tag & PROTECTED) != 0u {
        tint = vec4(0.1, 0.9, 0.3, 0.6);
    } else if seen.view == VIEW_CANDIDATES && (tag & 0xffu) != 0u {
        tint = mix(vec4(1.0, 0.45, 0.05, 0.6), vec4(0.2, 0.5, 1.0, 0.6), f32((tag >> 8u) & 0xffu) / 255.0);
    }
    // Lit colors carry the exposure of the scene, so the tint keeps their brightness.
    let bright = max(max(out.color.r, out.color.g), out.color.b);
    out.color = vec4(mix(out.color.rgb, tint.rgb * bright, tint.a), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
