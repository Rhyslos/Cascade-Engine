//! How a cell shows its tile: as drawn, mirrored left to right, turned by
//! quarters, or both. One picture then serves for every corner of a path.

/// How a painted tile is turned: mirrored left to right first, if it is,
/// then turned some quarters clockwise. Its number, as a level keeps it,
/// is the quarters, and 4 more when mirrored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Turn(u8);

impl Turn {
    /// The turn with this number, if it's one.
    pub fn numbered(n: u8) -> Option<Self> {
        (n < 8).then_some(Self(n))
    }

    /// Its number, from 0 (as drawn) to 7.
    pub fn number(self) -> u8 {
        self.0
    }

    /// Whether it's as drawn.
    pub fn is_none(self) -> bool {
        self.0 == 0
    }

    /// How many quarters clockwise it's turned, after any mirroring.
    pub fn quarters(self) -> u8 {
        self.0 % 4
    }

    /// Whether it's mirrored left to right, before it's turned.
    pub fn mirrored(self) -> bool {
        self.0 >= 4
    }

    /// This, then turned a quarter clockwise.
    #[must_use]
    pub fn then_turned(self) -> Self {
        Self(self.0 / 4 * 4 + (self.quarters() + 1) % 4)
    }

    /// This, then mirrored left to right as it now looks.
    #[must_use]
    pub fn then_mirrored(self) -> Self {
        // Mirroring something turned one way turns it the other.
        let quarters = (4 - self.quarters()) % 4;
        Self(if self.mirrored() { 0 } else { 4 } + quarters)
    }

    /// This without its quarters: for what stands up on the ground, which
    /// may face the other way but never lies on its side.
    #[must_use]
    pub fn upright(self) -> Self {
        Self(self.0 / 4 * 4)
    }

    /// Where a point `right` and `up` of the middle goes.
    pub fn point(self, [right, up]: [f32; 2]) -> [f32; 2] {
        let mut p = [if self.mirrored() { -right } else { right }, up];
        for _ in 0..self.quarters() {
            p = [p[1], -p[0]];
        }
        p
    }

    /// How many cells something covering `span` (across, up) covers turned.
    pub fn span(self, [across, up]: [u32; 2]) -> [u32; 2] {
        if self.quarters() % 2 == 1 {
            [up, across]
        } else {
            [across, up]
        }
    }

    /// Where the cell `at` (across and up from the bottom left) of
    /// something covering `span` cells is once it's turned.
    pub fn cell(self, at: [u32; 2], span: [u32; 2]) -> [u32; 2] {
        let [mut i, mut j] = at;
        let [mut w, mut h] = span;
        if self.mirrored() {
            i = w.saturating_sub(i + 1);
        }
        for _ in 0..self.quarters() {
            (i, j) = (j, w.saturating_sub(i + 1));
            (w, h) = (h, w);
        }
        [i, j]
    }

    /// Its tile's collision outline turned, in the pixels of a cell
    /// `cell` across and down, from its top left.
    pub fn outline(self, outline: Vec<[f32; 2]>, cell: [u32; 2]) -> Vec<[f32; 2]> {
        if self.is_none() {
            return outline;
        }
        let [x, y] = [cell[0] as f32 / 2.0, cell[1] as f32 / 2.0];
        outline
            .into_iter()
            .map(|p| {
                let [right, up] = self.point([p[0] - x, y - p[1]]);
                [x + right, y - up]
            })
            .collect()
    }

    /// In words, for the editor: `Mirrored, turned 90°`.
    pub fn words(self) -> String {
        let turned = u32::from(self.quarters()) * 90;
        match (self.mirrored(), turned) {
            (false, 0) => "As drawn".to_string(),
            (true, 0) => "Mirrored".to_string(),
            (false, turned) => format!("Turned {turned}°"),
            (true, turned) => format!("Mirrored, turned {turned}°"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_and_mirroring_follow_on_from_how_it_looks() {
        let every = (0..8).map(|n| Turn::numbered(n).unwrap());
        for turn in every {
            let p = [1.0, 2.0];
            let [x, y] = turn.point(p);
            assert_eq!(turn.then_turned().point(p), [y, -x], "{turn:?}");
            assert_eq!(turn.then_mirrored().point(p), [-x, y], "{turn:?}");
            assert_eq!(turn.then_mirrored().then_mirrored(), turn);
        }
        assert_eq!(Turn::numbered(8), None);
    }

    #[test]
    fn a_wide_things_cells_go_where_its_picture_does() {
        let quarter = Turn::default().then_turned();
        // Three across, two up: its bottom left goes to the top left.
        assert_eq!(quarter.span([3, 2]), [2, 3]);
        assert_eq!(quarter.cell([0, 0], [3, 2]), [0, 2]);
        assert_eq!(quarter.cell([2, 0], [3, 2]), [0, 0]);
        let mirrored = Turn::default().then_mirrored();
        assert_eq!(mirrored.cell([0, 1], [3, 2]), [2, 1]);
    }

    #[test]
    fn a_slope_turned_is_a_slope_the_other_way() {
        // Rising to the right, in a 16 pixel cell.
        let slope = vec![[0.0, 16.0], [16.0, 0.0], [16.0, 16.0]];
        let mirrored = Turn::default().then_mirrored();
        assert_eq!(
            mirrored.outline(slope, [16, 16]),
            [[16.0, 16.0], [0.0, 0.0], [0.0, 16.0]]
        );
    }
}
