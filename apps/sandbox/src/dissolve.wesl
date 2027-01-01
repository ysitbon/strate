// Removes or cuts whole masses, then opens what remains around the region that has to stay
// readable.
//
// Every section of a mass reads the same row of a table: two planes, and how much is gone of the
// band between them. At rest both planes are the same. The vertex stage lowers the box of a
// section to the upper plane, which leaves a closed solid. The fragment stage opens the band.
// Neither exists in shadow maps.
//
// The band opens along the line of sight: whether a point of it is gone depends on where the ray
// through it meets one level of the world, not on the point. A ray that goes through one face
// therefore goes through every other one, and never shows the inside of a wall. Where it enters
// what remains below, the shader draws the top that the cut will have at rest.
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
    mesh_functions,
    mesh_functions::get_tag,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(BINDLESS)
enable wgpu_binding_array;

const LOBES: u32 = 20u;
const NOISE_SIDE: u32 = 64u;

// Ambient occlusion measured on a wide flat surface, so that the grain blends into it.
const PLAIN_OCCLUSION: f32 = 0.87;

const PROTECTED: u32 = 0x8000u;
const BODY_ONLY: u32 = 0x10000u;
const DEPTH_SHIFT: u32 = 17u;
const NOT_A_BOX: u32 = 3u;
const SLOT_SHIFT: u32 = 23u;

// A solid that leaves a target this far on the near side cannot hide it.
const CLEAR: vec2<f32> = vec2(0.05, 0.3);

// The opening of a treatment of ADR-0004, mirrored by `study/radial.rs`. Height of the torso, then
// where the opening fades in: in front of the figure, and above the ground under its feet.
const TORSO: f32 = 1.1;
const IN_FRONT: vec2<f32> = vec2(0.05, 0.25);
const ABOVE: vec2<f32> = vec2(0.05, 0.25);

const VIEW_MASK: u32 = 2u;
const VIEW_PROTECTED: u32 = 3u;
const VIEW_CANDIDATES: u32 = 4u;
const VIEW_TARGETS: u32 = 5u;
const VIEW_REASONS: u32 = 6u;
const VIEW_MASSES: u32 = 7u;

struct Lobe {
    // Ends of the axis, then the scale of both radii at that end.
    a: vec4<f32>,
    b: vec4<f32>,
    // Height of each end above its ground, the weight, then what the lobe keeps in view.
    more: vec4<f32>,
}

struct Mask {
    // Inner radius, outer radius, share of both kept by tight sections, count of lobes.
    shape: vec4<f32>,
    // Noise intensity, pixels per noise cell, diagnostic view, softness of the band.
    grain: vec4<f32>,
    // Torso of the figure, then how open the radial opening is.
    torso: vec4<f32>,
    // Its inner and outer radius, 1 when it is measured across the line of sight, then the shade of
    // what a cut shows.
    radial: vec4<f32>,
    lobes: array<Lobe, 20>,
    // Two rows for each mass: reason and share gone with the upper plane, then the level where
    // the pattern lies still with the lower plane.
    slots: array<vec4<f32>, 1024>,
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

// Shadow maps have no access to the material.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
struct Mass {
    // Share gone of the band between both planes.
    gone: f32,
    reason: u32,
    // Slope along X and Z, then elevation at the origin.
    high: vec3<f32>,
    low: vec3<f32>,
    // Level of the world where the pattern lies still.
    anchor: f32,
    number: u32,
    view: u32,
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn mass_of(instance: u32) -> Mass {
    let number = get_tag(instance) >> SLOT_SHIFT;
@if(BINDLESS)
    let index = dissolve_indices[mesh[instance].material_and_lightmap_bind_group_slot & 0xffffu].mask;
@if(BINDLESS)
    let row = masks[index].slots[2u * number];
@if(BINDLESS)
    let below = masks[index].slots[2u * number + 1u];
@else
    let row = mask.slots[2u * number];
@if(!BINDLESS)
    let below = mask.slots[2u * number + 1u];
@if(BINDLESS)
    let view = u32(masks[index].grain.z);
@else
    let view = u32(mask.grain.z);
    let reason = floor(row.x * 0.5);
    return Mass(row.x - 2.0 * reason, u32(reason), row.yzw, below.yzw, below.x, number, view);
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn elevation(plane: vec3<f32>, at: vec2<f32>) -> f32 {
    return dot(plane.xy, at) + plane.z;
}

// Views that paint an opening instead of making it.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn is_painted(view: u32) -> bool {
    return view == VIEW_MASK || view == VIEW_TARGETS;
}

// Diagnostic views show every mass whole.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn is_whole(mass: Mass) -> bool {
    return mass.number == 0u || mass.view == VIEW_REASONS || mass.view == VIEW_MASSES
        || view.clip_from_view[3].w == 1.0;
}

struct Corner {
    world: vec4<f32>,
    clip: vec4<f32>,
}

// Places a vertex, lowered to the upper plane of its mass.
fn corner(instance: u32, local: vec3<f32>) -> Corner {
    let world_from_local = mesh_functions::get_world_from_local(instance);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(local, 1.0));
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT) {
    let mass = mass_of(instance);
    if !is_whole(mass) {
        // Vertical reach of the unit box along each of its axes.
        let rise = 0.5 * abs(vec3(world_from_local[0].y, world_from_local[1].y, world_from_local[2].y));
        let half = rise.x + rise.y + rise.z;
        let center = world_from_local[3].xyz;
        let level = elevation(mass.high, center.xz);
        let upright = max(max(rise.x, rise.y), rise.z) > 0.999 * half;
        // A leaning beam cannot be cut by moving its corners. It goes or stays as a whole.
        let reference = select(center.y, center.y - half, upright);
        if reference >= level {
            return Corner(world, vec4(2.0, 2.0, 2.0, 1.0));
        }
        if upright {
            let low = center.y - half;
            world.y = max(min(world.y, elevation(mass.high, world.xz)), min(world.y, low));
        }
    }
}
    return Corner(world, position_world_to_clip(world.xyz));
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    let vertex = decompress_vertex(raw, raw.instance_index);
    let placed = corner(raw.instance_index, vertex.position);
    var out: VertexOutput;
    out.world_position = placed.world;
    out.position = placed.clip;
@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, raw.instance_index);
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_COLORS)
    out.color = vertex.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

// Side of a patch of the band, in meters.
const PATCH: f32 = 0.7;

// One value in 0..1 for each cell, the same on every frame.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn hash(cell: vec2<i32>) -> f32 {
    var n = (bitcast<u32>(cell.x) * 0x9e3779b1u) ^ (bitcast<u32>(cell.y) * 0x85ebca77u);
    n = (n ^ (n >> 15u)) * 0xc2b2ae3du;
    return f32((n ^ (n >> 13u)) & 0xffffu) / 65535.0;
}

// Smooth noise in 0..1 between the cells.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn blotch(at: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(at));
    let f = fract(at);
    let u = f * f * (3.0 - 2.0 * f);
    let near = mix(hash(cell), hash(cell + vec2(1, 0)), u.x);
    let far = mix(hash(cell + vec2(0, 1)), hash(cell + vec2(1, 1)), u.x);
    return mix(near, far, u.y);
}

// What the band between both planes leaves of a fragment.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
struct Band {
    // Share of the fragment that is gone.
    share: f32,
    // Behind it, the ray enters what remains below, here.
    lands: bool,
    landing: vec3<f32>,
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn band_at(instance: u32, mass: Mass, softness: f32, point: vec3<f32>, ray: vec3<f32>) -> Band {
    var out = Band(0.0, false, point);
    if mass.gone == 0.0 || is_whole(mass) {
        return out;
    }
    let world_from_local = mesh_functions::get_world_from_local(instance);
    let center = world_from_local[3].xyz;
    let rise = 0.5 * abs(vec3(world_from_local[0].y, world_from_local[1].y, world_from_local[2].y));
    let half = rise.x + rise.y + rise.z;
    let upright = max(max(rise.x, rise.y), rise.z) > 0.999 * half;
    // What starts above the lower plane leaves whole, and a leaning beam is never cut.
    let reference = select(center.y, center.y - half, upright);
    let leaves = reference >= elevation(mass.low, center.xz);
    let above = point.y - elevation(mass.low, point.xz);
    if !leaves && (!upright || above <= 0.0) {
        return out;
    }
    if softness >= 1.0 {
        out.share = mass.gone;
    } else {
        let along = (mass.anchor - point.y) / min(ray.y, -0.05);
        let at = (point.xz + ray.xz * along) / PATCH;
        // Two sizes, spread so that the share of patches gone follows the time.
        let mixed = 0.7 * blotch(at) + 0.3 * blotch(at * 2.7 + 17.0);
        let threshold = smoothstep(0.15, 0.85, mixed);
        let front = mass.gone * (1.0 + softness) - threshold;
        out.share = select(step(0.0, front), clamp(front / max(softness, 1e-3), 0.0, 1.0), softness > 0.0);
    }
    if !leaves && out.share > 0.0 {
        let fall = dot(mass.low.xy, ray.xz) - ray.y;
        if fall > 1e-3 {
            let landing = point + ray * (above / fall);
            let offset = landing - center;
            var inside = true;
            for (var i = 0u; i < 3u; i++) {
                let axis = world_from_local[i].xyz;
                inside = inside && abs(dot(offset, axis)) <= 0.5 * dot(axis, axis) + 1e-4;
            }
            out.lands = inside;
            out.landing = landing;
        }
    }
    return out;
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
struct Look {
    // Share of this fragment removed by the opening and by its mass.
    removal: f32,
    discarded: bool,
    // The band is gone here and shows the top of what remains.
    lands: bool,
    landing: vec3<f32>,
    // Nothing of it is left to the grain: the depth pass draws it too.
    solid: bool,
    view: u32,
    // What the widest opening keeps in view.
    cause: u32,
}

// How far a target stands on the same side of the part as the eye. When it is positive, no line
// of sight to the target crosses the part. A section inside a part reads the outside of it: all
// sections have the same size along an axis.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn clearance(instance: u32, eye: vec3<f32>, target_point: vec3<f32>) -> f32 {
    let world_from_local = mesh_functions::get_world_from_local(instance);
    let depth = get_tag(instance) >> DEPTH_SHIFT;
    let center = world_from_local[3].xyz;
    var clear = -1e9;
    for (var i = 0u; i < 3u; i++) {
        let inside = (depth >> (2u * i)) & 3u;
        let size = length(world_from_local[i].xyz);
        let axis = world_from_local[i].xyz / size;
        let toward = dot(eye - center, axis);
        let half = size * (0.5 + f32(inside));
        if inside != NOT_A_BOX && abs(toward) > half {
            clear = max(clear, dot(target_point - center, axis) * sign(toward) - half);
        }
    }
    return clear;
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn opening(instance: u32, shape: vec4<f32>, lobe: Lobe, eye: vec3<f32>, ray: vec3<f32>, point: vec3<f32>, tight: f32) -> f32 {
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
    let open = lobe.more.z * cover * smoothstep(0.15, 0.45, nearer) * smoothstep(0.5, 0.9, rise);
    if open <= 0.0 {
        return 0.0;
    }
    return open * (1.0 - smoothstep(CLEAR.x, CLEAR.y, clearance(instance, eye, target_point)));
}

// Share of a fragment that the radial opening takes, if its part may open at all.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn radial_opening(torso: vec4<f32>, shape: vec4<f32>, eye: vec3<f32>, ray: vec3<f32>, point: vec3<f32>) -> f32 {
    let toward = torso.xyz - eye;
    let across = length(toward - ray * dot(toward, ray));
    let distance = select(length(point - torso.xyz), across, shape.z > 0.5);
    let cover = 1.0 - smoothstep(shape.x, shape.y, distance);
    // Nothing at the depth of the figure or behind it, nor below its ground.
    let depth = length(toward) - dot(point - eye, normalize(toward));
    let flat_depth = dot(torso.xz - point.xz, normalize(ray.xz));
    let front = smoothstep(IN_FRONT.x, IN_FRONT.y, depth) * smoothstep(IN_FRONT.x, IN_FRONT.y, flat_depth);
    return torso.w * cover * front * smoothstep(ABOVE.x, ABOVE.y, point.y - (torso.y - TORSO));
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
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
@if(BINDLESS)
    let torso = masks[index].torso;
@else
    let torso = mask.torso;
@if(BINDLESS)
    let radial = masks[index].radial;
@else
    let radial = mask.radial;
    var out = Look(0.0, false, false, point, true, u32(grain.z), 0u);
    let tag = get_tag(instance);
    let strength = f32(tag & 0xffu) / 255.0;
    // The body comes first.
    let count = min(u32(shape.w), select(LOBES, 1u, (tag & BODY_ONLY) != 0u));
    // Orthographic views are shadow maps.
    if view.clip_from_view[3].w == 1.0 || out.view == VIEW_REASONS || out.view == VIEW_MASSES {
        return out;
    }
    let mass = mass_of(instance);
    if (strength == 0.0 || (count == 0u && torso.w == 0.0)) && mass.gone == 0.0 {
        return out;
    }
    let eye = view.world_position;
    let ray = normalize(point - eye);
    let tight = f32((tag >> 8u) & 0x7fu) / 127.0;
    for (var i = 0u; i < count; i++) {
@if(BINDLESS)
        let lobe = masks[index].lobes[i];
@else
        let lobe = mask.lobes[i];
        let open = opening(instance, shape, lobe, eye, ray, point, tight);
        if open > out.removal {
            out.removal = open;
            out.cause = u32(lobe.more.w);
        }
        if out.removal >= 1.0 {
            break;
        }
    }
    if torso.w > 0.0 && strength > 0.0 {
        out.removal = max(out.removal, radial_opening(torso, radial, eye, ray, point));
    }
    let opened = out.removal * strength;
    let band = band_at(instance, mass, grain.w, point, ray);
    // A mass on its way out takes whatever the opening left.
    out.removal = 1.0 - (1.0 - opened) * (1.0 - band.share);
    let cell = vec2<u32>(frag_coord / max(grain.y, 1.0)) % NOISE_SIDE;
@if(BINDLESS)
    let sample = noises[dissolve_indices[slot].noise].cells[cell.y * NOISE_SIDE + cell.x];
@else
    let sample = noise.cells[cell.y * NOISE_SIDE + cell.x];
    let threshold = mix(0.5, sample, grain.x);
    if is_painted(out.view) {
        return out;
    }
    out.lands = band.lands && threshold < band.share;
    out.landing = band.landing;
    out.discarded = threshold < select(out.removal, opened, out.lands);
    out.solid = opened == 0.0 && (band.share == 0.0 || (band.share == 1.0 && band.lands));
    return out;
}

// Normal of the top left by a cut.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn cap_normal(instance: u32) -> vec3<f32> {
    let plane = mass_of(instance).low;
    return normalize(vec3(-plane.x, 1.0, -plane.y));
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let seen = look(in.instance_index, in.position.xy, in.world_position.xyz);
    if !seen.solid {
        discard;
    }
    var out: FragmentOutput;
@if(NORMAL_PREPASS)
    let normal = select(normalize(in.world_normal), cap_normal(in.instance_index), seen.lands);
    out.normal = vec4(normal * 0.5 + vec3(0.5), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}

@if(!PREPASS_PIPELINE)
fn section_shade(instance: u32) -> f32 {
@if(BINDLESS)
    return masks[dissolve_indices[mesh[instance].material_and_lightmap_bind_group_slot & 0xffffu].mask].radial.w;
@else
    return mask.radial.w;
}

@if(!PREPASS_PIPELINE)
fn target_color(cause: u32) -> vec3<f32> {
    switch cause {
        case 0u: { return vec3(1.0, 0.35, 0.05); }
        case 1u: { return vec3(0.1, 0.45, 1.0); }
        case 2u: { return vec3(0.65, 0.25, 0.9); }
        default: { return vec3(0.15, 0.85, 0.35); }
    }
}

@if(!PREPASS_PIPELINE)
fn reason_color(reason: u32) -> vec3<f32> {
    switch reason {
        case 0u: { return vec3(0.25, 0.55, 1.0); }
        case 1u: { return vec3(0.2, 0.9, 0.45); }
        case 2u: { return vec3(1.0, 0.35, 0.15); }
        case 3u: { return vec3(0.95, 0.8, 0.2); }
        default: { return vec3(0.7, 0.35, 0.95); }
    }
}

// Shadows of translucent materials. Everything drawn here casts one.
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(input: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = input;
    let seen = look(in.instance_index, in.position.xy, in.world_position.xyz);
    if seen.discarded {
        discard;
    }
    if seen.lands {
        in.world_position = vec4(seen.landing, 1.0);
        in.world_normal = cap_normal(in.instance_index);
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    let mass = mass_of(in.instance_index);
    let level = elevation(mass.high, in.world_position.xz);
    if seen.lands || (!is_whole(mass) && in.world_normal.y > 0.5 && in.world_position.y > level - 0.005) {
        pbr_input.material.base_color = vec4(pbr_input.material.base_color.rgb * section_shade(in.instance_index), 1.0);
    }
    if !seen.solid {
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
    } else if seen.view == VIEW_TARGETS {
        tint = vec4(target_color(seen.cause), 0.85 * seen.removal);
    } else if seen.view == VIEW_PROTECTED && (tag & PROTECTED) != 0u {
        tint = vec4(0.1, 0.9, 0.3, 0.6);
    } else if seen.view == VIEW_CANDIDATES && (tag & 0xffu) != 0u {
        tint = mix(vec4(1.0, 0.45, 0.05, 0.6), vec4(0.2, 0.5, 1.0, 0.6), f32((tag >> 8u) & 0x7fu) / 127.0);
    }
    if mass.number != 0u && seen.view == VIEW_REASONS {
        tint = vec4(reason_color(mass.reason), 0.7);
        // The part of a mass that stays, below its cut.
        if mass.gone == 0.0 && in.world_position.y < level {
            tint = vec4(tint.rgb, 0.25);
        }
    } else if mass.number != 0u && seen.view == VIEW_MASSES {
        // Successive numbers get distant hues.
        let hue = fract(f32(mass.number) * 0.618034) * 6.0;
        tint = vec4(clamp(abs((hue + vec3(0.0, 4.0, 2.0)) % vec3(6.0) - 3.0) - 1.0, vec3(0.05), vec3(1.0)), 0.7);
    }
    // Lit colors carry the exposure of the scene, so the tint keeps their brightness.
    let bright = max(max(out.color.r, out.color.g), out.color.b);
    out.color = vec4(mix(out.color.rgb, tint.rgb * bright, tint.a), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
