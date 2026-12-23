// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use super::{header_button::HeaderButton, header_button_group::HeaderButtonGroup};
use gpui::{App, Context, Entity, Render, Window, prelude::*};
pub struct NavigationButtons {
    group: Entity<HeaderButtonGroup>,
    back: Entity<HeaderButton>,
    forward: Entity<HeaderButton>,
}
impl NavigationButtons {
    pub fn new(cx: &mut App) -> Self {
        let group = cx.new(|cx| {
            let mut g = HeaderButtonGroup::new();
            g.add_button("chevron-left", 16., cx);
            g.add_button("chevron-right", 16., cx);
            g
        });
        Self {
            back: group.read(cx).buttons()[0].clone(),
            forward: group.read(cx).buttons()[1].clone(),
            group,
        }
    }
    pub fn back(&self) -> &Entity<HeaderButton> {
        &self.back
    }
    pub fn forward(&self) -> &Entity<HeaderButton> {
        &self.forward
    }
    pub fn group(&self) -> &Entity<HeaderButtonGroup> {
        &self.group
    }
}
impl Render for NavigationButtons {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.group.clone()
    }
}
