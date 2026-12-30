//! Changing a shape by hand: its corners moved, a face pulled out into a new piece, a
//! smaller face made in one, and cut across.

use crate::{Block, Face, NEAR, Trouble, V3, cross, dot, minus, plus, unit};
use std::collections::{BTreeMap, BTreeSet};

impl Block {
    /// Moves all of it.
    pub fn move_all(&mut self, by: V3) {
        for at in &mut self.corners {
            *at = plus(*at, by, 1.0);
        }
        self.from = plus(self.from, by, 1.0);
    }

    /// The corners of the faces `faces`, each once.
    pub fn corners_of(&self, faces: &[usize]) -> Vec<u32> {
        let faces = faces.iter().filter_map(|n| self.faces.get(*n));
        let each: BTreeSet<u32> = faces.flat_map(Face::corners).collect();
        each.into_iter().collect()
    }

    /// Moves the corners numbered `corners`. Those brought together become one.
    pub fn move_corners(&mut self, corners: &[u32], by: V3) -> Result<(), Trouble> {
        self.change(|made| {
            for n in corners {
                let at = made.corners.get_mut(*n as usize).ok_or(Trouble::Broken)?;
                *at = plus(*at, by, 1.0);
            }
            made.weld();
            made.tidy_faces();
            Ok(())
        })
    }

    /// Pulls the faces `faces` out `by` the way they're moved, a new piece growing
    /// behind them: pulled in, they leave a dent. Those beside each other go as one.
    pub fn pull(&mut self, faces: &[usize], by: V3) -> Result<(), Trouble> {
        self.change(|made| {
            let picked: BTreeSet<usize> = faces.iter().copied().collect();
            if picked.is_empty() || picked.iter().any(|n| *n >= made.faces.len()) {
                return Err(Trouble::Broken);
            }
            let sides: BTreeSet<[u32; 2]> =
                picked.iter().flat_map(|n| made.faces[*n].edges()).collect();
            let mut moved: BTreeMap<u32, u32> = BTreeMap::new();
            for n in made.corners_of(faces) {
                moved.insert(n, made.corners.len() as u32);
                made.corners.push(plus(made.corners[n as usize], by, 1.0));
            }
            let mut new = Vec::new();
            for n in &picked {
                for [a, b] in made.faces[*n].edges() {
                    // Between two that go together nothing grows.
                    if sides.contains(&[b, a]) {
                        continue;
                    }
                    new.push(Face {
                        rings: vec![vec![a, b, moved[&b], moved[&a]]],
                        ..made.faces[*n].clone()
                    });
                }
            }
            for n in &picked {
                for corner in made.faces[*n].rings.iter_mut().flatten() {
                    *corner = moved[corner];
                }
            }
            made.faces.extend(new);
            made.weld();
            made.tidy_faces();
            Ok(())
        })
    }

    /// Makes a smaller face in the face `n`, its edges `by` in from the edges round it.
    /// It's the one that's numbered `n` after.
    pub fn smaller_in(&mut self, n: usize, by: f64) -> Result<(), Trouble> {
        self.change(|made| {
            let out = made.out(n);
            let face = made.faces.get(n).cloned().ok_or(Trouble::Broken)?;
            let mut rings = Vec::new();
            for ring in &face.rings {
                let places = made.places(ring);
                let count = places.len();
                let mut inner = Vec::with_capacity(count);
                for n in 0..count {
                    let [a, b, c] = [n + count - 1, n, n + 1].map(|n| places[n % count]);
                    // The way in from each of the two edges that meet there.
                    let (Some(p), Some(q)) = (unit(minus(b, a)), unit(minus(c, b))) else {
                        return Err(Trouble::Broken);
                    };
                    let (p, q) = (cross(out, p), cross(out, q));
                    let share = by / (1.0 + dot(p, q)).max(0.05);
                    inner.push(made.corners.len() as u32);
                    made.corners.push(plus(plus(b, p, share), q, share));
                }
                for n in 0..count {
                    let next = (n + 1) % count;
                    made.faces.push(Face {
                        rings: vec![vec![ring[n], ring[next], inner[next], inner[n]]],
                        ..face.clone()
                    });
                }
                rings.push(inner);
            }
            // In so far that an edge goes the other way, there's no room for it.
            for (ring, inner) in face.rings.iter().zip(&rings) {
                let (was, now) = (made.places(ring), made.places(inner));
                let count = was.len();
                let goes = |at: &[V3], n: usize| minus(at[(n + 1) % count], at[n]);
                if (0..count).any(|n| dot(goes(&was, n), goes(&now, n)) <= NEAR * NEAR) {
                    return Err(Trouble::Nothing);
                }
            }
            made.faces[n].rings = rings;
            Ok(())
        })
    }

    /// Cuts its faces in two where they cross the flat place through `at` that's turned
    /// `way`, all in one piece still: `only` those faces, or all with none.
    pub fn cut_across(&mut self, at: V3, way: V3, only: Option<&[usize]>) -> Result<(), Trouble> {
        let way = unit(way).ok_or(Trouble::Broken)?;
        self.change(|made| {
            made.split_by((way, dot(way, at)), only);
            Ok(())
        })
    }

    /// Makes it as `with` does, or leaves it as it was.
    fn change(
        &mut self,
        with: impl FnOnce(&mut Self) -> Result<(), Trouble>,
    ) -> Result<(), Trouble> {
        let mut made = self.clone();
        with(&mut made)?;
        made.check()?;
        *self = made;
        Ok(())
    }

    /// Leaves out faces with nothing to them, that go there and back.
    fn tidy_faces(&mut self) {
        // Two that lie on each other the other way round are nothing.
        let mut n = 0;
        while n < self.faces.len() {
            let own = &self.faces[n].rings;
            let back = |face: &Face| {
                own.len() == 1 && face.rings.len() == 1 && is_back(&own[0], &face.rings[0])
            };
            match self.faces.iter().skip(n + 1).position(back) {
                Some(by) => {
                    self.faces.remove(n + 1 + by);
                    self.faces.remove(n);
                }
                None => n += 1,
            }
        }
    }
}

/// Whether `b` goes round the corners of `a` the other way.
fn is_back(a: &[u32], b: &[u32]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let Some(from) = b.iter().position(|n| *n == a[0]) else {
        return false;
    };
    let count = b.len();
    (0..count).all(|n| a[n] == b[(from + count - n) % count])
}
