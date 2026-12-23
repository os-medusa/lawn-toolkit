// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Source descriptions from ui/view_underlay.h. GPUI's public native primitives
//! cannot execute custom per-view SkSL or read the pixels behind a subtree.
use super::{
    geometry::{PointF, RectF},
    painter::Unsupported,
};
#[derive(Clone, Debug, PartialEq)]
pub struct UnderlayInput {
    pub name: String,
    pub blur: f64,
    pub power: f64,
}
impl Default for UnderlayInput {
    fn default() -> Self {
        Self {
            name: String::new(),
            blur: 0.,
            power: 1.,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plain,
    Lengths,
    Points,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnderlayUniform {
    pub name: String,
    pub values: Vec<f32>,
    pub kind: Kind,
}
impl UnderlayUniform {
    /// Source uniform mapping, even for a final unpaired float in a point array.
    pub fn device_values(&self, unit: f32, to_device: impl Fn(PointF) -> PointF) -> Vec<f32> {
        let mut v = self.values.clone();
        match self.kind {
            Kind::Plain => {}
            Kind::Lengths => v.iter_mut().for_each(|n| *n *= unit),
            Kind::Points => {
                for pair in v.chunks_exact_mut(2) {
                    let p = to_device(PointF {
                        x: pair[0].into(),
                        y: pair[1].into(),
                    });
                    pair[0] = p.x as f32;
                    pair[1] = p.y as f32;
                }
            }
        }
        v
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct ViewUnderlay {
    pub key: u64,
    pub rect: RectF,
    pub reach: f64,
    pub opacity: f64,
    pub shader: String,
    pub inputs: Vec<UnderlayInput>,
    pub uniforms: Vec<UnderlayUniform>,
}
impl Default for ViewUnderlay {
    fn default() -> Self {
        Self {
            key: 0,
            rect: Default::default(),
            reach: 0.,
            opacity: 1.,
            shader: Default::default(),
            inputs: vec![],
            uniforms: vec![],
        }
    }
}
impl ViewUnderlay {
    pub fn render(&self) -> Result<(), Unsupported> {
        Err(Unsupported(
            "ViewUnderlay backdrop sampling and custom runtime shader",
        ))
    }
}
