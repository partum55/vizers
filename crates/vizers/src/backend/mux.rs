//! Puts H.264 frames into an MP4 file (ISO/IEC 14496-12 and -15).
//!
//! One video track, no sound, the index before the pictures so that playback can start at once.
//! That is a small, fixed part of the format, which is why it is written out here.

/// Ticks per second of the track; divides evenly by the usual frame rates.
pub const TIMESCALE: u32 = 90_000;

/// One encoded frame.
pub struct Sample {
    /// NAL units, each preceded by its length in 4 bytes.
    pub data: Vec<u8>,
    /// Length in ticks of [`TIMESCALE`].
    pub ticks: u32,
    /// Whether decoding can start here.
    pub key: bool,
}

/// What a player needs to know before the first frame.
pub struct Track<'a> {
    pub width: u16,
    pub height: u16,
    pub sps: &'a [u8],
    pub pps: &'a [u8],
}

fn boxed(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let len = 8 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut out = Vec::with_capacity(len);
    out.extend((len as u32).to_be_bytes());
    out.extend(kind);
    parts.iter().for_each(|p| out.extend(*p));
    out
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// The identity transform.
const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];

/// The whole file, or `None` if it would pass the 4 GB this layout can address.
#[must_use]
pub fn mp4(track: &Track<'_>, samples: &[Sample]) -> Option<Vec<u8>> {
    let size = samples.iter().map(|s| s.data.len()).sum::<usize>();
    let ticks = samples.iter().map(|s| u64::from(s.ticks)).sum::<u64>();
    let ticks = u32::try_from(ticks).ok()?;
    u32::try_from(size + (1 << 20) + samples.len() * 16).ok()?;

    let ftyp = boxed(b"ftyp", &[b"isom", &words(&[0x200]), b"isomiso2avc1mp41"]);
    // The index holds the position of the pictures, and its own length does not depend on it.
    let start = ftyp.len() + moov(track, samples, ticks, 0).len() + 8;
    let moov = moov(track, samples, ticks, start as u32);
    let mut out = ftyp;
    out.extend(moov);
    out.extend(((size + 8) as u32).to_be_bytes());
    out.extend(b"mdat");
    samples.iter().for_each(|s| out.extend(&s.data));
    Some(out)
}

fn moov(t: &Track<'_>, samples: &[Sample], ticks: u32, start: u32) -> Vec<u8> {
    let mut mvhd = words(&[0, 0, 0, TIMESCALE, ticks, 0x10000, 0x0100_0000, 0, 0]);
    mvhd.extend(words(&MATRIX));
    mvhd.extend(words(&[0, 0, 0, 0, 0, 0, 2]));

    let mut tkhd = words(&[3, 0, 0, 1, 0, ticks, 0, 0, 0, 0]);
    tkhd.extend(words(&MATRIX));
    tkhd.extend(words(&[
        u32::from(t.width) << 16,
        u32::from(t.height) << 16,
    ]));

    // 0x55c4 is the language code "und".
    let mdhd = words(&[0, 0, 0, TIMESCALE, ticks, 0x55c4_0000]);
    let hdlr = [&words(&[0, 0])[..], b"vide", &[0; 12], b"vizers\0"].concat();
    let dref = boxed(
        b"dref",
        &[&words(&[0, 1]), &boxed(b"url ", &[&words(&[1])])],
    );
    let minf = boxed(
        b"minf",
        &[
            &boxed(b"vmhd", &[&words(&[1, 0, 0])]),
            &boxed(b"dinf", &[&dref]),
            &stbl(t, samples, start),
        ],
    );
    let mdia = boxed(
        b"mdia",
        &[&boxed(b"mdhd", &[&mdhd]), &boxed(b"hdlr", &[&hdlr]), &minf],
    );
    let trak = boxed(b"trak", &[&boxed(b"tkhd", &[&tkhd]), &mdia]);
    boxed(b"moov", &[&boxed(b"mvhd", &[&mvhd]), &trak])
}

fn stbl(t: &Track<'_>, samples: &[Sample], start: u32) -> Vec<u8> {
    let short = |n: usize| (n as u16).to_be_bytes();
    let avcc = boxed(
        b"avcC",
        &[
            &[1, t.sps[1], t.sps[2], t.sps[3], 0xff, 0xe1],
            &short(t.sps.len()),
            t.sps,
            &[1],
            &short(t.pps.len()),
            t.pps,
        ],
    );
    // Colours are BT.709 with black at 16 and white at 235, as in any HD video.
    let colr = boxed(b"colr", &[b"nclx", &[0, 1, 0, 1, 0, 1, 0]]);
    let mut avc1 = vec![0, 0, 0, 0, 0, 0, 0, 1];
    avc1.extend([0; 16]);
    avc1.extend(t.width.to_be_bytes());
    avc1.extend(t.height.to_be_bytes());
    avc1.extend(words(&[0x0048_0000, 0x0048_0000, 0]));
    avc1.extend([0, 1]);
    avc1.extend([0; 32]);
    avc1.extend([0, 24, 0xff, 0xff]);
    let avc1 = boxed(b"avc1", &[&avc1, &avcc, &colr]);

    // Run-length coded frame lengths.
    let mut runs: Vec<[u32; 2]> = Vec::new();
    for s in samples {
        match runs.last_mut() {
            Some(r) if r[1] == s.ticks => r[0] += 1,
            _ => runs.push([1, s.ticks]),
        }
    }
    let keys: Vec<u32> = (1..)
        .zip(samples)
        .filter(|(_, s)| s.key)
        .map(|(i, _)| i as u32)
        .collect();
    let sizes: Vec<u32> = samples.iter().map(|s| s.data.len() as u32).collect();
    let n = samples.len() as u32;
    boxed(
        b"stbl",
        &[
            &boxed(b"stsd", &[&words(&[0, 1]), &avc1]),
            &boxed(
                b"stts",
                &[&words(&[0, runs.len() as u32]), &words(runs.as_flattened())],
            ),
            &boxed(b"stss", &[&words(&[0, keys.len() as u32]), &words(&keys)]),
            &boxed(b"stsc", &[&words(&[0, 1, 1, n, 1])]),
            &boxed(b"stsz", &[&words(&[0, 0, n]), &words(&sizes)]),
            &boxed(b"stco", &[&words(&[0, 1, start])]),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_nest_exactly_and_the_index_points_at_the_pictures() {
        fn walk(b: &[u8], path: &str, seen: &mut Vec<String>) {
            let mut at = 0;
            while at < b.len() {
                let len = u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize;
                let kind = std::str::from_utf8(&b[at + 4..at + 8]).unwrap();
                assert!(len >= 8 && at + len <= b.len(), "{path}/{kind} runs over");
                let path = format!("{path}/{kind}");
                if ["moov", "trak", "mdia", "minf", "dinf", "stbl"].contains(&kind) {
                    walk(&b[at + 8..at + len], &path, seen);
                }
                seen.push(path);
                at += len;
            }
        }
        let track = Track {
            width: 64,
            height: 48,
            sps: &[0x67, 66, 0xc0, 30, 1],
            pps: &[0x68, 2],
        };
        let sample = |b: u8, ticks, key| Sample {
            data: vec![b; 9],
            ticks,
            key,
        };
        let file = mp4(
            &track,
            &[sample(0xaa, 3000, true), sample(0xbb, 9000, false)],
        )
        .unwrap();
        let mut seen = Vec::new();
        walk(&file, "", &mut seen);
        assert!(seen.contains(&"/moov/trak/mdia/minf/stbl/stco".to_owned()));
        let at = file.windows(4).position(|w| w == b"stco").unwrap();
        let start = u32::from_be_bytes(file[at + 12..at + 16].try_into().unwrap()) as usize;
        assert_eq!(&file[start..start + 9], &[0xaa; 9]);
        assert_eq!(start + 18, file.len());
    }
}
