// Settlement grass that bends with the kernel's wind (wind_grass.rs).
// uv.x carries the tuft's shelter for each of the eight wind sectors, two bits
// each (0 open .. 3 deep lee); uv.y is the vertex's height above its root.
// Gust bands run downwind across open ground; the lee barely stirs.
#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::globals,
}

// Keep in sync with wind_grass.rs's Gust uniform.
struct Gust {
    // xy: downwind direction (x east, z south); z: strength 0..1; w: sector.
    wind: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> gust: Gust;

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0)
    );
    var lean = 0.0;
#ifdef VERTEX_UVS_A
    let h = vertex.uv.y;
    let mask = u32(vertex.uv.x + 0.5);
    let sector = u32(gust.wind.w + 0.5) % 8u;
    let shelter = f32((mask >> (sector * 2u)) & 3u) / 3.0;
    let down = gust.wind.xy;
    let s = gust.wind.z;
    let t = globals.time;
    // Bands of gust about 19 m apart sweep downwind, faster in more wind.
    let along = dot(world.xz, down);
    let band = 0.5 + 0.5 * sin(along * 0.33 - t * (0.9 + 2.8 * s));
    let surge = band * band * band;
    let flutter = sin(t * (2.5 + 6.0 * s) + world.x * 1.7 + world.z * 2.3);
    let exposure = 1.0 - 0.92 * shelter;
    lean = exposure * s * (0.6 + 0.55 * surge + 0.12 * flutter);
    // Still air: a slow breath, the same in the lee and in the open.
    let breath = 0.05 * sin(t * 0.8 + world.x * 0.37 + world.z * 0.29);
    let across = vec2<f32>(-down.y, down.x);
    // The blade curves over: low on the stem barely moves, the tip most.
    let a = clamp(lean, 0.0, 1.25) * min(h / 0.9, 1.0);
    let over = h * sin(a);
    let drop = h * (1.0 - cos(a));
    let sway = (breath + 0.06 * s * exposure * flutter) * h;
    world = vec4<f32>(
        world.x + down.x * over + across.x * sway,
        world.y - drop,
        world.z + down.y * over + across.y * sway,
        1.0
    );
    out.uv = vertex.uv;
    lean = a;
#endif
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex.instance_index
    );
#endif
#ifdef VERTEX_UVS_B
    out.uv_b = vertex.uv_b;
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex.instance_index
    );
#endif
#ifdef VERTEX_COLORS
    // Blades bent hard show their pale, straw-coloured backs.
    let pale = vec4<f32>(0.80, 0.76, 0.48, 1.0);
    out.color = mix(vertex.color, pale, clamp(lean * 0.75, 0.0, 0.75));
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex.instance_index,
        world_from_local[3]
    );
#endif
    return out;
}
