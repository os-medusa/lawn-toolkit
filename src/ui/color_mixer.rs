// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::{color_id::ColorId, color_provider::ColorProvider, geometry::Color, theme::Theme};
use std::{collections::HashMap, rc::Rc};

#[derive(Clone)]
pub struct ColorRecipe {
    make: Rc<dyn Fn(&ColorProvider) -> Color>,
    fixed: Option<Color>,
}
impl From<Color> for ColorRecipe {
    fn from(color: Color) -> Self {
        Self {
            make: Rc::new(move |_| color),
            fixed: Some(color),
        }
    }
}
impl From<ColorId> for ColorRecipe {
    fn from(id: ColorId) -> Self {
        Self::reference(id)
    }
}
impl ColorRecipe {
    pub fn new(make: impl Fn(&ColorProvider) -> Color + 'static) -> Self {
        Self {
            make: Rc::new(make),
            fixed: None,
        }
    }
    pub fn reference(id: impl Into<u16>) -> Self {
        let id = id.into();
        Self::new(move |provider| provider.get(id))
    }
    pub fn resolve(&self, provider: &ColorProvider) -> Color {
        (self.make)(provider)
    }
    pub fn fixed_color(&self) -> Option<Color> {
        self.fixed
    }
}
pub fn same_color(a: Option<&ColorRecipe>, b: Option<&ColorRecipe>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.fixed_color().is_some() && a.fixed_color() == b.fixed_color(),
        _ => false,
    }
}
pub fn with_alpha(recipe: impl Into<ColorRecipe>, alpha: f64) -> ColorRecipe {
    let recipe = recipe.into();
    ColorRecipe::new(move |provider| recipe.resolve(provider).with_alpha(alpha))
}
pub fn lighter(recipe: impl Into<ColorRecipe>, factor: f64) -> ColorRecipe {
    let recipe = recipe.into();
    ColorRecipe::new(move |provider| recipe.resolve(provider).lighter(factor))
}
pub fn darker(recipe: impl Into<ColorRecipe>, factor: f64) -> ColorRecipe {
    let recipe = recipe.into();
    ColorRecipe::new(move |provider| recipe.resolve(provider).darker(factor))
}
#[derive(Default)]
pub struct ColorMixer {
    pub(super) recipes: HashMap<u16, ColorRecipe>,
}
impl ColorMixer {
    pub fn set(&mut self, id: impl Into<u16>, recipe: impl Into<ColorRecipe>) {
        self.recipes.insert(id.into(), recipe.into());
    }
}
pub type ColorMixerFunction = Box<dyn Fn(&mut ColorMixer, &Theme)>;
