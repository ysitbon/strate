// Removes or cuts whole masses, then opens what remains around the region that has to stay
// readable.
//
// Every section of a mass reads the same row of a table. The vertex stage lowers the box of a
// section to the cut plane of its row, which leaves a closed solid. The fragment stage draws
// the share of a mass that is on its way out as a grain. Neither exists in shadow maps.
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
const PLACES: u32 = 16u;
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

// Solid matter shown by a cut. Warm, so that it never passes for a floor or a roof.
const SECTION_COLOR: vec3<f32> = vec3(0.3, 0.215, 0.16);
// The line around an opening. Darker, because it often runs across a sunlit roof.
const EDGE_COLOR: vec3<f32> = vec3(0.1, 0.065, 0.045);

// Width of the line that marks where a mass was opened, in meters at the depth of the place.
const EDGE: f32 = 0.08;

// A box this close to the outline of a place touches it, in meters.
const TOUCH: f32 = 0.5;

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

// The room above a floor that has to stay in sight.
struct Place {
    // Slope along X and Z, elevation at the origin, height.
    base: vec4<f32>,
    // Count of sides, then the line beyond which what stands inside is in the way too.
    shape: vec4<f32>,
    // Inward normal, the offset that makes a point inside positive, then the height up to which
    // the foot of a wall stays.
    sides: array<vec4<f32>, 12>,
}

struct Slot {
    // Reason and share removed, then the cut plane.
    mass: vec4<f32>,
    // How far it opens for each place, one byte each.
    opens: vec4<u32>,
}

struct Mask {
    // Inner radius, outer radius, share of both kept by tight sections, count of lobes.
    shape: vec4<f32>,
    // Noise intensity, pixels per noise cell, diagnostic view.
    grain: vec4<f32>,
    lobes: array<Lobe, 20>,
    places: array<Place, 16>,
    // One row for each mass that gives way.
    slots: array<Slot, 512>,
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
    // Share of the whole mass to remove.
    removal: f32,
    reason: u32,
    // Slope along X and Z, then elevation at the origin.
    plane: vec3<f32>,
    number: u32,
    view: u32,
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn mass_of(instance: u32) -> Mass {
    let number = get_tag(instance) >> SLOT_SHIFT;
@if(BINDLESS)
    let index = dissolve_indices[mesh[instance].material_and_lightmap_bind_group_slot & 0xffffu].mask;
@if(BINDLESS)
    let row = masks[index].slots[number].mass;
@else
    let row = mask.slots[number].mass;
@if(BINDLESS)
    let view = u32(masks[index].grain.z);
@else
    let view = u32(mask.grain.z);
    let reason = floor(row.x * 0.5);
    return Mass(row.x - 2.0 * reason, u32(reason), row.yzw, number, view);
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

// Places a vertex, lowered to the cut plane when its section is cut.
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
        let level = elevation(mass.plane, center.xz);
        let upright = max(max(rise.x, rise.y), rise.z) > 0.999 * half;
        // A leaning beam cannot be cut by moving its corners. It goes or stays as a whole.
        let reference = select(center.y, center.y - half, upright);
        if mass.removal >= 1.0 || reference >= level {
            return Corner(world, vec4(2.0, 2.0, 2.0, 1.0));
        }
        if upright {
            let low = center.y - half;
            world.y = max(min(world.y, elevation(mass.plane, world.xz)), min(world.y, low));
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

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
struct Look {
    // Share of this fragment to remove.
    removal: f32,
    discarded: bool,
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

// Whether a point stands between the eye and a place, outside of it or in front. Mirrors
// `Prism::is_hidden_by`. The place is that much larger on every side. It is read where it lies:
// a copy of it for every fragment costs more than all the rest.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn stands_before(instance: u32, index: u32, number: u32, raised: f32, larger: f32, eye: vec3<f32>, point: vec3<f32>) -> bool {
@if(BINDLESS)
    let base = masks[index].places[number].base;
@else
    let base = mask.places[number].base;
@if(BINDLESS)
    let shape = masks[index].places[number].shape;
@else
    let shape = mask.places[number].shape;
    let step = point - eye;
    let above = eye.y - dot(base.xy, eye.xz) - base.z + larger;
    let climb = step.y - dot(base.xy, step.xz);
    var foot = 0.0;
    var enter = -1e9;
    var leave = 1e9;
    let count = u32(shape.x);
    for (var i = 0u; i < count + 2u; i++) {
        var line = vec2(above, climb);
        if i < count {
@if(BINDLESS)
            let side = masks[index].places[number].sides[i];
@else
            let side = mask.places[number].sides[i];
            foot = side.w;
            line = vec2(dot(side.xy, eye.xz) + side.z + larger, dot(side.xy, step.xz));
        } else if i > count {
            line = vec2(base.w * raised + 2.0 * larger - above, -climb);
        }
        if abs(line.y) < 1e-9 {
            if line.x < 0.0 {
                return false;
            }
        } else if line.y > 0.0 {
            enter = max(enter, -line.x / line.y);
        } else {
            leave = min(leave, -line.x / line.y);
        }
        if enter >= leave || leave <= 1.0 {
            return false;
        }
    }
    let front = dot(shape.yz, point.xz) + shape.w > 0.0;
    if enter + 1e-5 >= leave || !(enter > 1.0 || (front && leave > 1.0)) {
        return false;
    }
    // The foot of a wall that touches the place stays. The answer is the same for all points of
    // the box on one line of sight, so that no cut shows its inside.
    if above - larger + climb * enter >= foot - larger {
        return true;
    }
    if ((get_tag(instance) >> DEPTH_SHIFT) & 0x3fu) == 0x3fu {
        // A floor has a mesh of its own. It is thin, so its two faces are close.
        return length(step) * (enter - 1.0) >= 2.0 * TOUCH;
    }
    let world_from_local = mesh_functions::get_world_from_local(instance);
    let offset = eye + step * enter - world_from_local[3].xyz;
    var beyond = vec3(0.0);
    for (var i = 0u; i < 3u; i++) {
        let size = length(world_from_local[i].xyz);
        beyond[i] = max(abs(dot(offset, world_from_local[i].xyz / size)) - 0.5 * size, 0.0);
    }
    return length(beyond) >= TOUCH;
}

// Whether the row of a section opens it at this point.
@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
fn opens_for_a_place(instance: u32, larger: f32, eye: vec3<f32>, point: vec3<f32>) -> bool {
    let mass = mass_of(instance);
    if is_whole(mass) {
        return false;
    }
    let number = mass.number;
@if(BINDLESS)
    let index = dissolve_indices[mesh[instance].material_and_lightmap_bind_group_slot & 0xffffu].mask;
@if(BINDLESS)
    let opens = masks[index].slots[number].opens;
@else
    let opens = mask.slots[number].opens;
@if(!BINDLESS)
    let index = 0u;
    for (var word = 0u; word < PLACES / 4u; word++) {
        var rest = opens[word];
        while rest != 0u {
            let byte = firstTrailingBit(rest) / 8u;
            let share = f32((rest >> (8u * byte)) & 0xffu) / 255.0;
            rest &= ~(0xffu << (8u * byte));
            if stands_before(instance, index, 4u * word + byte, share, larger, eye, point) {
                return true;
            }
        }
    }
    return false;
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
    var out = Look(0.0, false, u32(grain.z), 0u);
    let tag = get_tag(instance);
    let strength = f32(tag & 0xffu) / 255.0;
    // The body comes first.
    let count = min(u32(shape.w), select(LOBES, 1u, (tag & BODY_ONLY) != 0u));
    // Orthographic views are shadow maps.
    if view.clip_from_view[3].w == 1.0 || out.view == VIEW_REASONS || out.view == VIEW_MASSES {
        return out;
    }
    let eye = view.world_position;
    // Slightly wider in the prepass, so that no pixel keeps the depth of what is not drawn.
@if(PREPASS_PIPELINE)
    let larger = 0.01;
@else
    let larger = 0.0;
    if opens_for_a_place(instance, larger, eye, point) {
        out.removal = 1.0;
        out.discarded = !is_painted(out.view);
        return out;
    }
    let mass = mass_of(instance);
    if (strength == 0.0 || count == 0u) && mass.removal == 0.0 {
        return out;
    }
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
    // A mass on its way out takes whatever the opening left.
    out.removal = 1.0 - (1.0 - out.removal * strength) * (1.0 - mass.removal);
    let cell = vec2<u32>(frag_coord / max(grain.y, 1.0)) % NOISE_SIDE;
@if(BINDLESS)
    let sample = noises[dissolve_indices[slot].noise].cells[cell.y * NOISE_SIDE + cell.x];
@else
    let sample = noise.cells[cell.y * NOISE_SIDE + cell.x];
    let threshold = mix(0.5, sample, grain.x);
    out.discarded = !is_painted(out.view) && threshold < out.removal;
    return out;
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let seen = look(in.instance_index, in.position.xy, in.world_position.xyz);
    if !is_painted(seen.view) && seen.removal > 0.0 {
        discard;
    }
    var out: FragmentOutput;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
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
        // Opens for a place, then for the figure alone.
        case 4u: { return vec3(1.0, 0.35, 0.15); }
        case 5u: { return vec3(0.9, 0.2, 0.75); }
        // Stays: hides little, stands alone, leads on.
        case 6u: { return vec3(0.2, 0.75, 0.45); }
        case 7u: { return vec3(0.95, 0.8, 0.2); }
        default: { return vec3(0.25, 0.55, 1.0); }
    }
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
    let mass = mass_of(in.instance_index);
    let level = elevation(mass.plane, in.world_position.xz);
    if !is_whole(mass) && in.world_normal.y > 0.5 && in.world_position.y > level - 0.005 {
        pbr_input.material.base_color = vec4(SECTION_COLOR, 1.0);
    }
    if opens_for_a_place(in.instance_index, EDGE, view.world_position, in.world_position.xyz) {
        pbr_input.material.base_color = vec4(EDGE_COLOR, 1.0);
    }
    if !is_painted(seen.view) && seen.removal > 0.0 {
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
        if mass.removal == 0.0 && level < 1e6 && in.world_position.y < level {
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
