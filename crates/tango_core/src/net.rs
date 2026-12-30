// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The roads as a net to find a way through. Which points join which is
//! worked out once, the first time anybody asks the way: roads do not move,
//! and everybody on the island asks many times a day. Bridges are in it from
//! the start, and count from the day they are finished.

use crate::world::spans::Span;
use crate::world::{Road, Surface};
use glam::{Vec2, Vec3Swizzles};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

#[derive(Debug)]
pub struct Net {
    /// Every road point; roads join where their points come close.
    nodes: Vec<Vec2>,
    /// How much further than it measures each counts for. A sensible driver
    /// keeps to made roads, whatever a rutted track would save.
    effort: Vec<f32>,
    links: Vec<Vec<usize>>,
    /// The road points at the two ends of each bridge.
    spans: Vec<[usize; 2]>,
}

/// A bridge counts for less than it measures: the way over sooner than the
/// way through the water beside it.
const OVER: f32 = 0.5;

impl Net {
    pub fn of(roads: &[Road], spans: &[Arc<Span>]) -> Net {
        let mut nodes: Vec<Vec2> = Vec::new();
        let mut first = Vec::new();
        let mut effort: Vec<f32> = Vec::new();
        for r in roads {
            first.push(nodes.len());
            nodes.extend(r.pts.iter().map(|p| Vec2::new(p.x, p.z)));
            let cost = match r.kind {
                Surface::Asphalt => 1.0,
                Surface::Gravel => 1.15,
                _ => 3.0,
            };
            effort.extend(std::iter::repeat_n(cost, r.pts.len()));
        }
        let mut links: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        for (ri, r) in roads.iter().enumerate() {
            for a in first[ri]..first[ri] + r.pts.len().saturating_sub(1) {
                links[a].push(a + 1);
                links[a + 1].push(a);
            }
            // Join each end, and anything else that runs close, to other roads.
            for a in first[ri]..first[ri] + r.pts.len() {
                for (rj, other) in roads.iter().enumerate().skip(ri + 1) {
                    let reach = (r.half_width + other.half_width).max(5.0);
                    for b in first[rj]..first[rj] + other.pts.len() {
                        if nodes[a].distance(nodes[b]) < reach {
                            links[a].push(b);
                            links[b].push(a);
                        }
                    }
                }
            }
        }
        let nearest = |p: Vec2| (0..nodes.len()).min_by(|&a, &b| nodes[a].distance_squared(p).total_cmp(&nodes[b].distance_squared(p))).unwrap_or(0);
        let spans = spans.iter().map(|s| [nearest(s.from.xz()), nearest(s.to.xz())]).collect();
        Net { nodes, effort, links, spans }
    }

    /// From the road point nearest `from` to the one nearest `to`, and `to`,
    /// over whichever bridges are `open`.
    pub fn route(&self, from: Vec2, to: Vec2, open: impl Fn(usize) -> bool) -> Vec<Vec2> {
        let Net { nodes, effort, links, spans } = self;
        let nearest = |p: Vec2| (0..nodes.len()).min_by(|&a, &b| nodes[a].distance_squared(p).total_cmp(&nodes[b].distance_squared(p)));
        let (Some(start), Some(goal)) = (nearest(from), nearest(to)) else {
            return vec![to];
        };
        let mut dist = vec![f32::INFINITY; nodes.len()];
        let mut prev = vec![usize::MAX; nodes.len()];
        let mut heap = BinaryHeap::new();
        dist[start] = 0.0;
        heap.push((Reverse(0u32), start));
        while let Some((Reverse(d), at)) = heap.pop() {
            if at == goal {
                break;
            }
            if d as f32 / 16.0 > dist[at] + 0.1 {
                continue;
            }
            let over = spans.iter().enumerate().filter(|(k, ends)| ends.contains(&at) && open(*k)).map(|(_, &[a, b])| (if a == at { b } else { a }, OVER));
            for (next, cost) in links[at].iter().map(|&next| (next, effort[at].max(effort[next]))).chain(over) {
                let nd = dist[at] + nodes[at].distance(nodes[next]) * cost;
                if nd < dist[next] {
                    dist[next] = nd;
                    prev[next] = at;
                    heap.push((Reverse((nd * 16.0) as u32), next));
                }
            }
        }
        let mut path = vec![to];
        let mut at = goal;
        while at != usize::MAX {
            path.push(nodes[at]);
            at = prev[at];
        }
        path.reverse();
        path
    }
}
