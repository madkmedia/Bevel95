//! mshearts.exe's two sounds (RT_WAVE 401: a heart was played; 402: the
//! queen was played). The assets are the raw 8-bit unsigned mono samples
//! cut from the owner's reference copy (CREDITS.md cites the offsets in
//! mshearts.exe). Wrap them in their original 22,050 Hz RIFF format for
//! playback from static memory, as Minesweeper's cues are.

#[derive(Clone, Copy)]
pub enum Cue {
    Heart,
    Queen,
}

impl Cue {
    pub fn wave(self) -> &'static [u8] {
        const HEART: &[u8; 10825] = crate::art::exactly("hearts/sound-heart", crate::art::ANY);
        const QUEEN: &[u8; 33600] = crate::art::exactly("hearts/sound-queen", crate::art::ANY);
        // RIFF: an odd data chunk carries one pad byte (the heart's does;
        // the original's own files have it)
        static HEART_WAVE: [u8; 44 + HEART.len() + (HEART.len() & 1)] = wave(HEART);
        static QUEEN_WAVE: [u8; 44 + QUEEN.len() + (QUEEN.len() & 1)] = wave(QUEEN);
        match self {
            Self::Heart => &HEART_WAVE,
            Self::Queen => &QUEEN_WAVE,
        }
    }
}

const fn wave<const N: usize>(samples: &[u8]) -> [u8; N] {
    let rate = 22_050u32.to_le_bytes();
    // one pad byte after an odd data chunk (the heart's)
    let tail: &[u8] = if samples.len() % 2 == 1 { &[0u8] } else { &[] };
    let fields: &[&[u8]] = &[
        b"RIFF",
        &(N as u32 - 8).to_le_bytes(),
        b"WAVEfmt ",
        &16u32.to_le_bytes(),
        &1u16.to_le_bytes(), // PCM
        &1u16.to_le_bytes(), // mono
        &rate,
        &rate, // sample rate and bytes per second at eight bits per sample
        &1u16.to_le_bytes(),
        &8u16.to_le_bytes(), // block alignment and sample width
        b"data",
        &(samples.len() as u32).to_le_bytes(),
        samples,
        tail,
    ];
    let mut bytes = [0; N];
    let mut remaining: &mut [u8] = &mut bytes;
    let mut i = 0;
    while i < fields.len() {
        let (field, tail) = remaining.split_at_mut(fields[i].len());
        field.copy_from_slice(fields[i]);
        remaining = tail;
        i += 1;
    }
    assert!(remaining.is_empty());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_headers_match_the_original_resources() {
        // The original's own RIFF fields: 22,050 Hz eight-bit mono PCM,
        // data lengths 10825 (the heart) and 33600 (the queen); the
        // heart's odd data chunk carries its pad byte, so the two files
        // come out byte-for-byte the resources the original shipped.
        for (cue, samples, with_pad) in [(Cue::Heart, 10825, true), (Cue::Queen, 33600, false)] {
            let wave = cue.wave();
            assert_eq!(&wave[0..4], b"RIFF");
            assert_eq!(&wave[8..12], b"WAVE");
            assert_eq!(u32::from_le_bytes(wave[24..28].try_into().unwrap()), 22_050);
            assert_eq!(wave[34], 8, "eight bits per sample");
            assert_eq!(
                u32::from_le_bytes(wave[40..44].try_into().unwrap()) as usize,
                samples,
            );
            assert_eq!(wave.len(), 44 + samples + usize::from(with_pad));
        }
    }
}
