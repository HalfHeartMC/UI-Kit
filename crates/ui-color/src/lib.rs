#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba8 {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

fn scale(channel: u8, alpha: u8) -> u8 {
    ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8
}

impl Rgba8 {
    pub const fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Rgba8 {
        Rgba8 {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub fn parse_hex(text: &str) -> Option<Rgba8> {
        let digits = text.strip_prefix('#')?;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let wide: String = match digits.len() {
            3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
            6 | 8 => digits.to_owned(),
            _ => return None,
        };
        let byte = |start: usize| u8::from_str_radix(&wide[start..start + 2], 16).ok();
        let alpha = if wide.len() == 8 { byte(6)? } else { 255 };
        Some(Rgba8::new(byte(0)?, byte(2)?, byte(4)?, alpha))
    }

    pub fn premultiply(self) -> Rgba8 {
        Rgba8::new(
            scale(self.red, self.alpha),
            scale(self.green, self.alpha),
            scale(self.blue, self.alpha),
            self.alpha,
        )
    }

    pub fn interpolate(self, other: Rgba8, amount: f32) -> Rgba8 {
        let amount = amount.clamp(0.0, 1.0);
        let mix = |from: f32, to: f32| from + (to - from) * amount;
        let alpha = mix(f32::from(self.alpha), f32::from(other.alpha));
        if alpha <= 0.0 {
            return Rgba8::new(0, 0, 0, 0);
        }
        let channel = |from: u8, to: u8| {
            let premultiplied = mix(
                f32::from(from) * f32::from(self.alpha),
                f32::from(to) * f32::from(other.alpha),
            );
            (premultiplied / alpha).round() as u8
        };
        Rgba8::new(
            channel(self.red, other.red),
            channel(self.green, other.green),
            channel(self.blue, other.blue),
            alpha.round() as u8,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_hex_length() {
        assert_eq!(Rgba8::parse_hex("#f00"), Some(Rgba8::new(255, 0, 0, 255)));
        assert_eq!(Rgba8::parse_hex("#f008"), Some(Rgba8::new(255, 0, 0, 136)));
        assert_eq!(
            Rgba8::parse_hex("#102030"),
            Some(Rgba8::new(16, 32, 48, 255))
        );
        assert_eq!(
            Rgba8::parse_hex("#10203040"),
            Some(Rgba8::new(16, 32, 48, 64))
        );
    }

    #[test]
    fn rejects_bad_hex() {
        for text in [
            "",
            "f00",
            "#",
            "#12",
            "#ggg",
            "#+1+1+1",
            "#\u{e9}\u{e9}\u{e9}",
        ] {
            assert_eq!(Rgba8::parse_hex(text), None, "{text}");
        }
    }

    #[test]
    fn transparent_color_does_not_bleed_into_the_mix() {
        let clear_green = Rgba8::new(0, 255, 0, 0);
        let red = Rgba8::new(255, 0, 0, 255);
        assert_eq!(
            clear_green.interpolate(red, 0.5),
            Rgba8::new(255, 0, 0, 128)
        );
        assert_eq!(red.premultiply(), red);
        assert_eq!(Rgba8::new(255, 255, 255, 128).premultiply().red, 128);
    }
}
