// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pen and ink. Everything drawn over the land on the map is strokes: gather
//! them in an `Ink`, in the order they go down, and make one mesh of them.
//! `ink.wgsl` says how each is drawn.

use super::letters;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexFormat};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("3f0a86d1-5b7c-4e29-9a14-c6d2e80b7f35");

const A: MeshVertexAttribute = MeshVertexAttribute::new("InkA", 0x1a6b_0001, VertexFormat::Float32x4);
const B: MeshVertexAttribute = MeshVertexAttribute::new("InkB", 0x1a6b_0002, VertexFormat::Float32x4);
const OFF: MeshVertexAttribute = MeshVertexAttribute::new("InkOff", 0x1a6b_0003, VertexFormat::Float32x4);
const STYLE: MeshVertexAttribute = MeshVertexAttribute::new("InkStyle", 0x1a6b_0004, VertexFormat::Float32x4);
const COLOUR: MeshVertexAttribute = MeshVertexAttribute::new("InkColour", 0x1a6b_0005, VertexFormat::Float32x4);
const CORNER: MeshVertexAttribute = MeshVertexAttribute::new("InkCorner", 0x1a6b_0006, VertexFormat::Float32x2);

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Pen {
    #[uniform(0)]
    pub scale: Vec4,
    /// Which goes down first: the lower.
    pub order: f32,
}

impl Material for Pen {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn depth_bias(&self) -> f32 {
        self.order * 1.0e6
    }
    fn specialize(_: &MaterialPipeline, to: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let places: Vec<_> = [A, B, OFF, STYLE, COLOUR, CORNER].iter().enumerate().map(|(k, a)| a.at_shader_location(k as u32)).collect();
        to.vertex.buffers = vec![layout.0.get_layout(&places)?];
        to.primitive.cull_mode = None;
        Ok(())
    }
}

/// What a stroke is fixed to.
#[derive(Clone, Copy)]
pub enum On {
    /// Lies on the land, and goes behind a hill.
    Land(Vec3),
    /// Stands over everything.
    Over(Vec3),
    /// On the glass, from -1 to 1 across it and up it.
    Glass(Vec2),
}

impl On {
    fn at(self) -> [f32; 4] {
        match self {
            On::Land(p) => p.extend(0.0).to_array(),
            On::Over(p) => p.extend(1.0).to_array(),
            On::Glass(p) => [p.x, p.y, 0.0, 2.0],
        }
    }
}

/// Seen from any height.
pub const ALWAYS: [f32; 2] = [0.0, 1.0e6];

pub fn colour(hex: u32) -> [f32; 4] {
    let c = |by: u32| ((hex >> by & 0xff) as f32 / 255.0).powf(2.2);
    [c(16), c(8), c(0), 1.0]
}

#[derive(Clone, Copy)]
struct Nib {
    a: [f32; 4],
    b: [f32; 4],
    off: [f32; 4],
    style: [f32; 4],
    colour: [f32; 4],
}

/// How something is lettered.
#[derive(Clone, Copy)]
pub struct Hand {
    /// How high a capital is, in pixels.
    pub cap: f32,
    /// More than usual between the letters, in tenths of that.
    pub spread: f32,
    /// How far the letters lean.
    pub lean: f32,
    pub ink: u32,
    /// What is laid round the letters to keep the map off them.
    pub halo: Option<u32>,
    /// Metres to a pixel between which it shows.
    pub shows: [f32; 2],
}

impl Hand {
    pub fn plain(cap: f32, ink: u32) -> Hand {
        Hand { cap, spread: 0.0, lean: 0.0, ink, halo: None, shows: ALWAYS }
    }

    pub fn width(&self, text: &str) -> f32 {
        letters::width(text, self.spread) * self.cap / 10.0
    }
}

#[derive(Clone, Default)]
pub struct Ink(Vec<Nib>);

impl Ink {
    /// Along the ground or over it, this many pixels wide and at least so many metres.
    pub fn line(&mut self, a: On, b: On, wide: f32, metres: f32, rgba: [f32; 4], shows: [f32; 2]) {
        self.0.push(Nib { a: a.at(), b: b.at(), off: [0.0; 4], style: [wide * 0.5, metres * 0.5, shows[0], shows[1]], colour: rgba });
    }

    /// Beside something, from one offset to another in pixels.
    pub fn stroke(&mut self, on: On, a: Vec2, b: Vec2, wide: f32, rgba: [f32; 4], shows: [f32; 2]) {
        self.0.push(Nib { a: on.at(), b: on.at(), off: [a.x, a.y, b.x, b.y], style: [wide * 0.5, 0.0, shows[0], shows[1]], colour: rgba });
    }

    /// A line of lettering, its foot starting at `from`.
    pub fn write(&mut self, on: On, from: Vec2, text: &str, hand: Hand) {
        let unit = hand.cap / 10.0;
        let mut strokes = Vec::new();
        let set = |p: Vec2| from + Vec2::new(p.x + p.y * hand.lean, p.y) * unit;
        letters::write(text, hand.spread, |a, b| strokes.push((set(a), set(b))));
        let wide = (hand.cap * 0.135).max(1.1);
        // All of the halo first, or each letter would eat into the last.
        for (rgb, more) in hand.halo.map(|h| (h, 4.5)).into_iter().chain([(hand.ink, 0.0)]) {
            for &(a, b) in &strokes {
                self.stroke(on, a, b, wide + more, colour(rgb), hand.shows);
            }
        }
    }

    pub fn centred(&mut self, on: On, at: Vec2, text: &str, hand: Hand) {
        self.write(on, at - Vec2::X * hand.width(text) * 0.5, text, hand);
    }

    pub fn mesh(&self) -> Mesh {
        const CORNERS: [[f32; 2]; 4] = [[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, 1.0]];
        // A mesh has to have something in it.
        let none = [Nib { a: [2.0, 2.0, 0.0, 2.0], b: [2.0, 2.0, 0.0, 2.0], off: [0.0; 4], style: [0.0; 4], colour: [0.0; 4] }];
        let nibs = if self.0.is_empty() { &none[..] } else { &self.0[..] };
        let four = |f: fn(&Nib) -> [f32; 4]| nibs.iter().flat_map(|n| [f(n); 4]).collect::<Vec<_>>();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(A, four(|n| n.a))
            .with_inserted_attribute(B, four(|n| n.b))
            .with_inserted_attribute(OFF, four(|n| n.off))
            .with_inserted_attribute(STYLE, four(|n| n.style))
            .with_inserted_attribute(COLOUR, four(|n| n.colour))
            .with_inserted_attribute(CORNER, nibs.iter().flat_map(|_| CORNERS).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32((0..nibs.len() as u32).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|c| k * 4 + c)).collect()))
    }
}
