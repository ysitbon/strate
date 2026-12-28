// Draws the figure through whatever still hides it, as a flat shape.
//
// The depth drawn before the main pass tells what stands in front. The figure is part of that
// depth, so a surface found in the room it takes up is the figure itself, and hides nothing.
//
// A mass on its way out is a grain, which that depth leaves out. The depth of the main pass has
// it, and the pipeline only draws what lies behind that one. So where the figure itself is in
// front, the shape is placed just before it, and shows on the grain alone.

import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world, position_world_to_clip},
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;
import bevy_pbr::render::forward_io::{Vertex, decompress_vertex};

struct Shape {
    color: vec4<f32>,
    // Radius and height of the room taken by the body.
    body: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> shape: Shape;

struct Point {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) feet: vec3<f32>,
}

@vertex
fn vertex(raw: Vertex) -> Point {
    let vertex = decompress_vertex(raw, raw.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(raw.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    return Point(position_world_to_clip(world.xyz), world_from_local[3].xyz);
}

struct Drawn {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Depth is reversed: what is nearer has a larger value.
const JUST_BEFORE: f32 = 1.00001;

@fragment
fn fragment(in: Point) -> Drawn {
@if(DEPTH_PREPASS) {
    let front = prepass_depth(in.position, 0u);
    let ndc = frag_coord_to_ndc(in.position);
    let offset = position_ndc_to_world(vec3(ndc.xy, front)) - in.feet;
    let itself = length(offset.xz) < shape.body.x && offset.y > 0.0 && offset.y < shape.body.y;
    if front <= in.position.z || itself {
        return Drawn(shape.color, max(front, in.position.z) * JUST_BEFORE);
    }
    return Drawn(shape.color, in.position.z);
}
@else {
    discard;
}
}
