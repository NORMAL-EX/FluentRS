//! 生成代码（勿手改）：tokens.rs ← tools/extract_tokens.py；anim_accept.rs ← tools/lottie2rs.py；icons.rs ← tools/build_icons.py。
#[allow(clippy::all)]
pub mod anim_accept;
pub mod anim_chevron;
pub mod anim_globalnav;
pub mod anim_settings;
pub mod anim_back;
pub mod anim_ring_indeterminate;
pub mod anim_ring_determinate;
#[allow(clippy::all)]
pub mod icons;
#[allow(clippy::all)]
pub mod tokens;
use crate::res::StyleDef;
pub fn style_by_key(k: &str) -> Option<&'static StyleDef> {
    use tokens::*;
    [&STYLE_BUTTON_DEFAULT, &STYLE_BUTTON_ACCENT, &STYLE_CONTENT_DIALOG, &STYLE_SETTINGS_CARD, &STYLE_EXPANDER, &STYLE_EXPANDER_HEADER_DOWN, &STYLE_TOGGLEBUTTON_DEFAULT, &STYLE_SETTINGS_EXPANDER, &STYLE_SETTINGS_EXPANDER_ITEM, &STYLE_SETTINGS_EXPANDER_ITEM_CLICKABLE, &STYLE_SETTINGS_EXPANDER_EXPANDER, &STYLE_SETTINGS_EXPANDER_HEADER_DOWN, &STYLE_NAVVIEW, &STYLE_NAVVIEW_ITEM, &STYLE_NAV_ITEM_PRESENTER_LEFT, &STYLE_NAV_PANE_TOGGLE, &STYLE_SPLITVIEW, &STYLE_NAV_BACK_BUTTON, &STYLE_NAV_HEADER, &STYLE_HYPERLINK_BUTTON, &STYLE_SCROLLBAR, &STYLE_SCROLLVIEWER, &STYLE_PROGRESS_RING, &STYLE_INFOBAR, &STYLE_INFOBAR_CLOSE_BUTTON, &STYLE_CBF_APPBARBUTTON_BASE, &STYLE_CBF_APPBARBUTTON, &STYLE_CBF_OVERFLOW_PRESENTER, &STYLE_CHECKBOX_DEFAULT, &STYLE_TEXTBOX_DEFAULT, &STYLE_TEXTBOX_DELETE_BUTTON, &STYLE_TEXT_BASE,
     &STYLE_TEXT_BODY, &STYLE_TEXT_BODY_STRONG, &STYLE_TEXT_CAPTION, &STYLE_TEXT_SUBTITLE, &STYLE_TEXT_TITLE]
        .into_iter().find(|s| s.key == k)
}
/// 控件的默认样式（隐式样式）：ToggleButton_themeresources.xaml:179（ToggleButton 隐式样式 BasedOn DefaultToggleButtonStyle）；Button_themeresources.xaml:153 `<Style TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}" />`。
pub fn default_style_for(key: &str) -> Option<&'static StyleDef> {
    match key { "AccentButtonStyle" => Some(&tokens::STYLE_BUTTON_DEFAULT), "ExpanderHeaderDownStyle" | "SettingsExpanderHeaderDownStyle" => Some(&tokens::STYLE_TOGGLEBUTTON_DEFAULT), _ => None }
}
