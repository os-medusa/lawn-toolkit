// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ui/text_context.cpp's metrics for a specific OpenType face. This is the
//! application-facing measurement API, not GPUI's shaping or font renderer.
use ttf_parser::{Face, Tag};
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VerticalMetrics {
    pub ascent: f64,
    pub descent: f64,
    pub x_height: f64,
    pub cap_height: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct FontTables {
    units: i64,
    ascent: i32,
    descent: i32,
    x_height: i16,
    cap_height: Option<i16>,
}
impl FontTables {
    /// Holds the same immutable scalar table values as the source cache.
    /// It does not hold a font file or platform context after reading.
    pub fn from_face(f: &Face<'_>) -> Self {
        let (mut a, mut d, mut x, mut cap) = (0, 0, 0, None);
        if let Some(h) = f
            .raw_face()
            .table(Tag::from_bytes(b"hhea"))
            .filter(|t| t.len() >= 10)
        {
            let ha = i32::from(i16::from_be_bytes([h[4], h[5]]));
            let hd = i32::from(i16::from_be_bytes([h[6], h[7]]));
            if ha != 0 || hd != 0 {
                a = ha;
                d = -hd;
            }
        }
        if let Some(o) = f
            .raw_face()
            .table(Tag::from_bytes(b"OS/2"))
            .filter(|t| t.len() >= 78)
        {
            let u = |i| u16::from_be_bytes([o[i], o[i + 1]]);
            let i = |i| i16::from_be_bytes([o[i], o[i + 1]]);
            if u(62) & 0x80 != 0 {
                if i(68) != 0 || i(70) != 0 {
                    a = i32::from(i(68));
                    d = -i32::from(i(70));
                }
            } else if u(74) != 0 || u(76) != 0 {
                a = i32::from(u(74));
                d = i32::from(u(76));
            }
            if o.len() >= 90 {
                x = i(86);
                if u(0) >= 2 {
                    cap = Some(i(88));
                }
            }
        }
        if a == 0 && d == 0 {
            a = i32::from(f.ascender());
            d = -i32::from(f.descender());
        }
        Self {
            units: i64::from(f.units_per_em().max(1)),
            ascent: a,
            descent: d,
            x_height: x,
            cap_height: cap,
        }
    }
    /// Normal/full fontconfig hinting is passed by the caller, e.g.
    /// FontConfiguration::horizontally_hinted_for(text_context.locale()).
    pub fn metrics(
        self,
        size: f64,
        scale: f64,
        hinted_layout: bool,
        fontconfig_hinted: bool,
    ) -> VerticalMetrics {
        if !size.is_finite() || !(0.0..=32768.0).contains(&size) {
            return VerticalMetrics::default();
        }
        fn div(a: i64, b: i64) -> i64 {
            let v = ((a.abs() << 6) + b / 2) / b;
            if a < 0 { -v } else { v }
        }
        let line = |v: i32| {
            let mut n = div((f64::from(v) * size * 64.) as i64, self.units * 64);
            if scale == 1. && hinted_layout && fontconfig_hinted {
                n = (n + 32) & !63;
            }
            n as f64 / 64.
        };
        let ppem = size.round() as i64;
        let x = if self.x_height > 0 {
            div(i64::from(self.x_height) * ppem * 64, self.units * 64)
        } else {
            0
        };
        let cap = self
            .cap_height
            .map(|c| {
                let y = (ppem * 64 * 65536 + self.units / 2) / self.units;
                let product = i64::from(c) * y;
                product.signum() * ((product.abs() + 0x8000) >> 16)
            })
            .unwrap_or(0);
        VerticalMetrics {
            ascent: line(self.ascent),
            descent: line(self.descent),
            x_height: x as f64 / 64.,
            cap_height: cap as f64 / 64.,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_rounding_is_only_at_unit_scale_with_hinted_layout() {
        let f = FontTables {
            units: 2048,
            ascent: 1901,
            descent: 483,
            x_height: 1100,
            cap_height: Some(1480),
        };
        let h = f.metrics(16., 1., true, true);
        assert_eq!((h.ascent, h.descent), (15., 4.));
        assert_eq!((h.x_height, h.cap_height), (8.59375, 11.5625));
        let u = f.metrics(16., 1.25, true, true);
        assert_eq!((u.ascent, u.descent), (14.859375, 3.78125));
        assert_eq!(u, f.metrics(16., 1., false, true));
        assert_eq!(u, f.metrics(16., 1., true, false));
    }
    #[test]
    fn original_dejavu_static_face_has_real_line_metrics() {
        let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf") else {
            return;
        };
        let face = Face::parse(&bytes, 0).unwrap();
        let t = FontTables::from_face(&face);
        let metrics = t.metrics(16., 1., true, true);
        assert_eq!((metrics.ascent, metrics.descent), (15., 4.));
    }
}
