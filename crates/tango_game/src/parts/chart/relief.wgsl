// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The land as a map has it: tinted by height, shaded from the north-west and
// ruled with contours. The heights are the island's own, a sounding every
// 8 m, with a smooth curve through them.

#import bevy_pbr::forward_io::VertexOutput

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var heights: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var cover_sampler: sampler;
// How high the sea stands, in x.
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> tide: vec4<f32>;

const CELL: f32 = 8.0;
const LAST: vec2<i32> = vec2<i32>(512, 704);
const WORLD: vec2<f32> = vec2<f32>(4096.0, 5632.0);

fn sounding(i: vec2<i32>) -> f32 {
    return textureLoad(heights, clamp(i, vec2<i32>(0), LAST), 0).r;
}

// Height, and how it changes going east and south.
fn land(p: vec2<f32>) -> vec3<f32> {
    let g = p / CELL;
    let i = vec2<i32>(floor(g));
    let f = fract(g);
    let f2 = f * f;
    let f3 = f2 * f;
    var w: array<vec2<f32>, 4>;
    w[0] = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    w[1] = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    w[2] = (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0;
    w[3] = f3 / 6.0;
    var d: array<vec2<f32>, 4>;
    d[0] = (-1.0 + 2.0 * f - f2) * 0.5;
    d[1] = (-4.0 * f + 3.0 * f2) * 0.5;
    d[2] = (1.0 + 2.0 * f - 3.0 * f2) * 0.5;
    d[3] = f2 * 0.5;
    var out = vec3<f32>(0.0);
    for (var z = 0; z < 4; z++) {
        for (var x = 0; x < 4; x++) {
            let h = sounding(i + vec2<i32>(x - 1, z - 1));
            out += h * vec3<f32>(w[x].x * w[z].y, d[x].x * w[z].y / CELL, w[x].x * d[z].y / CELL);
        }
    }
    return out;
}

fn paint(r: f32, g: f32, b: f32) -> vec3<f32> {
    return pow(vec3<f32>(r, g, b) / 255.0, vec3<f32>(2.2));
}

// A line `wide` pixels across wherever `v` is a whole number. `slope` is how
// much `v` changes over a pixel: where that is too much there is no line.
fn ruled(v: f32, slope: f32, wide: f32) -> f32 {
    let off = abs(fract(v + 0.5) - 0.5) / max(slope, 0.00001);
    return clamp(wide * 0.5 + 0.5 - off, 0.0, 1.0) * (1.0 - smoothstep(0.2, 0.42, slope));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let g = land(p);
    let h = g.x;
    // Metres to a pixel here, and height to a pixel.
    let metres = max(max(length(dpdx(p)), length(dpdy(p))), 0.0001);
    let rise = max(fwidth(h), 0.00001);
    let stuff = textureSample(cover, cover_sampler, p / WORLD);
    let beyond = any(p < vec2<f32>(0.0)) || any(p > WORLD);

    // The sea, in steps like a chart.
    let open_sea = paint(150.0, 195.0, 202.0);
    var sea = paint(196.0, 224.0, 218.0);
    sea = mix(sea, paint(171.0, 210.0, 211.0), smoothstep(-0.5, 0.5, (-h - 3.0) / rise));
    sea = mix(sea, open_sea, smoothstep(-0.5, 0.5, (-h - 10.0) / rise));
    sea = mix(sea, paint(133.0, 181.0, 192.0), smoothstep(-0.5, 0.5, (-h - 25.0) / rise));
    if beyond {
        return vec4<f32>(open_sea, 1.0);
    }

    // Grass, heath, bare hill, snow.
    var ground = paint(214.0, 220.0, 168.0);
    ground = mix(ground, paint(203.0, 206.0, 148.0), smoothstep(8.0, 60.0, h));
    ground = mix(ground, paint(219.0, 199.0, 146.0), smoothstep(60.0, 150.0, h));
    ground = mix(ground, paint(202.0, 172.0, 135.0), smoothstep(150.0, 280.0, h));
    ground = mix(ground, paint(214.0, 203.0, 190.0), smoothstep(290.0, 390.0, h));
    ground = mix(ground, paint(244.0, 242.0, 236.0), smoothstep(390.0, 460.0, h));
    ground = mix(ground, paint(150.0, 178.0, 128.0), stuff.r * 0.8);
    ground = mix(ground, paint(186.0, 176.0, 164.0), stuff.g * 0.45);
    // Sand along the shore, and where the wind has heaped it up.
    let blown = smoothstep(0.7, 0.9, min(stuff.r, stuff.g));
    ground = mix(ground, paint(236.0, 222.0, 182.0), max(blown, 1.0 - smoothstep(1.6, 2.8, h)));
    // What the tide has only lent is darker, and wet.
    ground = mix(ground, paint(205.0, 188.0, 148.0), 1.0 - smoothstep(-0.1, 0.1, h));
    // Young lava is dark and stippled, right down to the sea.
    let lava = smoothstep(0.3, 0.6, min(stuff.g, stuff.b));
    if lava > 0.0 {
        let cell = p / 11.0 + vec2<f32>(0.5 * floor(p.y / 11.0), 0.0);
        let spot = clamp((1.7 - length(fract(cell) - 0.5) * 11.0) / metres + 0.5, 0.0, 1.0);
        let seen = 1.0 - smoothstep(1.6, 3.0, metres);
        ground = mix(ground, paint(152.0, 143.0, 141.0), lava * 0.9);
        ground = mix(ground, paint(96.0, 86.0, 88.0), lava * spot * seen * 0.7);
    }
    // Bog is ruled with short blue strokes.
    if stuff.b > 0.01 && lava <= 0.0 {
        let row = floor(p.y / 9.0);
        let dash = 1.0 - smoothstep(0.30, 0.36, abs(fract(p.x / 26.0 + row * 0.37) - 0.5));
        let line = clamp(1.4 - abs(fract(p.y / 9.0) - 0.5) * 9.0 / metres, 0.0, 1.0);
        let seen = 1.0 - smoothstep(1.2, 2.4, metres);
        ground = mix(ground, paint(176.0, 200.0, 178.0), stuff.b * 0.35);
        ground = mix(ground, paint(84.0, 136.0, 156.0), line * dash * stuff.b * seen * 0.8);
    }

    // Lakes lie flat: no shade on them, and no contours over them.
    let wade = (stuff.a - 0.5) / max(fwidth(stuff.a), 0.00001);
    let lake = smoothstep(-0.5, 0.5, wade);

    // The light comes over the left shoulder, as it does on every map.
    let sun = normalize(vec3<f32>(-0.62, 0.95, -0.55));
    let n = normalize(vec3<f32>(-g.y * 1.5, 1.0, -g.z * 1.5));
    let lit = dot(n, sun) / sun.y;
    var shade = mix(0.42, 1.0, clamp(lit, 0.0, 1.0));
    if lit > 1.0 {
        shade = mix(1.0, 1.13, min((lit - 1.0) * 1.6, 1.0));
    }
    // Shadows are a little blue.
    ground *= mix(vec3<f32>(shade * 0.93, shade * 0.96, shade * 1.1), vec3<f32>(shade), smoothstep(0.5, 1.0, shade));

    // Contours: every 50 m from afar, every 10 m nearer and every 2 m nearer yet.
    let ink = mix(paint(142.0, 92.0, 52.0), paint(112.0, 108.0, 112.0), smoothstep(300.0, 400.0, h));
    let far = ruled(h / 50.0, rise / 50.0, 1.7) * 0.85;
    let middle = ruled(h / 10.0, rise / 10.0, 1.0) * 0.55 * (1.0 - smoothstep(2.6, 4.2, metres));
    let near = ruled(h / 2.0, rise / 2.0, 0.8) * 0.32 * (1.0 - smoothstep(0.42, 0.75, metres));
    ground = mix(ground, ink, max(far, max(middle, near)));

    let shore = paint(52.0, 88.0, 98.0);
    ground = mix(ground, paint(150.0, 205.0, 208.0), lake);
    ground = mix(ground, shore, clamp(1.6 - abs(wade), 0.0, 1.0) * 0.9);
    let dry = (h - tide.x) / rise;
    var out = mix(sea, ground, smoothstep(-0.5, 0.5, dry));
    out = mix(out, shore, clamp(1.6 - abs(dry), 0.0, 1.0) * 0.9);
    // Squares of half a kilometre, to judge distance by.
    let q = p / 500.0;
    let square = max(ruled(q.x, metres / 500.0, 1.0), ruled(q.y, metres / 500.0, 1.0));
    return vec4<f32>(mix(out, shore, square * 0.16), 1.0);
}
