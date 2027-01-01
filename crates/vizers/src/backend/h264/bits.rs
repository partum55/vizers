//! Bits one after another, with the codes of H.264 for whole numbers (ITU-T H.264, 9.1).

#[derive(Clone, Default)]
pub struct Bits {
    bytes: Vec<u8>,
    /// What is not a whole byte yet, in the lowest `waiting` bits.
    last: u64,
    waiting: u32,
}

impl Bits {
    /// The lowest `count` bits of a number, up to 32 of them.
    pub fn put(&mut self, value: u32, count: u32) {
        let value = u64::from(value) & ((1 << count) - 1);
        self.last = self.last << count | value;
        self.waiting += count;
        while self.waiting >= 8 {
            self.waiting -= 8;
            self.bytes.push((self.last >> self.waiting) as u8);
        }
        self.last &= (1 << self.waiting) - 1;
    }

    pub fn flag(&mut self, value: bool) {
        self.put(value.into(), 1);
    }

    /// `ue(v)`: small numbers are short.
    pub fn unsigned(&mut self, value: u32) {
        let len = (value + 1).ilog2();
        self.put(0, len);
        self.put(value + 1, len + 1);
    }

    /// `se(v)`: 0, 1, -1, 2, -2, ...
    pub fn signed(&mut self, value: i32) {
        self.unsigned(if value > 0 {
            2 * value.unsigned_abs() - 1
        } else {
            2 * value.unsigned_abs()
        });
    }

    pub fn append(&mut self, other: &Self) {
        for byte in &other.bytes {
            self.put((*byte).into(), 8);
        }
        self.put(other.last as u32, other.waiting);
    }

    pub fn len(&self) -> usize {
        self.bytes.len() * 8 + self.waiting as usize
    }

    /// A unit of the stream: its head, and the bits with a 1 after them, in which a 3 keeps apart what looks like a start code.
    pub fn into_unit(mut self, head: u8) -> Vec<u8> {
        self.put(1, 1);
        self.put(0, (8 - self.waiting) % 8);
        let mut out = vec![head];
        let mut zeros = 0;
        for byte in self.bytes {
            if zeros >= 2 && byte <= 3 {
                out.push(3);
                zeros = 0;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            out.push(byte);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(f: impl Fn(&mut Bits)) -> String {
        let mut bits = Bits::default();
        f(&mut bits);
        let whole: String = bits.bytes.iter().map(|b| format!("{b:08b}")).collect();
        let rest = (0..bits.waiting).rev().map(|i| bits.last >> i & 1);
        whole + &rest.map(|b| b.to_string()).collect::<String>()
    }

    #[test]
    fn numbers_have_the_codes_of_the_standard() {
        let codes = [0, 1, 2, 3, 7].map(|v| written(|b| b.unsigned(v)));
        assert_eq!(codes, ["1", "010", "011", "00100", "0001000"]);
        let codes = [0, 1, -1, 2].map(|v| written(|b| b.signed(v)));
        assert_eq!(codes, ["1", "010", "011", "00100"]);
        let mut part = Bits::default();
        part.put(0b1_0110_0111, 9);
        assert_eq!(
            written(|b| {
                b.flag(true);
                b.append(&part);
            }),
            "1101100111"
        );
    }

    #[test]
    fn a_unit_never_holds_a_start_code() {
        let mut bits = Bits::default();
        bits.put(0, 32);
        bits.put(1, 8);
        assert_eq!(bits.into_unit(0x65), [0x65, 0, 0, 3, 0, 0, 3, 1, 0x80]);
    }
}
