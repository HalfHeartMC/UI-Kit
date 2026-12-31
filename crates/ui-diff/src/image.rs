#[derive(Clone, Copy, Debug)]
pub struct Image<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tolerance {
    pub channel: u8,
    pub pixels: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub differing: u64,
    pub over_channel: u64,
    pub largest: u8,
    pub bounds: Option<Bounds>,
    pub difference: Vec<u8>,
}

impl Report {
    pub fn passes(&self, tolerance: Tolerance) -> bool {
        self.over_channel == 0 && self.differing <= tolerance.pixels
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    SizeMismatch {
        expected: (u32, u32),
        actual: (u32, u32),
    },
    BadLength,
}

fn expected_length(image: &Image) -> Option<usize> {
    (image.width as usize)
        .checked_mul(image.height as usize)?
        .checked_mul(4)
}

pub fn compare(expected: Image, actual: Image, tolerance: Tolerance) -> Result<Report, Error> {
    if (expected.width, expected.height) != (actual.width, actual.height) {
        return Err(Error::SizeMismatch {
            expected: (expected.width, expected.height),
            actual: (actual.width, actual.height),
        });
    }
    let length = expected_length(&expected).ok_or(Error::BadLength)?;
    if expected.rgba.len() != length || actual.rgba.len() != length {
        return Err(Error::BadLength);
    }
    let mut report = Report {
        differing: 0,
        over_channel: 0,
        largest: 0,
        bounds: None,
        difference: Vec::with_capacity(length),
    };
    let pairs = expected
        .rgba
        .chunks_exact(4)
        .zip(actual.rgba.chunks_exact(4));
    for (index, (want, got)) in pairs.enumerate() {
        let delta = want
            .iter()
            .zip(got)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        if delta == 0 {
            report.difference.extend([0, 0, 0, 255]);
            continue;
        }
        report.difference.extend([255, 0, 0, 255]);
        report.differing += 1;
        report.over_channel += u64::from(delta > tolerance.channel);
        report.largest = report.largest.max(delta);
        let x = (index % expected.width as usize) as u32;
        let y = (index / expected.width as usize) as u32;
        let bounds = report.bounds.get_or_insert(Bounds {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
        });
        bounds.left = bounds.left.min(x);
        bounds.right = bounds.right.max(x + 1);
        bounds.bottom = y + 1;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(rgba: &[u8]) -> Image<'_> {
        Image {
            width: 2,
            height: 2,
            rgba,
        }
    }

    #[test]
    fn identical_images_pass_with_no_tolerance() {
        let pixels = [7; 16];
        let report = compare(image(&pixels), image(&pixels), Tolerance::default()).unwrap();
        assert!(report.passes(Tolerance::default()));
        assert_eq!((report.differing, report.bounds), (0, None));
    }

    #[test]
    fn reports_count_size_and_place_of_differences() {
        let want = [0; 16];
        let mut got = want;
        got[4] = 3;
        got[11] = 9;
        let loose = Tolerance {
            channel: 9,
            pixels: 2,
        };
        let report = compare(image(&want), image(&got), loose).unwrap();
        assert_eq!((report.differing, report.largest), (2, 9));
        assert_eq!(
            report.bounds,
            Some(Bounds {
                left: 0,
                top: 0,
                right: 2,
                bottom: 2
            })
        );
        assert_eq!(&report.difference[4..8], &[255, 0, 0, 255]);
        assert!(report.passes(loose));
        assert!(!report.passes(Tolerance {
            channel: 9,
            pixels: 1
        }));
        let strict = compare(image(&want), image(&got), Tolerance::default()).unwrap();
        assert!(!strict.passes(Tolerance::default()));
    }

    #[test]
    fn rejects_mismatched_or_short_buffers() {
        let pixels = [0; 16];
        let wide = Image {
            width: 4,
            height: 1,
            rgba: &pixels,
        };
        let none = Tolerance::default();
        assert!(matches!(
            compare(image(&pixels), wide, none),
            Err(Error::SizeMismatch { .. })
        ));
        assert_eq!(
            compare(image(&pixels[..12]), image(&pixels), none),
            Err(Error::BadLength)
        );
    }
}
