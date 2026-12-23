// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::{
    color_mixer::{ColorMixer, ColorMixerFunction, ColorRecipe},
    geometry::Color,
    theme::Theme,
    toolkit_colors::add_toolkit_colors,
};
use std::cell::Cell;
const PLACEHOLDER: Color = Color::rgb(0xFF00FF);

pub struct ColorProvider {
    theme: Theme,
    recipes: Vec<Option<ColorRecipe>>,
    colors: Vec<Cell<Option<Color>>>,
    resolving: Vec<Cell<bool>>,
}
impl ColorProvider {
    pub fn new(theme: &Theme) -> Self {
        Self::with_mixers(theme, &[])
    }
    pub fn with_mixers(theme: &Theme, mixers: &[ColorMixerFunction]) -> Self {
        let mut recipes = Vec::new();
        let mut apply = |function: &dyn Fn(&mut ColorMixer, &Theme)| {
            let mut mixer = ColorMixer::default();
            function(&mut mixer, theme);
            for (id, recipe) in mixer.recipes {
                let id = usize::from(id);
                if id >= recipes.len() {
                    recipes.resize_with(id + 1, || None);
                }
                recipes[id] = Some(recipe);
            }
        };
        apply(&add_toolkit_colors);
        for function in mixers {
            apply(function.as_ref());
        }
        let colors = (0..recipes.len()).map(|_| Cell::new(None)).collect();
        let resolving = (0..recipes.len()).map(|_| Cell::new(false)).collect();
        Self {
            theme: theme.clone(),
            recipes,
            colors,
            resolving,
        }
    }
    pub fn theme(&self) -> &Theme {
        &self.theme
    }
    pub fn dark_mode(&self) -> bool {
        self.theme.dark_mode
    }
    pub fn get(&self, id: impl Into<u16>) -> Color {
        let id = usize::from(id.into());
        let Some(Some(recipe)) = self.recipes.get(id) else {
            eprintln!("lawn-toolkit: no recipe for colour {id}");
            return PLACEHOLDER;
        };
        if let Some(color) = self.colors[id].get() {
            return color;
        }
        if self.resolving[id].get() {
            eprintln!("lawn-toolkit: colour {id} is made from itself");
            return PLACEHOLDER;
        }
        self.resolving[id].set(true);
        let color = recipe.resolve(self);
        self.resolving[id].set(false);
        self.colors[id].set(Some(color));
        color
    }

    // Preserve the current theme's accent and metrics in another colour mode.
    pub fn for_mode(theme: &Theme, dark_mode: bool, mixers: &[ColorMixerFunction]) -> Self {
        if dark_mode == theme.dark_mode {
            return Self::with_mixers(theme, mixers);
        }
        let colors = if dark_mode {
            Theme::dark()
        } else {
            Theme::light()
        };
        let other = Theme {
            dark_mode,
            background: colors.background,
            second_background: colors.second_background,
            alternate_background: colors.alternate_background,
            text: colors.text,
            disabled_text: colors.disabled_text,
            ..theme.clone()
        };
        Self::with_mixers(&other, mixers)
    }
}
