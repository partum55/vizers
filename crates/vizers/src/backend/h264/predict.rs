//! Guesses for a block from the pixels around it that are known already (ITU-T H.264, 8.3).

/// What is known around a square of `N` pixels a side: the row above it, the column at its left, and the corner between them.
#[derive(Clone, Copy)]
pub struct Around<const N: usize> {
    pub above: Option<[u8; N]>,
    pub left: Option<[u8; N]>,
    pub corner: u8,
}

fn sum(row: &[u8]) -> u32 {
    row.iter().map(|v| u32::from(*v)).sum()
}

/// The average of what there is.
fn average(rows: [Option<&[u8]>; 2]) -> u8 {
    let (total, count) = rows
        .into_iter()
        .flatten()
        .fold((0, 0), |(t, n), row| (t + sum(row), n + row.len() as u32));
    (total + count / 2).checked_div(count).unwrap_or(128) as u8
}

/// The guesses for a block of 16 by 16, each with its number: down, across, the average, and a slope.
pub fn whole(a: &Around<16>) -> Vec<(u8, [u8; 256])> {
    let mut all = Vec::with_capacity(4);
    if let Some(above) = a.above {
        all.push((0, std::array::from_fn(|i| above[i % 16])));
    }
    if let Some(left) = a.left {
        all.push((1, std::array::from_fn(|i| left[i / 16])));
    }
    let rows = [a.above.as_ref(), a.left.as_ref()].map(|r| r.map(|r| &r[..]));
    all.push((2, [average(rows); 256]));
    if let (Some(above), Some(left)) = (a.above, a.left) {
        let slope = |row: &[u8; 16]| {
            let at = |i: i32| i32::from(if i < 0 { a.corner } else { row[i as usize] });
            let rise: i32 = (1..=8).map(|k| k * (at(7 + k) - at(7 - k))).sum();
            (5 * rise + 32) >> 6
        };
        let (right, down) = (slope(&above), slope(&left));
        let start = 16 * (i32::from(above[15]) + i32::from(left[15]));
        all.push((
            3,
            std::array::from_fn(|i| {
                let (x, y) = (i as i32 % 16 - 7, i as i32 / 16 - 7);
                ((start + right * x + down * y + 16) >> 5).clamp(0, 255) as u8
            }),
        ));
    }
    all
}

/// The same for a block of colour of 8 by 8: the average of each quarter, across, and down.
pub fn color(a: &Around<8>) -> Vec<(u8, [u8; 64])> {
    let quarter = |x: usize, y: usize| {
        let above = a.above.as_ref().map(|r| &r[4 * x..][..4]);
        let left = a.left.as_ref().map(|r| &r[4 * y..][..4]);
        average(match (x, y) {
            (1, 0) => [above.or(left), None],
            (0, 1) => [left.or(above), None],
            _ => [above, left],
        })
    };
    let quarters = [quarter(0, 0), quarter(1, 0), quarter(0, 1), quarter(1, 1)];
    let mut all = vec![(0, std::array::from_fn(|i| quarters[i / 32 * 2 + i % 8 / 4]))];
    if let Some(left) = a.left {
        all.push((1, std::array::from_fn(|i| left[i / 8])));
    }
    if let Some(above) = a.above {
        all.push((2, std::array::from_fn(|i| above[i % 8])));
    }
    all
}

/// The guesses for a block of 4 by 4, in nine directions as far as there are pixels for them. `beyond` are the four pixels
/// above the block at the right.
pub fn small(a: &Around<4>, beyond: Option<[u8; 4]>) -> Vec<(u8, [u8; 16])> {
    let mut all = Vec::with_capacity(9);
    let mut add = |mode: u8, f: &dyn Fn(usize, usize) -> i32| {
        all.push((mode, std::array::from_fn(|i| f(i % 4, i / 4) as u8)));
    };
    let two = |a: i32, b: i32| (a + b + 1) >> 1;
    let three = |a: i32, b: i32, c: i32| (a + 2 * b + c + 2) >> 2;
    let rows = [a.above.as_ref(), a.left.as_ref()].map(|r| r.map(|r| &r[..]));
    let mean = i32::from(average(rows));
    add(2, &|_, _| mean);
    let left = a.left.map(|l| l.map(i32::from));
    let above = a.above.map(|t| {
        let beyond = beyond.unwrap_or([t[3]; 4]);
        let row: [i32; 8] =
            std::array::from_fn(|i| i32::from(if i < 4 { t[i] } else { beyond[i - 4] }));
        row
    });
    if let Some(t) = above {
        add(0, &|x, _| t[x]);
        add(3, &|x, y| {
            three(t[x + y], t[x + y + 1], t[(x + y + 2).min(7)])
        });
        add(7, &|x, y| {
            let i = x + y / 2;
            if y % 2 == 0 {
                two(t[i], t[i + 1])
            } else {
                three(t[i], t[i + 1], t[i + 2])
            }
        });
    }
    if let Some(l) = left {
        add(1, &|_, y| l[y]);
        add(8, &|x, y| {
            let i = y + x / 2;
            match x + 2 * y {
                5 => three(l[2], l[3], l[3]),
                6.. => l[3],
                z if z % 2 == 0 => two(l[i], l[i + 1]),
                _ => three(l[i], l[i + 1], l[i + 2]),
            }
        });
    }
    if let (Some(t), Some(l)) = (above, left) {
        // Around the corner: up the left side, and along the top.
        let corner = i32::from(a.corner);
        let e = [l[3], l[2], l[1], l[0], corner, t[0], t[1], t[2], t[3]];
        let at = |i: isize| three(e[(i - 1) as usize], e[i as usize], e[(i + 1) as usize]);
        let between = |i: isize| two(e[i as usize], e[(i + 1) as usize]);
        add(4, &|x, y| at(4 + x as isize - y as isize));
        add(5, &|x, y| {
            let (x, y) = (x as isize, y as isize);
            let i = x - (y >> 1);
            match 2 * x - y {
                z if z >= 0 && z % 2 == 0 => between(4 + i),
                z if z >= -1 => at(4 + i.max(0)),
                _ => at(5 - y),
            }
        });
        add(6, &|x, y| {
            let (x, y) = (x as isize, y as isize);
            let i = y - (x >> 1);
            match 2 * y - x {
                z if z >= 0 && z % 2 == 0 => between(3 - i),
                z if z >= -1 => at(4 - i.max(0)),
                _ => at(3 + x),
            }
        });
    }
    all
}
