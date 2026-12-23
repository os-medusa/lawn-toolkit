// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! RGB source profiles transformed by the existing image-rs colour-management engine.
use moxcms::{
    Chromaticity, ColorPrimaries, ColorProfile, DataColorSpace, Layout, Transform8BitExecutor, XyY,
};
use std::sync::Arc;
pub struct SourceProfile {
    transform: Arc<Transform8BitExecutor>,
}
impl SourceProfile {
    fn from_profile(profile: &ColorProfile) -> Option<Self> {
        if profile.color_space != DataColorSpace::Rgb {
            return None;
        }
        let transform = profile
            .create_transform_8bit(
                Layout::Rgba,
                &ColorProfile::new_srgb(),
                Layout::Rgba,
                Default::default(),
            )
            .ok()?;
        // As skcms_ApproximatelyEqualProfiles does, skip a conversion that
        // leaves representative 8-bit colours unchanged to within one code.
        let mut reference = Vec::with_capacity(5 * 5 * 5 * 4);
        for r in [0u8, 32, 96, 192, 255] {
            for g in [0u8, 32, 96, 192, 255] {
                for b in [0u8, 32, 96, 192, 255] {
                    reference.extend_from_slice(&[r, g, b, 255]);
                }
            }
        }
        let mut out = vec![0; reference.len()];
        transform.transform(&reference, &mut out).ok()?;
        if out.iter().zip(&reference).all(|(a, b)| a.abs_diff(*b) <= 1) {
            None
        } else {
            Some(Self { transform })
        }
    }
    pub fn from_icc(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > 16 << 20 {
            return None;
        }
        Self::from_profile(&ColorProfile::new_from_slice(bytes).ok()?)
    }
    /// Six RGB coordinates followed by white x,y. HDR needs tone-mapping
    /// and does not enter the SDR colour transform.
    pub fn from_cicp(transfer: i32, xy: [f32; 8]) -> Option<Self> {
        if !matches!(transfer, 1 | 2 | 6 | 8 | 13 | 14 | 15)
            || !xy.iter().all(|x| x.is_finite())
            || xy[7] <= 0.
        {
            return None;
        }
        let mut p = ColorProfile::new_srgb();
        if transfer == 8 {
            let l = ColorProfile::new_aces_cg_linear();
            p.red_trc = l.red_trc;
            p.green_trc = l.green_trc;
            p.blue_trc = l.blue_trc;
        }
        let color = |x, y| Chromaticity { x, y };
        let primaries = ColorPrimaries {
            red: color(xy[0], xy[1]),
            green: color(xy[2], xy[3]),
            blue: color(xy[4], xy[5]),
        };
        let white = XyY::new(f64::from(xy[6]), f64::from(xy[7]), 1.);
        let m = ColorProfile::colorants_matrix(white, primaries);
        if !m.v.iter().flatten().all(|x| x.is_finite()) {
            return None;
        }
        p.update_rgb_colorimetry(white, primaries);
        Self::from_profile(&p)
    }
    pub fn from_webp(data: &[u8]) -> Option<Self> {
        if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WEBP" {
            return None;
        }
        let mut chunks = &data[12..];
        while chunks.len() >= 8 {
            let n = u32::from_le_bytes(chunks[4..8].try_into().unwrap()) as usize;
            let body = chunks.get(8..8usize.checked_add(n)?)?;
            if &chunks[..4] == b"ICCP" {
                return Self::from_icc(body);
            }
            chunks = chunks.get(8usize.checked_add(n)?.checked_add(n & 1)?..)?;
        }
        None
    }
    /// Keeps alpha and row padding; BGRA and premultiplication describe
    /// the buffer's existing representation. Returns false for invalid bounds.
    pub fn to_srgb(
        &self,
        pixels: &mut [u8],
        w: usize,
        h: usize,
        stride: usize,
        bgra: bool,
        premultiplied: bool,
    ) -> bool {
        if w == 0 || h == 0 {
            return true;
        }
        let Some(row) = w.checked_mul(4) else {
            return false;
        };
        let Some(end) = (h - 1).checked_mul(stride).and_then(|v| v.checked_add(row)) else {
            return false;
        };
        if stride < row || end > pixels.len() {
            return false;
        }
        let mut source = vec![0; row];
        let mut result = vec![0; row];
        for y in 0..h {
            let dest = &mut pixels[y * stride..][..row];
            source.copy_from_slice(dest);
            for p in source.chunks_exact_mut(4) {
                if bgra {
                    p.swap(0, 2);
                }
                let a = u32::from(p[3]);
                if premultiplied {
                    for c in &mut p[..3] {
                        *c = if a == 0 {
                            0
                        } else {
                            ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8
                        };
                    }
                }
            }
            if self.transform.transform(&source, &mut result).is_err() {
                return false;
            }
            for (p, orig) in result.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
                p[3] = orig[3];
                if premultiplied {
                    let a = u32::from(p[3]);
                    for c in &mut p[..3] {
                        *c = ((u32::from(*c) * a + 127) / 255) as u8;
                    }
                }
                if bgra {
                    p.swap(0, 2);
                }
            }
            dest.copy_from_slice(&result);
        }
        true
    }
}
