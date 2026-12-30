// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Pen strokes: roads, routes and every letter on the map. A stroke has round
// ends and a width in pixels, or in metres if that is wider, so it is as crisp
// from over the whole island as from over one house. See `ink.rs`.

#import bevy_pbr::mesh_view_bindings::view

struct Pen {
    // Pixels to one drawn on a window 900 high, then how many metres one of
    // those is in the middle of the view.
    scale: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> pen: Pen;

struct Nib {
    // Where each end is, and in `a.w` what that means: 0 lying on the land,
    // 1 over everything, 2 on the glass, from -1 to 1 across and up it.
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
    // How far off that each end is drawn, in pixels, right and up.
    @location(2) off: vec4<f32>,
    // Half the width in pixels and in metres. Then between how many metres
    // to a pixel it is drawn at all.
    @location(3) style: vec4<f32>,
    @location(4) colour: vec4<f32>,
    @location(5) corner: vec2<f32>,
}

struct Mark {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) ends: vec4<f32>,
    @location(2) @interpolate(flat) half_width: f32,
    @location(3) @interpolate(flat) colour: vec4<f32>,
}

@vertex
fn vertex(v: Nib) -> Mark {
    var out: Mark;
    let glass = v.a.w > 1.5;
    let half_size = view.viewport.zw * 0.5;
    var a = v.a.xy;
    var b = v.b.xy;
    var depth = vec2<f32>(1.0);
    var show = 1.0;
    var metres = 1.0;
    if !glass {
        let ca = view.clip_from_world * vec4<f32>(v.a.xyz, 1.0);
        let cb = view.clip_from_world * vec4<f32>(v.b.xyz, 1.0);
        // Nothing on the map is behind the eye but what is far off it.
        if ca.w <= 0.0 || cb.w <= 0.0 {
            show = 0.0;
        }
        a = ca.xy / ca.w;
        b = cb.xy / cb.w;
        if v.a.w < 0.5 {
            // A shade nearer than the land it lies on.
            depth = vec2<f32>(ca.z / ca.w, cb.z / cb.w) * 1.01;
        }
        metres = ca.w / (view.clip_from_view[1][1] * half_size.y);
        // What comes and goes grows and shrinks. Strokes that cross would show
        // through each other if they faded.
        let m = pen.scale.y;
        show *= smoothstep(v.style.z * 0.88, v.style.z, m) * (1.0 - smoothstep(v.style.w * 0.88, v.style.w, m));
    }
    let size = pen.scale.x * show;
    let pa = a * half_size + v.off.xy * size;
    let pb = b * half_size + v.off.zw * size;
    var wide = v.style.x * size;
    if !glass {
        wide = max(wide, v.style.y / metres * show);
    }
    let along = pb - pa;
    var way = vec2<f32>(1.0, 0.0);
    if length(along) > 0.0001 {
        way = normalize(along);
    }
    let side = vec2<f32>(-way.y, way.x);
    let far_end = v.corner.x > 0.5;
    let at = select(pa, pb, far_end) + (way * (v.corner.x * 2.0 - 1.0) + side * v.corner.y) * (wide + 1.0);
    out.position = vec4<f32>(at / half_size, select(depth.x, depth.y, far_end), 1.0);
    if show <= 0.0 {
        out.position = vec4<f32>(2.0, 2.0, 0.5, 1.0);
    }
    out.at = at;
    out.ends = vec4<f32>(pa, pb);
    out.half_width = wide;
    out.colour = v.colour;
    return out;
}

@fragment
fn fragment(m: Mark) -> @location(0) vec4<f32> {
    let line = m.ends.zw - m.ends.xy;
    let p = m.at - m.ends.xy;
    let t = clamp(dot(p, line) / max(dot(line, line), 0.0001), 0.0, 1.0);
    let cover = clamp(m.half_width + 0.5 - length(p - line * t), 0.0, 1.0);
    let alpha = cover * m.colour.a;
    if alpha < 0.004 {
        discard;
    }
    return vec4<f32>(m.colour.rgb, alpha);
}
