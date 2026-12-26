// SPDX-License-Identifier: BSD-3-Clause
//! Link related independent tests together to avoid dozens of copies of GPUI.
#[path = "gpui_animated_image_test.rs"]
mod gpui_animated_image_test;
#[path = "gpui_dialogs_test.rs"]
mod gpui_dialogs_test;
#[path = "gpui_header_controls_test.rs"]
mod gpui_header_controls_test;
#[path = "gpui_image_view_test.rs"]
mod gpui_image_view_test;
#[path = "gpui_menu_test.rs"]
mod gpui_menu_test;
#[path = "gpui_platform_test.rs"]
mod gpui_platform_test;
// The retained-bitmap test installs a process-global mock dynamic texture
// backend; it runs as its own Cargo target, not alongside real GPU captures.
#[path = "gpui_scroll_test.rs"]
mod gpui_scroll_test;
#[path = "gpui_text_area_test.rs"]
mod gpui_text_area_test;
#[path = "gpui_text_layout_test.rs"]
mod gpui_text_layout_test;
#[path = "gpui_theme_test.rs"]
mod gpui_theme_test;
#[path = "gpui_thumbnail_cache_test.rs"]
mod gpui_thumbnail_cache_test;
#[path = "gpui_widget_test.rs"]
mod gpui_widget_test;
#[path = "gpui_zoomable_image_view_test.rs"]
mod gpui_zoomable_image_view_test;
#[path = "shape_native_test.rs"]
mod shape_native_test;
#[path = "window_tab_bar_native.rs"]
mod window_tab_bar_native;

#[path = "gpui_application_language_test.rs"]
mod gpui_application_language_test;
#[path = "gpui_dated_icon_test.rs"]
mod gpui_dated_icon_test;
#[path = "gpui_editing_menu_test.rs"]
mod gpui_editing_menu_test;
#[path = "gpui_embedded_test.rs"]
mod gpui_embedded_test;
#[path = "gpui_icon_loader_test.rs"]
mod gpui_icon_loader_test;
#[path = "gpui_label_layout_test.rs"]
mod gpui_label_layout_test;
#[path = "gpui_selection_scroll_test.rs"]
mod gpui_selection_scroll_test;
#[path = "gpui_wayland_native_test.rs"]
mod gpui_wayland_native_test;
#[path = "outer_shadow_native_test.rs"]
mod outer_shadow_native_test;
#[path = "path_access_native_test.rs"]
mod path_access_native_test;
#[path = "scroller_native_test.rs"]
mod scroller_native_test;
#[path = "view_input_test.rs"]
mod view_input_test;

#[path = "gpui_search_field_test.rs"]
mod gpui_search_field_test;

#[path = "gpui_progress_base_test.rs"]
mod gpui_progress_base_test;

#[path = "gpui_toggle_contract_test.rs"]
mod gpui_toggle_contract_test;

#[path = "gpui_data_table_test.rs"]
mod gpui_data_table_test;

#[path = "gpui_disclosure_section_test.rs"]
mod gpui_disclosure_section_test;

#[path = "gpui_pagination_bar_test.rs"]
mod gpui_pagination_bar_test;

#[path = "gpui_split_view_test.rs"]
mod gpui_split_view_test;

#[path = "gpui_tooltip_content_test.rs"]
mod gpui_tooltip_content_test;

#[path = "gpui_user_avatar_test.rs"]
mod gpui_user_avatar_test;

#[path = "gpui_navigation_stack_test.rs"]
mod gpui_navigation_stack_test;

#[path = "gpui_color_palette_test.rs"]
mod gpui_color_palette_test;

#[path = "gpui_sparkline_test.rs"]
mod gpui_sparkline_test;

#[path = "gpui_account_badge_test.rs"]
mod gpui_account_badge_test;

#[path = "gpui_button_contract_test.rs"]
mod gpui_button_contract_test;
