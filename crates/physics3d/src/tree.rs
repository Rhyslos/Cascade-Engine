//! Boxes kept so that finding which are near a place looks at few of
//! them: a tree, each branch the box round everything below it.

use crate::maths::{Bounds, V3, least, most};

const NONE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy)]
struct Node {
    bounds: Bounds,
    up: u32,
    /// Its two branches, or nothing and what it holds.
    down: [u32; 2],
    holds: u64,
}

/// Boxes, each holding a number of whoever put it there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
    free: Vec<u32>,
    top: Option<u32>,
}

impl Tree {
    fn node(&self, at: u32) -> &Node {
        &self.nodes[at as usize]
    }

    fn is_leaf(&self, at: u32) -> bool {
        self.node(at).down[0] == NONE
    }

    fn make(&mut self, node: Node) -> u32 {
        if let Some(at) = self.free.pop() {
            self.nodes[at as usize] = node;
            return at;
        }
        self.nodes.push(node);
        (self.nodes.len() - 1) as u32
    }

    /// Puts a box in, holding `holds`: where it is, for moving it.
    pub(crate) fn put(&mut self, bounds: Bounds, holds: u64) -> u32 {
        let leaf = self.make(Node {
            bounds,
            up: NONE,
            down: [NONE; 2],
            holds,
        });
        self.hang(leaf);
        leaf
    }

    /// Takes the box at `leaf` out.
    pub(crate) fn take(&mut self, leaf: u32) {
        self.unhang(leaf);
        self.free.push(leaf);
    }

    /// The box at `leaf` made `bounds`.
    pub(crate) fn shift(&mut self, leaf: u32, bounds: Bounds) {
        self.unhang(leaf);
        self.nodes[leaf as usize].bounds = bounds;
        self.hang(leaf);
    }

    fn hang(&mut self, leaf: u32) {
        let Some(top) = self.top else {
            self.top = Some(leaf);
            self.nodes[leaf as usize].up = NONE;
            return;
        };
        // Down the way that grows the boxes least.
        let bounds = self.node(leaf).bounds;
        let mut at = top;
        while !self.is_leaf(at) {
            let node = self.node(at);
            let both = node.bounds.with(&bounds).girth();
            let here = 2.0 * both;
            let below = 2.0 * (both - node.bounds.girth());
            let costs = node.down.map(|d| {
                let child = self.node(d);
                let grown = child.bounds.with(&bounds).girth();
                if self.is_leaf(d) {
                    grown + below
                } else {
                    grown - child.bounds.girth() + below
                }
            });
            if here < costs[0] && here < costs[1] {
                break;
            }
            at = if costs[0] <= costs[1] {
                node.down[0]
            } else {
                node.down[1]
            };
        }
        // A new branch over what's there and the leaf.
        let up = self.node(at).up;
        let branch = self.make(Node {
            bounds: self.node(at).bounds.with(&bounds),
            up,
            down: [at, leaf],
            holds: 0,
        });
        self.nodes[at as usize].up = branch;
        self.nodes[leaf as usize].up = branch;
        if up == NONE {
            self.top = Some(branch);
        } else {
            self.swap_down(up, at, branch);
        }
        self.mend(branch);
    }

    fn swap_down(&mut self, up: u32, was: u32, now: u32) {
        for d in &mut self.nodes[up as usize].down {
            if *d == was {
                *d = now;
            }
        }
    }

    fn unhang(&mut self, leaf: u32) {
        let branch = self.node(leaf).up;
        if branch == NONE {
            self.top = None;
            return;
        }
        let [a, b] = self.node(branch).down;
        let other = if a == leaf { b } else { a };
        let up = self.node(branch).up;
        self.nodes[other as usize].up = up;
        if up == NONE {
            self.top = Some(other);
        } else {
            self.swap_down(up, branch, other);
            self.mend(up);
        }
        self.free.push(branch);
        self.nodes[leaf as usize].up = NONE;
    }

    /// The boxes from `at` up made right, and branches swapped where that
    /// makes them smaller.
    fn mend(&mut self, mut at: u32) {
        while at != NONE {
            let [a, b] = self.node(at).down;
            self.nodes[at as usize].bounds = self.node(a).bounds.with(&self.node(b).bounds);
            self.swap_smaller(at, a, b);
            self.swap_smaller(at, b, a);
            at = self.node(at).up;
        }
    }

    /// Swaps `low` with one of the branches of `high`, both right under
    /// `at`, if `high` gets smaller for it.
    fn swap_smaller(&mut self, at: u32, low: u32, high: u32) {
        let down = self.node(at).down;
        if !down.contains(&low) || !down.contains(&high) || self.is_leaf(high) {
            return;
        }
        let [c, d] = self.node(high).down;
        let now = self.node(high).bounds.girth();
        let with = |x: u32| self.node(low).bounds.with(&self.node(x).bounds);
        let (keep_c, keep_d) = (with(c), with(d));
        let (stays, goes, bounds) = if keep_c.girth() <= keep_d.girth() {
            (c, d, keep_c)
        } else {
            (d, c, keep_d)
        };
        if bounds.girth() >= now {
            return;
        }
        self.nodes[at as usize].down = [goes, high];
        self.nodes[goes as usize].up = at;
        self.nodes[high as usize].down = [stays, low];
        self.nodes[high as usize].bounds = bounds;
        self.nodes[low as usize].up = high;
    }

    /// Hands `found` what every box that meets `area` holds, until it says
    /// to stop. In no order that means anything.
    pub(crate) fn near(&self, area: &Bounds, found: &mut dyn FnMut(u64) -> bool) {
        let Some(top) = self.top else {
            return;
        };
        let mut left = [NONE; 128];
        let mut more: Vec<u32> = Vec::new();
        left[0] = top;
        let mut count = 1;
        while count > 0 || !more.is_empty() {
            let at = if let Some(at) = more.pop() {
                at
            } else {
                count -= 1;
                left[count]
            };
            let node = self.node(at);
            if !node.bounds.meets(area) {
                continue;
            }
            if node.down[0] == NONE {
                if !found(node.holds) {
                    return;
                }
                continue;
            }
            for d in node.down {
                if count < left.len() {
                    left[count] = d;
                    count += 1;
                } else {
                    more.push(d);
                }
            }
        }
    }

    /// Hands `found` what every box a box of half-size `half` meets as its
    /// middle goes from `from` along `by`, with how much of the way is
    /// still wanted; it says how much still is.
    pub(crate) fn along(&self, from: V3, half: V3, by: V3, found: &mut dyn FnMut(u64, f32) -> f32) {
        let mut wanted = 1.0;
        let mut left: Vec<u32> = self.top.into_iter().collect();
        while let Some(at) = left.pop() {
            let node = self.node(at);
            let grown = Bounds::new(node.bounds.low - half, node.bounds.high + half);
            if !passes(&grown, from, by, wanted) {
                continue;
            }
            if node.down[0] == NONE {
                wanted = found(node.holds, wanted);
                if wanted <= 0.0 {
                    return;
                }
                continue;
            }
            left.extend(node.down);
        }
    }

    /// How many boxes deep it is, for tests.
    #[cfg(test)]
    pub(crate) fn depth(&self) -> usize {
        let mut deepest = 0;
        let mut left: Vec<(u32, usize)> = self.top.into_iter().map(|t| (t, 1)).collect();
        while let Some((at, deep)) = left.pop() {
            deepest = deepest.max(deep);
            if !self.is_leaf(at) {
                left.extend(self.node(at).down.map(|d| (d, deep + 1)));
            }
        }
        deepest
    }
}

/// Whether going `part` of the way from `from` along `by` passes through
/// `area`.
fn passes(area: &Bounds, from: V3, by: V3, part: f32) -> bool {
    let (mut enter, mut leave) = (0.0, part);
    for (at, d, low, high) in [
        (from.x, by.x, area.low.x, area.high.x),
        (from.y, by.y, area.low.y, area.high.y),
        (from.z, by.z, area.low.z, area.high.z),
    ] {
        if d == 0.0 {
            if at < low || at > high {
                return false;
            }
            continue;
        }
        let (a, b) = ((low - at) / d, (high - at) / d);
        enter = most(enter, least(a, b));
        leave = least(leave, most(a, b));
        if enter > leave {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::v3;
    use crate::touching::tests::Thrown;

    fn some_box(thrown: &mut Thrown) -> Bounds {
        let mut three = |low: f32, high: f32| {
            v3(
                thrown.from(low, high),
                thrown.from(low, high),
                thrown.from(low, high),
            )
        };
        let at = three(-50.0, 50.0);
        Bounds::new(at, at + three(0.1, 5.0))
    }

    #[test]
    fn it_finds_what_looking_at_them_all_does() {
        let mut thrown = Thrown(5);
        let mut tree = Tree::default();
        let mut all: Vec<(u32, Bounds)> = (0..600)
            .map(|n| {
                let bounds = some_box(&mut thrown);
                (tree.put(bounds, n), bounds)
            })
            .collect();
        for n in (0..600).step_by(3) {
            all[n].1 = some_box(&mut thrown);
            tree.shift(all[n].0, all[n].1);
        }
        for n in (1..600).step_by(5) {
            tree.take(all[n].0);
            all[n].1 = Bounds::NONE;
        }
        for _ in 0..300 {
            let area = some_box(&mut thrown);
            let mut found = Vec::new();
            tree.near(&area, &mut |n| {
                found.push(n as usize);
                true
            });
            found.sort_unstable();
            let want: Vec<usize> = (0..600).filter(|n| all[*n].1.meets(&area)).collect();
            assert_eq!(found, want);
            let (from, by) = (area.low, area.high * 0.7);
            let mut found = Vec::new();
            tree.along(from, v3(0.5, 0.5, 0.5), by, &mut |n, wanted| {
                found.push(n as usize);
                wanted
            });
            found.sort_unstable();
            let half = v3(0.5, 0.5, 0.5);
            let want: Vec<usize> = (0..600)
                .filter(|n| {
                    let Bounds { low, high } = all[*n].1;
                    low.x <= high.x && passes(&Bounds::new(low - half, high + half), from, by, 1.0)
                })
                .collect();
            assert_eq!(found, want);
        }
    }

    #[test]
    fn a_row_put_in_from_left_to_right_isnt_deep() {
        let mut tree = Tree::default();
        for n in 0..1_000 {
            let at = v3(n as f32, 0.0, 0.0);
            tree.put(Bounds::new(at, at + v3(1.0, 1.0, 1.0)), n);
        }
        assert!(tree.depth() < 40, "{}", tree.depth());
    }
}
