use style::context::QuirksMode;
use style::device::Device;
use style::device::servo::{FontMetricsProvider, MediaData};
use style::font_metrics::FontMetrics;
use style::media_queries::MediaType;
use style::properties::ComputedValues;
use style::properties::style_structs::Font;
use style::queries::values::{
    PrefersColorScheme, PrefersContrast, PrefersReducedMotion, PrefersReducedTransparency,
};
use style::servo::media_features::PointerCapabilities;
use style::values::computed::font::GenericFontFamily;
use style::values::computed::{CSSPixelLength, Length};
use style::values::specified::font::QueryFontMetricsFlags;

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub ratio: f32,
}

#[derive(Debug)]
struct NoFonts;

impl FontMetricsProvider for NoFonts {
    fn query_font_metrics(
        &self,
        _vertical: bool,
        _font: &Font,
        _base_size: CSSPixelLength,
        _flags: QueryFontMetricsFlags,
    ) -> FontMetrics {
        FontMetrics::default()
    }

    fn base_size_for_generic(&self, generic: GenericFontFamily) -> Length {
        Length::new(match generic {
            GenericFontFamily::Monospace => 12.0,
            _ => 16.0,
        })
    }
}

pub(crate) fn device(viewport: Viewport, quirks: QuirksMode) -> Device {
    let size = euclid::Size2D::new(viewport.width, viewport.height);
    let ratio = euclid::Scale::new(viewport.ratio);
    let media = MediaData {
        media_type: MediaType::screen(),
        viewport_size: size,
        device_size: size * ratio,
        device_pixel_ratio: ratio,
        quirks_mode: quirks,
        prefers_color_scheme: PrefersColorScheme::Light,
        prefers_contrast: PrefersContrast::NoPreference,
        prefers_reduced_motion: PrefersReducedMotion::NoPreference,
        prefers_reduced_transparency: PrefersReducedTransparency::NoPreference,
        primary_pointer_capabilities: PointerCapabilities::default(),
        all_pointer_capabilities: PointerCapabilities::default(),
    };
    Device::new(
        ComputedValues::initial_values_with_font_override(Font::initial_values()),
        Box::new(NoFonts),
        "Submit Query".into(),
        (0, 0),
        media,
    )
}
