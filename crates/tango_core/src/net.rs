// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The roads as a net to find a way through. Which points join which is
//! worked out once, the first time anybody asks the way: roads do not move,
//! and everybody on the island asks many times a day.

use crate::world::{Road, Surface};
use glam::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug)]
pub struct Net {
    /// Every road point; roads join where their points come close.
    nodes: Vec<Vec2>,
    /// How much further than it measures each counts for. A sensible driver
    /// keeps to made roads, whatever a rutted track would save.
    effort: Vec<f32>,
    links: Vec<Vec<usize>>,
}

impl Net {
    /// `over` is a bridge from the end of one road to the end of another,
    /// whatever state it is in.
    pub fn of(roads: &[Road], over: Option<[Vec2; 2]>) -> Net {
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
        if let Some(ends) = over {
            let near = |p: Vec2| (0..nodes.len()).min_by(|&a, &b| nodes[a].distance_squared(p).total_cmp(&nodes[b].distance_squared(p))).unwrap_or(0);
            let [a, b] = ends.map(near);
            links[a].push(b);
            links[b].push(a);
        }
        Net { nodes, effort, links }
    }

    /// From the road point nearest `from` to the one nearest `to`, and `to`.
    /// Only `to`, if no road joins the two.
    pub fn route(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let Net { nodes, effort, links } = self;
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
            for (next, cost) in links[at].iter().map(|&next| (next, effort[at].max(effort[next]))) {
                let nd = dist[at] + nodes[at].distance(nodes[next]) * cost;
                if nd < dist[next] {
                    dist[next] = nd;
                    prev[next] = at;
                    heap.push((Reverse((nd * 16.0) as u32), next));
                }
            }
        }
        // Over the water, with no road that goes there.
        if dist[goal].is_infinite() {
            return vec![to];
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
