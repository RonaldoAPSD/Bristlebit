// random.rs — RandomStream, the one source of random numbers in the
// simulation (every `random_*` script call draws from it).
//
// The numbers are exactly the ones `rand`'s `SmallRng` gave on a 64-bit
// computer: xoshiro256++, started from a seed the same way. It is written out
// here for two reasons.
//
//   1. `SmallRng` keeps its state to itself, so a save could not hold it. A
//      loaded game started the stream again from the level's seed, and every
//      roll after a load was one the player had already seen (R126).
//   2. `SmallRng` is a different generator on a 32-bit computer, and `rand`
//      may change it in any release. Saves, replays and online play need the
//      same numbers everywhere.
//
// `gen_range`, `gen_bool` and the rest still come from `rand`, through the
// `RngCore` trait below.

use rand::{Error, RngCore, SeedableRng};
use serde::{Deserialize, Serialize};

/// A repeatable stream of random numbers. Cloning it copies its place in the
/// stream, so the copy goes on to give the same numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RandomStream {
    s: [u64; 4],
}

impl SeedableRng for RandomStream {
    type Seed = [u8; 32];

    fn from_seed(seed: [u8; 32]) -> Self {
        let mut s = [0u64; 4];
        for (word, bytes) in s.iter_mut().zip(seed.as_chunks().0) {
            *word = u64::from_le_bytes(*bytes);
        }
        // From all zeros this generator can only ever give zeros.
        if s == [0; 4] {
            s[0] = 1;
        }
        RandomStream { s }
    }
    // `seed_from_u64` is the trait's own, which is also what `SmallRng` used.
}

impl RngCore for RandomStream {
    fn next_u32(&mut self) -> u32 {
        // The upper half: the lowest bits are slightly less random.
        (self.next_u64() >> 32) as u32
    }

    /// One step of xoshiro256++ (David Blackman and Sebastiano Vigna).
    fn next_u64(&mut self) -> u64 {
        let s = &mut self.s;
        let result = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(8) {
            let bytes = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::Rng;

    /// Swapping the generator must not change any game: same seed, same
    /// dungeon. (Only on 64-bit: elsewhere `SmallRng` is another generator.)
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn it_gives_the_numbers_small_rng_gave() {
        for seed in [0, 1, 42, 777_001, u64::MAX] {
            let mut old = rand::rngs::SmallRng::seed_from_u64(seed);
            let mut new = RandomStream::seed_from_u64(seed);
            for _ in 0..2000 {
                assert_eq!(old.gen_range(-5i64..=900), new.gen_range(-5i64..=900));
                assert_eq!(old.gen::<f64>().to_bits(), new.gen::<f64>().to_bits());
                assert_eq!(old.gen_bool(0.3), new.gen_bool(0.3));
                assert_eq!(old.gen_range(0..7usize), new.gen_range(0..7usize));
                assert_eq!(old.next_u32(), new.next_u32());
            }
        }
    }

    /// Fixed numbers, so that a change of `rand` version cannot shift both
    /// sides of the test above. From xoshiro256++'s reference program.
    #[test]
    fn it_matches_the_reference_numbers() {
        let mut r = RandomStream { s: [1, 2, 3, 4] };
        let expected = [41943041, 58720359, 3588806011781223, 3591011842654386];
        for e in expected {
            assert_eq!(r.next_u64(), e);
        }
    }

    #[test]
    fn a_stream_goes_on_from_where_it_was_saved() {
        let mut a = RandomStream::seed_from_u64(9);
        for _ in 0..100 {
            a.next_u64();
        }
        let text = ron::to_string(&a).unwrap();
        let mut b: RandomStream = ron::from_str(&text).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.gen_range(0..1_000_000), b.gen_range(0..1_000_000));
    }
}
