// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{color_id::ColorId, color_provider::ColorProvider, theme::Theme};

fn main() {
    for theme in [Theme::light(), Theme::dark()] {
        let provider = ColorProvider::new(&theme);
        for id in 0..ColorId::ToolkitEnd as u16 {
            println!("{:08x}", provider.get(id).argb());
        }
    }
}
