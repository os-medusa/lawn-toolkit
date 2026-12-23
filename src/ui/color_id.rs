// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum ColorId {
    // The appearance's colours, as Theme holds them.
    Background,
    SecondBackground,
    AlternateBackground,
    Text,
    DisabledText,
    Highlight,
    HighlightedText,

    // A destructive action, such as deleting.
    DestructiveAction,
    // A hairline between rows or parts of a panel.
    Separator,
    // Under a header, and between a list's header and its rows.
    HeaderSeparator,
    // A pressed row or item of a list or a sidebar.
    ItemPressed,
    // An application window over the compositor's blur.
    TranslucentWindowBackground,
    TranslucentWindowBackgroundInactive,

    ButtonBackground,
    ButtonBackgroundHovered,
    ButtonBackgroundPressed,
    ButtonFocusRing,

    ComboBoxBackground,
    ComboBoxBackgroundPressed,
    ComboBoxFocusBorder,
    // A list row's choice.
    RowComboBoxHovered,
    RowComboBoxOpen,

    // Check box and radio button indicators.
    ToggleBackground,
    ToggleBackgroundChecked,
    ToggleBorder,
    ToggleBorderChecked,
    ToggleFocusRing,
    CheckBoxInnerEdge,
    CheckBoxInnerEdgeChecked,
    // The check, or the radio button's dot.
    ToggleMark,

    SwitchTrack,
    SwitchTrackOn,
    SwitchHandle,

    SliderTrack,
    SliderTrackFilled,
    SliderTickMark,
    SliderHandle,
    SliderHandlePressed,
    SliderHandleBorder,
    SliderHandleShadow,
    SliderHandleShadowPressed,

    SegmentedControlTrack,
    SegmentedControlPlate,
    SegmentedControlPlateShadow,
    SegmentedControlTextPressed,
    // The tab style.
    SegmentedTabBackground,
    SegmentedTabPlateShadow,

    ScrollBarThumb,
    ScrollBarThumbDragging,

    TextFieldPlaceholder,
    TextFieldFocusRing,

    RoundButtonHovered,
    RoundButtonPressed,

    HeaderButtonTint,

    // An alert's window and its text.
    AlertBackground,
    AlertText,

    DialogButtonBackground,
    DialogButtonBackgroundPressed,
    DialogButtonProminentText,
    DialogButtonDestructiveBackground,
    DialogButtonDestructiveText,
    DialogButtonFocusRing,

    MenuHighlight,
    MenuSeparator,
    MenuDisabledText,
    MenuShortcutText,
    MenuArrow,
    MenuArrowDisabled,
    MenuScrollIndicator,

    WindowTabBarTrack,
    WindowTabBarSelected,
    WindowTabBarSelectedEdge,

    ToolTipBackground,
    ToolTipShadow,
    ToastShadow,

    ToolkitEnd,

    ApplicationFirst = 1024,
}
impl From<ColorId> for u16 {
    fn from(id: ColorId) -> Self {
        id as u16
    }
}
