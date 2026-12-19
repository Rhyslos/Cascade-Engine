use super::*;

#[test]
fn a_shape_s_rows_cover_what_it_holds() {
    // A slope: the bottom left triangle of a 4 × 4 piece.
    let rows = outline_rows(&[[0.0, 4.0], [4.0, 0.0], [4.0, 4.0]], [4, 4]);
    assert_eq!(rows.len(), 4);
    let widths: Vec<f32> = rows.iter().map(|(_, s)| s[0][1] - s[0][0]).collect();
    assert_eq!(widths, vec![0.5, 1.5, 2.5, 3.5], "wider row by row down");
    // Fewer than three points is no shape.
    assert!(outline_rows(&[[0.0, 0.0], [4.0, 4.0]], [4, 4]).is_empty());
    // A U shape has two spans on its open rows.
    let u = [
        [0.0, 0.0],
        [1.0, 0.0],
        [1.0, 3.0],
        [3.0, 3.0],
        [3.0, 0.0],
        [4.0, 0.0],
        [4.0, 4.0],
        [0.0, 4.0],
    ];
    let rows = outline_rows(&u, [4, 4]);
    assert_eq!(rows[0].1.len(), 2);
    assert_eq!(rows[3].1.len(), 1);
}
