use std::ops::{Add, Neg, Sub};

pub const UNITS_PER_PIXEL: i32 = 60;
pub const MAX_UNITS: i32 = (1 << 30) - 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Au(i32);

impl Au {
    pub const ZERO: Au = Au(0);
    pub const MAX: Au = Au(MAX_UNITS);
    pub const MIN: Au = Au(-MAX_UNITS);

    pub fn new(units: i32) -> Au {
        Au(units.clamp(-MAX_UNITS, MAX_UNITS))
    }

    pub fn from_px(pixels: i32) -> Au {
        Au::new(pixels.saturating_mul(UNITS_PER_PIXEL))
    }

    pub fn from_px_f32(pixels: f32) -> Au {
        let units = f64::from(pixels) * f64::from(UNITS_PER_PIXEL);
        Au::new((units + 0.5).floor() as i32)
    }

    pub fn units(self) -> i32 {
        self.0
    }

    pub fn to_px(self) -> f32 {
        self.0 as f32 / UNITS_PER_PIXEL as f32
    }

    pub fn snap_to_device(self, device_pixels_per_css_pixel: f32) -> i32 {
        let device =
            f64::from(self.0) * f64::from(device_pixels_per_css_pixel) / f64::from(UNITS_PER_PIXEL);
        (device + 0.5).floor() as i32
    }
}

impl Add for Au {
    type Output = Au;
    fn add(self, other: Au) -> Au {
        Au::new(self.0.saturating_add(other.0))
    }
}

impl Sub for Au {
    type Output = Au;
    fn sub(self, other: Au) -> Au {
        Au::new(self.0.saturating_sub(other.0))
    }
}

impl Neg for Au {
    type Output = Au;
    fn neg(self) -> Au {
        Au(-self.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: Au,
    pub y: Au,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub width: Au,
    pub height: Au,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub top: Au,
    pub right: Au,
    pub bottom: Au,
    pub left: Au,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new(x: Au, y: Au, width: Au, height: Au) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    pub fn right(&self) -> Au {
        self.origin.x + self.size.width
    }

    pub fn bottom(&self) -> Au {
        self.origin.y + self.size.height
    }

    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.x < self.right()
            && point.y >= self.origin.y
            && point.y < self.bottom()
    }

    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x = self.origin.x.max(other.origin.x);
        let y = self.origin.y.max(other.origin.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > x && bottom > y).then(|| Rect::new(x, y, right - x, bottom - y))
    }

    pub fn shrink(&self, edges: Edges) -> Rect {
        Rect::new(
            self.origin.x + edges.left,
            self.origin.y + edges.top,
            (self.size.width - edges.left - edges.right).max(Au::ZERO),
            (self.size.height - edges.top - edges.bottom).max(Au::ZERO),
        )
    }

    pub fn snap_to_device(&self, scale: f32) -> DeviceRect {
        DeviceRect {
            left: self.origin.x.snap_to_device(scale),
            top: self.origin.y.snap_to_device(scale),
            right: self.right().snap_to_device(scale),
            bottom: self.bottom().snap_to_device(scale),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_rounds_half_up() {
        assert_eq!(Au::from_px(2).units(), 120);
        assert_eq!(Au::from_px_f32(0.5).units(), 30);
        assert_eq!(Au::from_px_f32(0.125).units(), 8);
        assert_eq!(Au::from_px_f32(-0.125).units(), -7);
    }

    #[test]
    fn clamps_instead_of_overflowing() {
        assert_eq!(Au::from_px(i32::MAX), Au::MAX);
        assert_eq!(Au::MAX + Au::MAX, Au::MAX);
        assert_eq!(Au::MIN - Au::MAX, Au::MIN);
        assert_eq!(Au::from_px_f32(f32::INFINITY), Au::MAX);
        assert_eq!(Au::from_px_f32(f32::NAN), Au::ZERO);
    }

    #[test]
    fn snaps_shared_edges_to_the_same_pixel() {
        let half = Au::new(30);
        let first = Rect::new(Au::ZERO, Au::ZERO, Au::from_px(10) + half, Au::from_px(1));
        let second = Rect::new(first.right(), Au::ZERO, Au::from_px(10), Au::from_px(1));
        assert_eq!(
            first.snap_to_device(1.0).right,
            second.snap_to_device(1.0).left
        );
    }

    #[test]
    fn intersects_and_shrinks() {
        let a = Rect::new(Au::ZERO, Au::ZERO, Au::new(10), Au::new(10));
        let b = Rect::new(Au::new(10), Au::ZERO, Au::new(10), Au::new(10));
        assert_eq!(a.intersection(&b), None);
        assert!(!a.contains(Point {
            x: Au::new(10),
            y: Au::ZERO
        }));
        let big = Edges {
            left: Au::new(20),
            ..Edges::default()
        };
        assert_eq!(a.shrink(big).size.width, Au::ZERO);
    }
}
