//! How the numbers of a block are written: the variable length codes of H.264 (ITU-T H.264, 9.2).

use super::bits::Bits;

/// Lengths and codes for how many numbers there are and how many of the last ones are ±1: 4 entries for each count.
type Counts = ([u8; 68], [u8; 68]);

#[rustfmt::skip]
const COUNTS: [Counts; 3] = [
    ([
        1,0,0,0, 6,2,0,0, 8,6,3,0, 9,8,7,5, 10,9,8,6, 11,10,9,7, 13,11,10,8, 13,13,11,9, 13,13,13,10,
        14,14,13,11, 14,14,14,13, 15,15,14,14, 15,15,15,14, 16,15,15,15, 16,16,16,15, 16,16,16,16, 16,16,16,16,
    ], [
        1,0,0,0, 5,1,0,0, 7,4,1,0, 7,6,5,3, 7,6,5,3, 7,6,5,4, 15,6,5,4, 11,14,5,4, 8,10,13,4,
        15,14,9,4, 11,10,13,12, 15,14,9,12, 11,10,13,8, 15,1,9,12, 11,14,13,8, 7,10,9,12, 4,6,5,8,
    ]),
    ([
        2,0,0,0, 6,2,0,0, 6,5,3,0, 7,6,6,4, 8,6,6,4, 8,7,7,5, 9,8,8,6, 11,9,9,6, 11,11,11,7,
        12,11,11,9, 12,12,12,11, 12,12,12,11, 13,13,13,12, 13,13,13,13, 13,14,13,13, 14,14,14,13, 14,14,14,14,
    ], [
        3,0,0,0, 11,2,0,0, 7,7,3,0, 7,10,9,5, 7,6,5,4, 4,6,5,6, 7,6,5,8, 15,6,5,4, 11,14,13,4,
        15,10,9,4, 11,14,13,12, 8,10,9,8, 15,14,13,12, 11,10,9,12, 7,11,6,8, 9,8,10,1, 7,6,5,4,
    ]),
    ([
        4,0,0,0, 6,4,0,0, 6,5,4,0, 6,5,5,4, 7,5,5,4, 7,5,5,4, 7,6,6,4, 7,6,6,4, 8,7,7,5,
        8,8,7,6, 9,8,8,7, 9,9,8,8, 9,9,9,8, 10,9,9,9, 10,10,10,10, 10,10,10,10, 10,10,10,10,
    ], [
        15,0,0,0, 15,14,0,0, 11,15,13,0, 8,12,14,12, 15,10,11,11, 11,8,9,10, 9,14,13,9, 8,10,9,8, 15,14,13,13,
        11,14,10,12, 15,10,13,12, 11,14,9,12, 8,10,13,8, 13,7,9,12, 9,12,11,10, 5,8,7,6, 1,4,3,2,
    ]),
];

/// The same for the four averages of a block of colour.
#[rustfmt::skip]
const FEW_COUNTS: ([u8; 20], [u8; 20]) = (
    [2,0,0,0, 6,1,0,0, 6,6,3,0, 6,7,7,6, 6,8,8,7],
    [1,0,0,0, 7,1,0,0, 4,6,1,0, 3,3,2,5, 2,3,2,0],
);

/// Lengths and codes for how many zeros are among the numbers: a row for each count of them.
#[rustfmt::skip]
const ZEROS: [(&[u8], &[u8]); 15] = [
    (&[1,3,3,4,4,5,5,6,6,7,7,8,8,9,9,9], &[1,3,2,3,2,3,2,3,2,3,2,3,2,3,2,1]),
    (&[3,3,3,3,3,4,4,4,4,5,5,6,6,6,6], &[7,6,5,4,3,5,4,3,2,3,2,3,2,1,0]),
    (&[4,3,3,3,4,4,3,3,4,5,5,6,5,6], &[5,7,6,5,4,3,4,3,2,3,2,1,1,0]),
    (&[5,3,4,4,3,3,3,4,3,4,5,5,5], &[3,7,5,4,6,5,4,3,3,2,2,1,0]),
    (&[4,4,4,3,3,3,3,3,4,5,4,5], &[5,4,3,7,6,5,4,3,2,1,1,0]),
    (&[6,5,3,3,3,3,3,3,4,3,6], &[1,1,7,6,5,4,3,2,1,1,0]),
    (&[6,5,3,3,3,2,3,4,3,6], &[1,1,5,4,3,3,2,1,1,0]),
    (&[6,4,5,3,2,2,3,3,6], &[1,1,1,3,3,2,2,1,0]),
    (&[6,6,4,2,2,3,2,5], &[1,0,1,3,2,1,1,1]),
    (&[5,5,3,2,2,2,4], &[1,0,1,3,2,1,1]),
    (&[4,4,3,3,1,3], &[0,1,1,2,1,3]),
    (&[4,4,2,1,3], &[0,1,1,1,1]),
    (&[3,3,1,2], &[0,1,1,1]),
    (&[2,2,1], &[0,1,1]),
    (&[1,1], &[0,1]),
];

const FEW_ZEROS: [(&[u8], &[u8]); 3] = [
    (&[1, 2, 3, 3], &[1, 1, 1, 0]),
    (&[1, 2, 2], &[1, 1, 0]),
    (&[1, 1], &[1, 0]),
];

/// The same for the zeros before one number, by how many are left.
#[rustfmt::skip]
const RUNS: [(&[u8], &[u8]); 7] = [
    (&[1,1], &[1,0]),
    (&[1,2,2], &[1,1,0]),
    (&[2,2,2,2], &[3,2,1,0]),
    (&[2,2,2,3,3], &[3,2,1,1,0]),
    (&[2,2,3,3,3,3], &[3,2,3,2,1,0]),
    (&[2,3,3,3,3,3,3], &[3,0,1,3,2,5,4]),
    (&[3,3,3,3,3,3,3,4,5,6,7,8,9,10,11], &[7,6,5,4,3,2,1,1,1,1,1,1,1,1,1]),
];

/// What the blocks beside a block say about which codes are short for it.
#[derive(Clone, Copy)]
pub enum Context {
    /// How many numbers the blocks at the left and above have, on average.
    Beside(u8),
    /// The averages of a block of colour have codes of their own.
    Averages,
}

/// The largest number that these codes can hold.
pub const MOST: i32 = 2000;

fn code(bits: &mut Bits, (lengths, codes): (&[u8], &[u8]), i: usize) {
    bits.put(codes[i].into(), lengths[i].into());
}

/// Writes the numbers of a block, from the lowest frequency to the highest. Gives how many of them are not zero.
pub fn block(bits: &mut Bits, numbers: &[i32], context: Context) -> u8 {
    // From the highest frequency down, each with the zeros before it.
    let mut found: Vec<(i32, usize)> = Vec::with_capacity(16);
    let mut zeros = 0;
    for &v in numbers {
        if v == 0 {
            zeros += 1;
        } else {
            found.push((v, zeros));
            zeros = 0;
        }
    }
    found.reverse();
    let total = found.len();
    let ones = (found.iter().take(3).take_while(|v| v.0.abs() == 1)).count();
    let entry = 4 * total + ones;
    match context {
        Context::Averages => code(bits, (&FEW_COUNTS.0, &FEW_COUNTS.1), entry),
        Context::Beside(8..) => bits.put(if total == 0 { 3 } else { entry as u32 - 4 }, 6),
        Context::Beside(n) => {
            let table = &COUNTS[[0, 0, 1, 1, 2, 2, 2, 2][usize::from(n)]];
            code(bits, (&table.0, &table.1), entry);
        }
    }
    if total == 0 {
        return 0;
    }
    for (v, _) in &found[..ones] {
        bits.flag(*v < 0);
    }
    // How many bits the end of a number has grows with the numbers so far.
    let mut end = u32::from(total > 10 && ones < 3);
    for (i, &(v, _)) in found.iter().enumerate().skip(ones) {
        let size = v.unsigned_abs();
        let mut n = 2 * size - if v > 0 { 2 } else { 1 };
        if i == ones && ones < 3 {
            // It can't be ±1, or it would be one of those before.
            n -= 2;
        }
        if end == 0 && n < 14 {
            bits.put(1, n + 1);
        } else if end == 0 && n < 30 {
            bits.put(1, 15);
            bits.put(n - 14, 4);
        } else {
            let long = if end == 0 { 30 } else { 15 << end };
            if n < long {
                bits.put(1, (n >> end) + 1);
                bits.put(n, end);
            } else {
                bits.put(1, 16);
                bits.put(n - long, 12);
            }
        }
        end = end.max(1);
        if size > 3 << (end - 1) && end < 6 {
            end += 1;
        }
    }
    let mut left: usize = found.iter().map(|v| v.1).sum();
    if total < numbers.len() {
        let table = match context {
            Context::Averages => FEW_ZEROS[total - 1],
            Context::Beside(_) => ZEROS[total - 1],
        };
        code(bits, table, left);
    }
    for (_, zeros) in &found[..total - 1] {
        if left == 0 {
            break;
        }
        code(bits, RUNS[left.min(7) - 1], *zeros);
        left -= zeros;
    }
    total as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of all long words that begin with one of these codes, in 1/65536. No code may begin another.
    fn filled(codes: impl Iterator<Item = (u8, u8)>) -> u32 {
        let codes: Vec<(u32, u32)> = codes
            .filter(|c| c.0 > 0)
            .map(|(len, code)| (u32::from(code) << (16 - len), 1 << (16 - len)))
            .collect();
        for (i, a) in codes.iter().enumerate() {
            for b in &codes[i + 1..] {
                assert!(a.0 + a.1 <= b.0 || b.0 + b.1 <= a.0, "{a:?} {b:?}");
            }
        }
        codes.iter().map(|c| c.1).sum()
    }

    #[test]
    fn codes_can_be_told_apart_and_leave_little_out() {
        let pairs = |t: (&'static [u8], &'static [u8])| {
            assert_eq!(t.0.len(), t.1.len());
            t.0.iter().copied().zip(t.1.iter().copied())
        };
        for table in &COUNTS {
            assert!(filled(pairs((&table.0, &table.1))) > 65_000);
        }
        assert!(filled(pairs((&FEW_COUNTS.0, &FEW_COUNTS.1))) > 65_000);
        for table in ZEROS.iter().chain(&FEW_ZEROS).chain(&RUNS[..6]) {
            assert!(filled(pairs(*table)) > 64_000, "{table:?}");
        }
        filled(pairs(RUNS[6]));
    }

    #[test]
    fn the_example_of_the_standard() {
        // I. Richardson, "The H.264 Advanced Video Compression Standard", 7.4.3.
        let mut bits = Bits::default();
        let numbers = [0, 3, 0, 1, -1, -1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(block(&mut bits, &numbers, Context::Beside(0)), 5);
        assert_eq!(bits.len(), 24);
        let mut wanted = Bits::default();
        wanted.put(0b0000_1000_1110_0101_1110_1101, 24);
        assert_eq!(bits.into_unit(0), wanted.into_unit(0));
    }
}
