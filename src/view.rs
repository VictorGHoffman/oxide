//! All widgets. Everything here is read-only over the application state.

use iced::font::{self, Font};
use iced::mouse::Interaction;
use iced::widget::{
    button, rich_text, span, checkbox, column, container, mouse_area, opaque, pick_list, radio, row, scrollable,
    space, stack, text, text_editor, text_input, tooltip, Column, Row,
};
use iced::{color, Background, Border, Color, Element, Fill, Length, Padding, Theme};

use crate::app::*;
use crate::certs::CertKind;
use crate::highlight;
use crate::htmlview;
use crate::jsontree;
use crate::http::{format_duration, format_size};
use crate::model::*;
use crate::suggest;
use crate::theme;
use crate::varpaint;
use crate::vars;

// ───────────────────────────── palette helpers ─────────────────────────────

const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};
const SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};
const ITALIC: Font = Font {
    style: font::Style::Italic,
    ..Font::DEFAULT
};

fn method_color(method: Method) -> Color {
    match method {
        Method::Get => color!(0x4caf7d),
        Method::Post => color!(0xe5a93c),
        Method::Put => color!(0x4c8df6),
        Method::Patch => color!(0xa97cf0),
        Method::Delete => color!(0xe5534b),
        Method::Options => color!(0xe879b9),
        Method::Head => color!(0x3fb8c4),
    }
}

fn status_color(code: u16) -> Color {
    match code {
        200..=299 => color!(0x4caf7d),
        300..=399 => color!(0x4c8df6),
        400..=499 => color!(0xe5a93c),
        _ => color!(0xe5534b),
    }
}

fn accent_text(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(theme.extended_palette().primary.base.color),
    }
}

fn muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.palette().text.scale_alpha(0.55)),
    }
}

fn shortcut_label(keys: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    keys.replace("Ctrl", modifier)
}

// ───────────────────────────── shape ─────────────────────────────

/// Corner radii used everywhere, so the whole UI stays consistently round.
const RADIUS_SM: f32 = 6.0;
const RADIUS_MD: f32 = 8.0;
const RADIUS_LG: f32 = 12.0;

/// Resting, hovered and focused looks shared by the inputs: nearly part of the
/// background until the mouse is over them.
fn field_look(theme: &Theme, state: FieldState) -> (Background, Color) {
    let p = theme.extended_palette();
    match state {
        FieldState::Rest => (
            p.background.weak.color.scale_alpha(0.55).into(),
            p.background.strong.color.scale_alpha(0.5),
        ),
        FieldState::Hover => (p.background.weak.color.into(), p.background.strong.color),
        FieldState::Focus => (p.background.base.color.into(), p.primary.base.color),
    }
}

#[derive(Clone, Copy)]
enum InputLook {
    Bare,
    Blend,
    Url,
    Classic,
}

#[derive(Clone, Copy)]
enum FieldState {
    Rest,
    Hover,
    Focus,
}

/// Plain fields blend into the background until the mouse is over them or they have focus.
fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    style.border.radius = RADIUS_MD.into();
    match status {
        text_input::Status::Active | text_input::Status::Disabled => {
            style.background = Background::Color(Color::TRANSPARENT);
            style.border.color = Color::TRANSPARENT;
        }
        text_input::Status::Hovered => {
            let (background, border) = field_look(theme, FieldState::Hover);
            style.background = background;
            style.border.color = border;
        }
        text_input::Status::Focused { .. } => {
            let (background, border) = field_look(theme, FieldState::Focus);
            style.background = background;
            style.border.color = border;
        }
    }
    style
}

/// The default look (auth fields, like the body and script editors).
fn classic_input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

/// The URL field: a little more present than the rest, and brighter under the mouse.
fn url_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    let p = theme.extended_palette();
    let (background, border) = match status {
        text_input::Status::Active | text_input::Status::Disabled => (
            p.background.weak.color.into(),
            p.background.strong.color.scale_alpha(0.85),
        ),
        text_input::Status::Hovered => (
            p.background.weak.color.into(),
            p.background.strong.color,
        ),
        text_input::Status::Focused { .. } => field_look(theme, FieldState::Focus),
    };
    style.background = background;
    style.border.color = border;
    style.border.radius = RADIUS_MD.into();
    style
}

fn editor_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let mut style = text_editor::default(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

fn classic_pick_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut style = pick_list::default(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

fn pick_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut style = pick_list::default(theme, status);
    let state = match status {
        pick_list::Status::Active => FieldState::Rest,
        pick_list::Status::Hovered => FieldState::Hover,
        pick_list::Status::Opened { .. } => FieldState::Focus,
    };
    let (background, border) = field_look(theme, state);
    style.background = background;
    style.border.color = border;
    style.border.radius = RADIUS_MD.into();
    style
}

fn checkbox_style(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let mut style = checkbox::primary(theme, status);
    style.border.radius = 4.0.into();
    style
}

fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::primary(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::secondary(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::danger(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

// ───────────────────────────── container / button styles ─────────────────────────────

/// Surface of the main work area; the sidebar and the tab strip sit slightly apart from it.
fn main_bg(theme: &Theme) -> Color {
    let p = theme.extended_palette();
    if p.is_dark { p.background.weaker.color } else { p.background.base.color }
}

fn side_bg(theme: &Theme) -> Color {
    let p = theme.extended_palette();
    if p.is_dark { p.background.base.color } else { p.background.weaker.color }
}

/// The hairline used between areas.
fn hairline(theme: &Theme) -> Color {
    theme.extended_palette().background.strong.color.scale_alpha(0.55)
}

/// Flat main surface (no frame): areas are separated by hairlines instead of boxes.
fn panel_style(theme: &Theme) -> container::Style {
    container::Style::default().background(main_bg(theme))
}

fn sidebar_style(theme: &Theme) -> container::Style {
    container::Style::default().background(side_bg(theme))
}

fn strip_style(theme: &Theme) -> container::Style {
    container::Style::default().background(side_bg(theme))
}

fn divider_style(theme: &Theme) -> container::Style {
    container::Style::default().background(hairline(theme))
}

fn row_style(selected: bool, hovered: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let p = theme.extended_palette();
        let background = if selected {
            Some(p.primary.base.color.scale_alpha(0.16))
        } else if hovered {
            Some(p.background.strong.color.scale_alpha(0.28))
        } else {
            None
        };
        container::Style {
            background: background.map(Into::into),
            border: Border {
                radius: RADIUS_MD.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}

/// The line shown above/below a row a node would be dropped next to.
fn drop_line_style(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.palette().primary.into()),
        border: Border {
            radius: 1.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The frame shown on a folder/collection a node would be dropped into.
fn drop_inside_style(theme: &Theme) -> container::Style {
    let primary = theme.palette().primary;
    container::Style {
        background: Some(primary.scale_alpha(0.16).into()),
        border: Border {
            color: primary,
            width: 1.5,
            radius: RADIUS_MD.into(),
        },
        ..container::Style::default()
    }
}

fn card_style(theme: &Theme) -> container::Style {
    let p = theme.extended_palette();
    container::Style {
        background: Some(if p.is_dark { p.background.weak.color } else { p.background.base.color }.into()),
        border: Border {
            color: p.background.strong.color.scale_alpha(0.7),
            width: 1.0,
            radius: RADIUS_LG.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.45 } else { 0.18 }),
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..container::Style::default()
    }
}

fn menu_item_style(danger: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = theme.extended_palette();
        let base_text = if danger {
            p.danger.base.color
        } else {
            theme.palette().text
        };
        match status {
            button::Status::Hovered | button::Status::Pressed => button::Style {
                background: Some(
                    if danger {
                        p.danger.base.color
                    } else {
                        p.primary.base.color
                    }
                    .into(),
                ),
                text_color: if danger {
                    p.danger.base.text
                } else {
                    p.primary.base.text
                },
                border: Border {
                    radius: RADIUS_SM.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            },
            button::Status::Disabled => button::Style {
                text_color: base_text.scale_alpha(0.35),
                ..button::Style::default()
            },
            button::Status::Active => button::Style {
                text_color: base_text,
                ..button::Style::default()
            },
        }
    }
}

fn pill_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = theme.extended_palette();
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if active {
            Some(p.background.strong.color)
        } else if hovered {
            Some(p.background.weak.color)
        } else {
            None
        };
        button::Style {
            background: background.map(Into::into),
            text_color: if active {
                theme.palette().text
            } else {
                theme.palette().text.scale_alpha(0.65)
            },
            border: Border {
                radius: RADIUS_SM.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

fn icon_button_style(theme: &Theme, status: button::Status) -> button::Style {
    let p = theme.extended_palette();
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then(|| p.background.strong.color.into()),
        text_color: theme
            .palette()
            .text
            .scale_alpha(if hovered { 1.0 } else { 0.6 }),
        border: Border {
            radius: RADIUS_SM.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

fn tab_style(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let background = if active { Some(main_bg(theme).into()) } else { None };
        container::Style {
            background,
            ..container::Style::default()
        }
    }
}

/// A 2 px line under a tab: coloured when it is the active one.
fn underline_style(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        container::Style::default().background(if active {
            theme.palette().primary
        } else {
            Color::TRANSPARENT
        })
    }
}

/// A text tab with an underline, used for the request and response sections.
fn underline_tab<'a>(label: String, active: bool, on_press: Message) -> Element<'a, Message> {
    let b = button(text(label).size(13))
        .padding(Padding::from([7, 12]).bottom(9.0))
        .style(move |theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: None,
                text_color: theme.palette().text.scale_alpha(if active {
                    1.0
                } else if hovered {
                    0.85
                } else {
                    0.55
                }),
                ..button::Style::default()
            }
        })
        .on_press(on_press);
    // The line is laid over the bottom edge of the button, so it is exactly as wide as the label.
    stack![
        b,
        column![
            space().height(Fill),
            container(space()).width(Fill).height(2).style(underline_style(active)),
        ]
    ]
    .into()
}

// ───────────────────────────── small builders ─────────────────────────────

/// Key bindings for a code editor: Tab indents and Shift+Tab takes the indentation back
/// (instead of moving the focus away); every other key behaves as usual.
fn tab_indents(
    indent: Edit,
    unindent: Edit,
) -> impl Fn(text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    move |key_press| {
        let is_tab = matches!(
            key_press.key.as_ref(),
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab)
        );
        let focused = matches!(key_press.status, text_editor::Status::Focused { .. });

        // Ctrl+Backspace / Ctrl+Delete remove a whole word (Alt on macOS).
        if focused && key_press.modifiers.jump() && !key_press.modifiers.shift() {
            use text_editor::{Binding, Motion};
            match key_press.key.as_ref() {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Backspace) => {
                    return Some(Binding::Sequence(vec![
                        Binding::Select(Motion::WordLeft),
                        Binding::Backspace,
                    ]));
                }
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Delete) => {
                    return Some(Binding::Sequence(vec![
                        Binding::Select(Motion::WordRight),
                        Binding::Delete,
                    ]));
                }
                _ => {}
            }
        }

        // Ctrl+Enter sends the request instead of adding a line.
        if focused
            && key_press.modifiers.command()
            && matches!(
                key_press.key.as_ref(),
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
            )
        {
            return Some(text_editor::Binding::Custom(Message::Send));
        }

        if is_tab && focused {
            let edit = if key_press.modifiers.shift() {
                unindent.clone()
            } else {
                indent.clone()
            };
            Some(text_editor::Binding::Custom(Message::Edit(edit)))
        } else {
            text_editor::Binding::from_key_press(key_press)
        }
    }
}

/// Bodies bigger than this are shown without colours (highlighting them would be slow).
const HIGHLIGHT_LIMIT: usize = 400_000;

/// Which syntax to colour a response with, from its content type or, failing that, its shape.
/// `plain`: the text in the editor has lines too long to colour (see `Runtime::response_plain`).
fn response_syntax(resp: &crate::http::Response, plain: bool) -> &'static str {
    if plain || resp.body_raw.len() > HIGHLIGHT_LIMIT {
        return "txt";
    }
    let kind = resp
        .header("content-type")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let start = resp.body_raw.trim_start();
    let lower_start: String = start.chars().take(15).collect::<String>().to_lowercase();

    if kind.contains("json") {
        "json"
    } else if kind.contains("html") {
        "html"
    } else if kind.contains("xml") {
        "xml"
    } else if start.starts_with('{') || start.starts_with('[') {
        "json"
    } else if lower_start.starts_with("<!doctype html") || lower_start.starts_with("<html") {
        "html"
    } else if start.starts_with('<') {
        "xml"
    } else {
        "txt"
    }
}

/// A "+" drawn from two bars, so it is exactly centred (a text glyph sits low).
fn plus_icon<'a>() -> Element<'a, Message> {
    let bar = |width: f32, height: f32| {
        container(space())
            .width(width)
            .height(height)
            .style(|_theme: &Theme| container::Style {
                background: Some(Color::WHITE.into()),
                border: Border {
                    radius: 1.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            })
    };
    stack![
        container(bar(10.0, 2.0)).center(Fill),
        container(bar(2.0, 10.0)).center(Fill),
    ]
    .width(12)
    .height(12)
    .into()
}

/// Which part of a little window-layout icon is filled.
#[derive(Clone, Copy)]
enum Pane {
    Left,
    Right,
    Bottom,
}

/// A small "window with one pane highlighted" icon, drawn with plain containers.
fn pane_icon<'a>(pane: Pane) -> Element<'a, Message> {
    let ink = |theme: &Theme| theme.palette().text.scale_alpha(0.8);

    let filled = |width: Length, height: Length| {
        container(space())
            .width(width)
            .height(height)
            .style(move |theme: &Theme| container::Style {
                background: Some(ink(theme).into()),
                border: Border {
                    radius: 1.5.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            })
    };

    let inner: Element<'a, Message> = match pane {
        Pane::Left => row![filled(Length::Fixed(5.0), Fill), space().width(Fill)]
            .spacing(2)
            .into(),
        Pane::Right => row![space().width(Fill), filled(Length::Fixed(5.0), Fill)]
            .spacing(2)
            .into(),
        Pane::Bottom => column![space().height(Fill), filled(Fill, Length::Fixed(4.0))]
            .spacing(2)
            .into(),
    };

    container(inner)
        .padding(2)
        .width(18)
        .height(14)
        .style(move |theme: &Theme| container::Style {
            border: Border {
                color: ink(theme),
                width: 1.5,
                radius: 4.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// Icon font (Lucide, subset): a few glyphs for the toolbar and settings buttons.
const ICONS: Font = Font::with_name("lucide");

mod ic {
    pub const DOWNLOAD: char = '\u{e0b2}';
    pub const UPLOAD: char = '\u{e19e}';
    pub const COPY: char = '\u{e09e}';
    pub const SETTINGS: char = '\u{e154}';
    pub const IMPORT: char = '\u{e334}';
    pub const FOLDER_OPEN: char = '\u{e247}';
    pub const PLUS: char = '\u{e13d}';
    pub const TRASH: char = '\u{e18e}';
    pub const TERMINAL: char = '\u{e181}';
    pub const BRACES: char = '\u{e36a}';
    pub const GLOBE: char = '\u{e0e8}';
    pub const COLLAPSE: char = '\u{e228}';
    pub const EXPAND: char = '\u{e211}';
    pub const SUN: char = '\u{e178}';
    pub const MOON: char = '\u{e11e}';
    pub const FOLDER: char = '\u{e0d7}';
    pub const LIBRARY: char = '\u{e100}';
    pub const CHEVRON_RIGHT: char = '\u{e06f}';
    pub const CHEVRON_DOWN: char = '\u{e06d}';
    pub const CLOSE: char = '\u{e1b2}';
    pub const EXTERNAL: char = '\u{e0b9}';
}

fn glyph<'a>(c: char, size: f32) -> iced::widget::Text<'a> {
    text(c.to_string()).font(ICONS).size(size)
}

/// A flat icon-only button with a tooltip.
fn tool_button<'a>(
    c: char,
    label: &'static str,
    on_press: Message,
    position: tooltip::Position,
) -> Element<'a, Message> {
    tooltip(
        button(container(glyph(c, 15.0)).center_x(16).center_y(16))
            .padding(Padding::from([5, 7]))
            .style(icon_button_style)
            .on_press(on_press),
        container(text(label).size(12))
            .padding(Padding::from([4, 8]))
            .style(card_style),
        position,
    )
    .gap(4)
    .into()
}

/// A button with an icon and a text label (used on the settings pages).
fn action_button<'a>(
    c: char,
    label: &'static str,
    on_press: Message,
    primary: bool,
) -> Element<'a, Message> {
    let b = button(row![glyph(c, 14.0), text(label).size(13)].spacing(8).align_y(iced::Center))
        .padding(Padding::from([7, 14]))
        .on_press(on_press);
    if primary {
        b.style(primary_button).into()
    } else {
        b.style(pill_style(false)).into()
    }
}

/// An icon button with a tooltip.
fn icon_button<'a>(pane: Pane, label: &'static str, on_press: Message) -> Element<'a, Message> {
    tooltip(
        button(pane_icon(pane))
            .padding(Padding::from([5, 7]))
            .style(icon_button_style)
            .on_press(on_press),
        container(text(label).size(12))
            .padding(Padding::from([4, 8]))
            .style(card_style),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

/// A draggable gap between two areas, with a hairline in the middle.
fn divider<'a>(which: Divider, vertical: bool) -> Element<'a, Message> {
    let tone = move |theme: &Theme| {
        container::Style::default().background(match which {
            Divider::Sidebar => side_bg(theme),
            _ => main_bg(theme),
        })
    };
    let line = |w: Length, h: Length| container(space()).width(w).height(h).style(divider_style);
    let (gap, cursor): (Element<'a, Message>, _) = if vertical {
        (
            container(line(Length::Fixed(1.0), Fill))
                .width(GRAB)
                .height(Fill)
                .center_x(GRAB)
                .style(tone)
                .into(),
            Interaction::ResizingHorizontally,
        )
    } else {
        (
            container(line(Fill, Length::Fixed(1.0)))
                .width(Fill)
                .height(GRAB)
                .center_y(GRAB)
                .style(tone)
                .into(),
            Interaction::ResizingVertically,
        )
    };
    mouse_area(gap)
        .on_press(Message::DragStart(which))
        .interaction(cursor)
        .into()
}

/// Width (or height) of the area where a divider can be grabbed.
const GRAB: f32 = 5.0;

/// Does the node's name (or, for a request, its URL) contain `query` (already lowercase)?
fn node_matches(node: &Node, query: &str) -> bool {
    node.name.to_lowercase().contains(query)
        || node
            .request()
            .is_some_and(|r| r.url.to_lowercase().contains(query))
}

fn has_match_inside(node: &Node, query: &str) -> bool {
    node.children
        .iter()
        .any(|c| node_matches(c, query) || has_match_inside(c, query))
}

fn centered<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).center(Fill).into()
}

fn labeled<'a>(
    label: &'static str,
    input: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![text(label).size(13).width(120).style(muted), input.into()]
        .spacing(8)
        .align_y(iced::Center)
        .into()
}

// ───────────────────────────── root view ─────────────────────────────

impl Oxide {
    pub fn view(&self) -> Element<'_, Message> {
        let body: Element<'_, Message> = if self.sidebar_visible {
            row![
                self.sidebar(),
                divider(Divider::Sidebar, true),
                self.main_area()
            ]
            .into()
        } else {
            row![
                self.collapsed_sidebar(),
                container(space())
                    .width(1)
                    .height(Fill)
                    .style(divider_style),
                self.main_area()
            ]
            .into()
        };
        let body = container(body).width(Fill).height(Fill).style(panel_style);
        let body = column![
            body,
            container(space()).width(Fill).height(1).style(divider_style),
            self.status_bar()
        ];

        let mut layers = stack![body];
        if let Some(menu) = &self.menu {
            layers = layers.push(self.menu_overlay(menu));
        }
        if let Some(scope) = self.vars_dialog {
            if let Some(dialog) = self.variables_dialog(scope) {
                layers = layers.push(dialog);
            }
        }
        if let Some(tab) = self.settings_tab {
            layers = layers.push(self.settings_dialog(tab));
        }
        if let Some(palette) = &self.palette {
            layers = layers.push(self.palette_overlay(palette));
        }
        if let Some(ids) = &self.confirm_delete {
            if let Some(dialog) = self.delete_dialog(ids) {
                layers = layers.push(dialog);
            }
        }
        if let Some(ghost) = self.drag_ghost() {
            layers = layers.push(ghost);
        }
        layers.into()
    }

    // ───────────────────────── status bar ─────────────────────────

    /// The bottom strip: the latest message on the left, the version on the right.
    fn status_bar(&self) -> Element<'_, Message> {
        let red = color!(0xe5534b);
        let green = color!(0x4caf7d);
        // A failed save matters more than any other message, so it wins the slot.
        let message = match (&self.save_error, &self.notice) {
            (Some(error), _) => Some((format!("Could not save: {error}"), red, false)),
            (None, Some(notice)) => Some((
                notice.text.clone(),
                if notice.error { red } else { green },
                true,
            )),
            (None, None) => None,
        };

        let left: Element<'_, Message> = match message {
            Some((full, tint, dismissable)) => {
                // Multi-line messages (an import report) show on one line; the
                // tooltip has the whole text.
                let line = full.lines().collect::<Vec<_>>().join("  ·  ");
                let label = text(line)
                    .size(12)
                    .color(tint)
                    .wrapping(text::Wrapping::None);
                let label = tooltip(
                    container(label).clip(true),
                    container(text(full).size(12))
                        .padding(Padding::from([4, 8]))
                        .max_width(520)
                        .style(card_style),
                    tooltip::Position::Top,
                )
                .gap(4);
                let mut line = row![label].spacing(6).align_y(iced::Center);
                if dismissable {
                    line = line.push(
                        button(glyph(ic::CLOSE, 11.0))
                            .padding(Padding::from([0, 4]))
                            .style(icon_button_style)
                            .on_press(Message::DismissNotice),
                    );
                }
                container(line).width(Fill).clip(true).into()
            }
            None => space().width(Fill).into(),
        };

        let update: Option<Element<'_, Message>> = match &self.update {
            UpdateState::None => None,
            UpdateState::Available(release) => {
                let label = text(format!("Update to v{}", release.version))
                    .size(11)
                    .color(green)
                    .font(SEMIBOLD);
                Some(match release.download {
                    Some(_) => button(label)
                        .padding(Padding::from([1, 6]))
                        .style(icon_button_style)
                        .on_press(Message::InstallUpdate)
                        .into(),
                    // Nothing to install from here (development build or no file for this system).
                    None => tooltip(
                        text(format!("v{} available", release.version)).size(11).color(green),
                        container(text("Download it from the GitHub releases page.").size(12))
                            .padding(Padding::from([4, 8]))
                            .style(card_style),
                        tooltip::Position::Top,
                    )
                    .gap(4)
                    .into(),
                })
            }
            UpdateState::Installing(version) => {
                Some(text(format!("Downloading v{version}…")).size(11).style(muted).into())
            }
            UpdateState::Installed(version) => Some(
                button(
                    text(format!("Restart to use v{version}"))
                        .size(11)
                        .color(green)
                        .font(SEMIBOLD),
                )
                .padding(Padding::from([1, 6]))
                .style(icon_button_style)
                .on_press(Message::RestartForUpdate)
                .into(),
            ),
        };

        container(
            row![
                left,
                row(update),
                text(concat!("v", env!("CARGO_PKG_VERSION")))
                    .size(11)
                    .style(muted),
            ]
            .spacing(12)
            .align_y(iced::Center),
        )
        .width(Fill)
        .height(24)
        .padding(Padding::from([0, 12]))
        .align_y(iced::alignment::Vertical::Center)
        .style(strip_style)
        .into()
    }

    // ───────────────────────── sidebar ─────────────────────────

    fn sidebar(&self) -> Element<'_, Message> {
        let header = row![
            text("Collections").size(13).font(SEMIBOLD),
            space().width(Fill),
            tool_button(ic::IMPORT, "Import files", Message::MenuAction(MenuAction::ImportCollection), tooltip::Position::Bottom),
            tool_button(ic::FOLDER_OPEN, "Import folder", Message::MenuAction(MenuAction::ImportFolder), tooltip::Position::Bottom),
            button(container(plus_icon()).center(Fill))
                .width(28)
                .height(26)
                .padding(0)
                .style(primary_button)
                .on_press(Message::NewCollection),
            icon_button(Pane::Left, "Hide sidebar (Ctrl+B)", Message::ToggleSidebar),
        ]
        .spacing(6)
        .align_y(iced::Center)
        .padding(Padding::from([12, 12]).bottom(8.0));

        let query = self.search.trim().to_lowercase();
        let search_box = {
            let input = text_input("Search requests…", &self.search)
                .style(input_style)
                .id(SEARCH_ID)
                .on_input(Message::SearchChanged)
                .size(13)
                .padding(Padding::from([6, 10]));
            let mut line = row![input].spacing(4).align_y(iced::Center);
            if !self.search.is_empty() {
                line = line.push(
                    button(glyph(ic::CLOSE, 13.0))
                        .padding(Padding::from([0, 6]))
                        .style(icon_button_style)
                        .on_press(Message::SearchChanged(String::new())),
                );
            }
            container(line).padding(Padding::from([0, 10]).bottom(8.0))
        };

        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if query.is_empty() {
            self.push_rows(&mut items, &self.tree.roots, 0);
        } else {
            self.push_matches(&mut items, &self.tree.roots, 0, &query, false);
        }
        let searching_without_results = !query.is_empty() && items.is_empty();
        let rows = Column::with_children(items)
            .spacing(1)
            .padding(Padding::from([0, 6]));

        let list: Element<'_, Message> = if searching_without_results {
            centered(text("No matching requests.").size(13).style(muted))
        } else if self.tree.roots.is_empty() {
            centered(
                column![
                    text("No collections yet").size(14).font(SEMIBOLD),
                    text("Create one, or import from Postman or Apidog.")
                        .size(12)
                        .align_x(iced::Center)
                        .style(muted),
                    space().height(4),
                    button(text("New Collection").size(13).center())
                        .padding(Padding::from([7, 16]))
                        .style(primary_button)
                        .on_press(Message::NewCollection),
                ]
                .spacing(6)
                .align_x(iced::Center),
            )
        } else {
            scrollable(rows).height(Fill).into()
        };

        let mut sidebar = column![
            header,
            search_box,
            mouse_area(list).on_right_press(Message::SidebarContext)
        ];
        sidebar = sidebar.push(
            container(
                container(space())
                    .width(Fill)
                    .height(1)
                    .style(divider_style),
            )
            .padding(Padding::from([0, 12])),
        );
        sidebar = sidebar.push(self.theme_bar());

        let width = self.sidebar_width.clamp(
            MIN_SIDEBAR,
            (self.window_size.width - 320.0).clamp(MIN_SIDEBAR, MAX_SIDEBAR),
        );
        container(sidebar)
            .width(width)
            .height(Fill)
            .style(sidebar_style)
            .into()
    }

    /// Light/dark switch: a sun while the theme is dark, a moon while it is light.
    /// Drawn in the text colour only, so it follows the theme.
    fn theme_toggle(&self) -> Element<'_, Message> {
        let dark = self.theme().extended_palette().is_dark;
        let label = if dark {
            "Switch to a light theme"
        } else {
            "Switch to a dark theme"
        };
        // Shows what you get by clicking: the sun in dark mode, the moon in light mode.
        let icon = glyph(if dark { ic::SUN } else { ic::MOON }, 16.0);

        tooltip(
            button(container(icon).center_x(18).center_y(18))
                .padding(Padding::from([4, 6]))
                .style(icon_button_style)
                .on_press(Message::ToggleTheme),
            container(text(label).size(12))
                .padding(Padding::from([4, 8]))
                .style(card_style),
            tooltip::Position::Top,
        )
        .gap(4)
        .into()
    }

    /// Global variables, settings and the light/dark switch at the bottom of the sidebar.
    fn theme_bar(&self) -> Element<'_, Message> {
        container(
            row![
                tool_button(ic::GLOBE, "Global variables", Message::OpenVariables(VarScope::Global), tooltip::Position::Top),
                tool_button(ic::SETTINGS, "Settings (Ctrl+,)", Message::OpenSettings(SettingsTab::Appearance), tooltip::Position::Top),
                space().width(Fill),
                self.theme_toggle(),
            ]
            .spacing(6)
            .align_y(iced::Center),
        )
        .padding(Padding::from([8, 10]))
        .width(Fill)
        .into()
    }

    /// The thin strip left when the sidebar is hidden, with a button to bring it back.
    fn collapsed_sidebar(&self) -> Element<'_, Message> {
        container(
            column![
                icon_button(Pane::Left, "Show sidebar (Ctrl+B)", Message::ToggleSidebar,),
                space().height(Fill),
                self.theme_toggle(),
            ]
            .align_x(iced::Center),
        )
        .padding(Padding::from([10, 4]))
        .width(34)
        .height(Fill)
        .style(sidebar_style)
        .into()
    }

    /// The rows left by the search: matching nodes plus the folders/collections leading to them.
    /// A container whose own name matches is shown with everything inside it.
    fn push_matches<'a>(
        &'a self,
        out: &mut Vec<Element<'a, Message>>,
        nodes: &'a [Node],
        depth: usize,
        query: &str,
        parent_matched: bool,
    ) {
        for node in nodes {
            let own = node_matches(node, query);
            if !(parent_matched || own || has_match_inside(node, query)) {
                continue;
            }
            out.push(self.node_row(node, depth));
            if node.is_container() {
                self.push_matches(out, &node.children, depth + 1, query, parent_matched || own);
            }
        }
    }

    fn push_rows<'a>(
        &'a self,
        out: &mut Vec<Element<'a, Message>>,
        nodes: &'a [Node],
        depth: usize,
    ) {
        for node in nodes {
            out.push(self.node_row(node, depth));
            if node.is_container() && node.expanded {
                self.push_rows(out, &node.children, depth + 1);
            }
        }
    }

    fn node_row<'a>(&'a self, node: &'a Node, depth: usize) -> Element<'a, Message> {
        let id = node.id;
        let selected = self.is_selected(id);
        let hovered = self.hovered == Some(id);
        let dragging = self.node_drag.as_ref().filter(|d| d.active);
        let being_dragged = dragging.is_some_and(|d| d.ids.contains(&id));
        let drop_zone = dragging
            .and_then(|d| d.target)
            .filter(|(target, _)| *target == id)
            .map(|(_, zone)| zone);

        let lead: Element<'a, Message> = match &node.kind {
            Kind::Request(req) => {
                let tint = method_color(req.method);
                container(
                    text(req.method.short())
                        .size(9)
                        .font(BOLD)
                        .color(tint)
                        .width(Fill)
                        .align_x(iced::Center),
                )
                .width(38)
                .padding(Padding::from([2, 0]))
                .style(move |_theme: &Theme| container::Style {
                    background: Some(tint.scale_alpha(0.14).into()),
                    border: Border {
                        radius: 5.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into()
            }
            kind => {
                let chevron = glyph(
                    if node.expanded { ic::CHEVRON_DOWN } else { ic::CHEVRON_RIGHT },
                    13.0,
                )
                .width(14)
                .style(muted);
                let icon = match kind {
                    Kind::Collection => glyph(ic::LIBRARY, 14.0).style(accent_text),
                    _ => glyph(
                        if node.expanded { ic::FOLDER_OPEN } else { ic::FOLDER },
                        14.0,
                    )
                    .style(muted),
                };
                row![chevron, icon.width(16)].spacing(4).align_y(iced::Center).into()
            }
        };

        let label: Element<'a, Message> = match self.renaming.as_ref().filter(|r| r.id == id) {
            Some(r) => text_input("Name", &r.text)
                .style(input_style)
                .id(RENAME_ID)
                .size(13)
                .padding(2)
                .on_input(Message::RenameChanged)
                .on_submit(Message::RenameSubmit)
                .into(),
            None => {
                let font = if matches!(node.kind, Kind::Collection) {
                    SEMIBOLD
                } else {
                    Font::DEFAULT
                };
                text(&node.name)
                    .size(13)
                    .font(font)
                    .width(Fill)
                    .wrapping(text::Wrapping::None)
                    .into()
            }
        };

        let dirty: Element<'a, Message> = if self.is_dirty(id) {
            text("●").size(9).color(color!(0xe0652f)).into()
        } else {
            space().into()
        };

        // Containers show how many requests they hold.
        let count: Element<'a, Message> = if node.is_container() {
            text(node.request_ids().len().to_string())
                .size(11)
                .style(muted)
                .into()
        } else {
            space().into()
        };

        let content = row![
            space().width(depth as f32 * 16.0),
            lead,
            label,
            count,
            dirty
        ]
        .spacing(8)
        .align_y(iced::Center)
        .padding(Padding::from([6, 10]));

        let body = container(content)
            .width(Fill)
            .height(ROW_HEIGHT)
            .align_y(iced::alignment::Vertical::Center)
            .clip(true)
            .style(row_style(selected, hovered));

        // While dragging, the row under the mouse shows where the node would land.
        let shown: Element<'a, Message> = match drop_zone {
            Some(DropZone::Inside) => stack![
                body,
                container(space())
                    .width(Fill)
                    .height(Fill)
                    .style(drop_inside_style)
            ]
            .into(),
            Some(zone) => {
                let line = container(space().height(2))
                    .width(Fill)
                    .style(drop_line_style);
                let at = if zone == DropZone::Before {
                    iced::alignment::Vertical::Top
                } else {
                    iced::alignment::Vertical::Bottom
                };
                stack![
                    body,
                    container(line).width(Fill).height(Fill).align_y(at)
                ]
                .into()
            }
            None if being_dragged => container(body).style(|_: &Theme| container::Style {
                text_color: None,
                ..container::Style::default()
            })
            .into(),
            None => body.into(),
        };

        let mut area = mouse_area(shown)
            .on_press(Message::SelectNode(id))
            .on_double_click(Message::OpenPinned(id))
            .on_right_press(Message::NodeContext(id))
            .on_enter(Message::HoverNode(Some(id)))
            .on_exit(Message::HoverNode(None));
        if dragging.is_some() {
            area = area
                .on_move(move |p| Message::NodeDragOver(id, p.y))
                .interaction(Interaction::Grabbing);
        }
        area.into()
    }

    /// A small label that follows the mouse while a node is dragged.
    fn drag_ghost(&self) -> Option<Element<'_, Message>> {
        let drag = self.node_drag.as_ref().filter(|d| d.active)?;
        let node = self.tree.get(drag.id)?;
        let label = match &node.kind {
            _ if drag.ids.len() > 1 => format!("{} items", drag.ids.len()),
            Kind::Request(req) => format!("{}  {}", req.method.short(), node.name),
            _ => node.name.clone(),
        };
        let x = (self.cursor.x + 14.0).min(self.window_size.width - 200.0).max(0.0);
        let y = (self.cursor.y + 10.0).min(self.window_size.height - 40.0).max(0.0);
        Some(
            container(
                container(text(label).size(12).wrapping(text::Wrapping::None))
                    .padding(Padding::from([5, 10]))
                    .max_width(220)
                    .style(card_style),
            )
            .padding(Padding {
                top: y,
                left: x,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Fill)
            .height(Fill)
            .into(),
        )
    }

    // ───────────────────────── context menu ─────────────────────────

    fn menu_overlay(&self, menu: &ContextMenu) -> Element<'_, Message> {
        enum Entry {
            Item(&'static str, Option<&'static str>, MenuAction, bool, bool),
            Separator,
        }
        use Entry::*;

        let entries: Vec<Entry> = match menu.target {
            MenuTarget::Node(_) => vec![
                Item(
                    "New Request",
                    Some("Ctrl+N"),
                    MenuAction::NewRequest,
                    true,
                    false,
                ),
                Item(
                    "New Folder",
                    Some("Ctrl+Shift+N"),
                    MenuAction::NewFolder,
                    true,
                    false,
                ),
                Separator,
                Item("Rename", Some("F2"), MenuAction::Rename, true, false),
                Item(
                    "Duplicate",
                    Some("Ctrl+D"),
                    MenuAction::Duplicate,
                    true,
                    false,
                ),
                Item(
                    "Copy as cURL",
                    None,
                    MenuAction::CopyCurl,
                    matches!(menu.target, MenuTarget::Node(id) if self.tree.request(id).is_some()),
                    false,
                ),
                Separator,
                Item(
                    "Import Collection…",
                    Some("Ctrl+O"),
                    MenuAction::ImportCollection,
                    true,
                    false,
                ),
                Item(
                    "Import Folder…",
                    None,
                    MenuAction::ImportFolder,
                    true,
                    false,
                ),
                Item(
                    "Export Collection…",
                    None,
                    MenuAction::ExportCollection,
                    true,
                    false,
                ),
                Item("Variables…", None, MenuAction::EditVariables, true, false),
                Item(
                    "Show in Folder",
                    None,
                    MenuAction::ShowInFolder,
                    true,
                    false,
                ),
                Separator,
                Item("Delete", Some("Del"), MenuAction::Delete, true, true),
            ],
            MenuTarget::Empty => vec![
                Item(
                    "New Collection",
                    None,
                    MenuAction::NewCollection,
                    true,
                    false,
                ),
                Item(
                    "Import Collection…",
                    Some("Ctrl+O"),
                    MenuAction::ImportCollection,
                    true,
                    false,
                ),
                Item(
                    "Import Folder…",
                    None,
                    MenuAction::ImportFolder,
                    true,
                    false,
                ),
                Item(
                    "Show in Folder",
                    None,
                    MenuAction::ShowInFolder,
                    true,
                    false,
                ),
            ],
            MenuTarget::Tab(_) => vec![
                Item("Close", Some("Ctrl+W"), MenuAction::CloseTab, true, false),
                Item(
                    "Close Others",
                    None,
                    MenuAction::CloseOthers,
                    self.tabs.len() > 1,
                    false,
                ),
                Item("Close All", None, MenuAction::CloseAll, true, false),
                Separator,
                Item("Copy as cURL", None, MenuAction::CopyCurl, true, false),
            ],
        };

        let width = 230.0_f32;
        let height: f32 = entries
            .iter()
            .map(|e| match e {
                Item(..) => 30.0,
                Separator => 9.0,
            })
            .sum::<f32>()
            + 12.0;

        let x = menu
            .position
            .x
            .min(self.window_size.width - width - 6.0)
            .max(0.0);
        let y = menu
            .position
            .y
            .min(self.window_size.height - height - 6.0)
            .max(0.0);

        let items = entries.into_iter().map(|entry| match entry {
            Item(label, shortcut, action, enabled, danger) => {
                let shortcut_text = shortcut.map(shortcut_label).unwrap_or_default();
                button(
                    row![
                        text(label).size(13).width(Fill),
                        text(shortcut_text).size(11).style(muted),
                    ]
                    .spacing(16)
                    .align_y(iced::Center),
                )
                .width(Fill)
                .padding(Padding::from([6, 10]))
                .style(menu_item_style(danger))
                .on_press_maybe(enabled.then_some(Message::MenuAction(action)))
                .into()
            }
            Separator => container(
                container(space())
                    .width(Fill)
                    .height(1)
                    .style(divider_style),
            )
            .padding(Padding::from([4, 6]))
            .into(),
        });

        let menu_box = opaque(
            container(Column::with_children(items).spacing(0))
                .padding(4)
                .width(width)
                .style(card_style),
        );

        let backdrop = opaque(
            mouse_area(space().width(Fill).height(Fill))
                .on_press(Message::CloseMenu)
                .on_right_press(Message::CloseMenu),
        );

        let positioned = column![space().height(y), row![space().width(x), menu_box]];

        stack![backdrop, positioned].into()
    }

    // ───────────────────────── delete confirmation ─────────────────────────

    fn delete_dialog(&self, ids: &[Id]) -> Option<Element<'_, Message>> {
        let plural = |n: usize| if n == 1 { "" } else { "s" };

        let (title, headline, detail) = if let [id] = ids {
            let node = self.tree.get(*id)?;
            let (what, detail) = match node.kind {
                Kind::Request(_) => ("request", String::from("This action cannot be undone.")),
                Kind::Folder | Kind::Collection => {
                    let count = node.request_ids().len();
                    let what = if matches!(node.kind, Kind::Folder) {
                        "folder"
                    } else {
                        "collection"
                    };
                    (
                        what,
                        format!(
                            "It contains {count} request{}. Everything inside will be deleted. This action cannot be undone.",
                            plural(count)
                        ),
                    )
                }
            };
            (
                format!("Delete {what}?"),
                format!("\"{}\" will be permanently deleted.", node.name),
                detail,
            )
        } else {
            let requests: usize = ids
                .iter()
                .filter_map(|id| self.tree.get(*id))
                .map(|n| n.request_ids().len())
                .sum();
            (
                format!("Delete {} items?", ids.len()),
                format!(
                    "The {} selected items will be permanently deleted.",
                    ids.len()
                ),
                format!(
                    "They contain {requests} request{} in total. This action cannot be undone.",
                    plural(requests)
                ),
            )
        };

        let card = container(
            column![
                text(title).size(17).font(BOLD),
                text(headline).size(13),
                text(detail).size(13).style(muted),
                space().height(6),
                row![
                    space().width(Fill),
                    button(text("Cancel").size(13).center())
                        .padding(Padding::from([7, 18]))
                        .style(secondary_button)
                        .on_press(Message::CancelDelete),
                    button(text("Delete").size(13).center().color(Color::WHITE))
                        .padding(Padding::from([7, 18]))
                        .style(danger_button)
                        .on_press(Message::ConfirmDelete),
                ]
                .spacing(8),
            ]
            .spacing(8),
        )
        .padding(20)
        .width(400)
        .style(card_style);

        let dim = opaque(
            mouse_area(container(space()).width(Fill).height(Fill).style(|_| {
                container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.55))
            }))
            .on_press(Message::CancelDelete)
            .on_right_press(Message::CancelDelete),
        );

        Some(stack![dim, container(opaque(card)).center(Fill)].into())
    }

    // ───────────────────────── main area ─────────────────────────

    fn main_area(&self) -> Element<'_, Message> {
        let Some(id) = self.active else {
            return self.empty_state();
        };
        let (Some(req), Some(rt)) = (self.tree.request(id), self.runtime.get(&id)) else {
            return self.empty_state();
        };

        let editor = container(
            column![
                self.url_bar(req, rt),
                column![
                    self.section_bar(req, rt),
                    container(space()).width(Fill).height(1).style(divider_style),
                ],
                container(self.section_content(req, rt))
                    .width(Fill)
                    .height(Length::FillPortion(1)),
            ]
            .spacing(12)
            .padding(Padding::from([14, 16])),
        )
        .width(Fill)
        .height(Fill)
        .style(panel_style);

        // The icon shows where the response will go when clicked.
        let (pane, label) = if self.response_right {
            (Pane::Bottom, "Dock response at the bottom")
        } else {
            (Pane::Right, "Dock response on the right")
        };
        let response = stack![
            container(self.response_panel(rt))
                .padding(Padding::from([12, 16]))
                .width(Fill)
                .height(Fill),
            container(icon_button(pane, label, Message::ToggleResponseLayout))
                .padding(Padding::from([8, 12]))
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Right),
        ];
        let response = |width: Length, height: Length| {
            container(response)
                .width(width)
                .height(height)
                .style(panel_style)
        };

        let content: Element<'_, Message> = if self.response_right {
            let sidebar = if self.sidebar_visible {
                self.sidebar_width
            } else {
                34.0
            };
            let width = self.response_width.clamp(
                MIN_RESPONSE_WIDTH,
                (self.window_size.width - sidebar - 320.0).max(MIN_RESPONSE_WIDTH),
            );
            row![
                editor,
                divider(Divider::Response, true),
                response(Length::Fixed(width), Fill),
            ]
            .height(Fill)
            .into()
        } else {
            let height = self.response_height.clamp(
                MIN_RESPONSE_HEIGHT,
                (self.window_size.height - 305.0).max(MIN_RESPONSE_HEIGHT),
            );
            column![
                editor,
                divider(Divider::Response, false),
                response(Fill, Length::Fixed(height)),
            ]
            .height(Fill)
            .into()
        };

        column![self.tab_bar(), content]
            .spacing(0)
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn empty_state(&self) -> Element<'_, Message> {
        let hint = |keys: &str, what: &'static str| -> Element<'_, Message> {
            row![
                text(shortcut_label(keys))
                    .size(13)
                    .width(130)
                    .font(SEMIBOLD),
                text(what).size(13).style(muted),
            ]
            .spacing(8)
            .width(260)
            .into()
        };

        container(centered(
            column![
                text("Oxide").size(48).font(BOLD).color(color!(0xe0652f)),
                text("Select a request on the left, or create one to get started.")
                    .size(14)
                    .style(muted),
                space().height(16),
                hint("Ctrl+N", "New request"),
                hint("Ctrl+O", "Import collection"),
                hint("Ctrl+K / F1", "Command palette"),
                hint("Ctrl+,", "Settings and shortcuts"),
            ]
            .spacing(6)
            .align_x(iced::Center),
        ))
        .width(Fill)
        .height(Fill)
        .style(panel_style)
        .into()
    }

    // ───────────────────────── tabs ─────────────────────────

    fn tab_bar(&self) -> Element<'_, Message> {
        let tabs = self.tabs.iter().filter_map(|tab| {
            let node = self.tree.get(tab.request_id)?;
            let req = node.request()?;
            let id = tab.request_id;
            let active = self.active == Some(id);

            let content = row![
                text(req.method.short())
                    .size(10)
                    .font(BOLD)
                    .color(method_color(req.method)),
                text(&node.name)
                    .size(13)
                    .width(Fill)
                    .font(if tab.pinned { Font::DEFAULT } else { ITALIC })
                    .wrapping(text::Wrapping::None),
                if self.is_dirty(id) {
                    Element::from(text("●").size(9).color(color!(0xe0652f)))
                } else {
                    Element::from(space())
                },
                button(glyph(ic::CLOSE, 12.0))
                    .padding(Padding::from([3, 5]))
                    .style(icon_button_style)
                    .on_press(Message::CloseTab(id)),
            ]
            .spacing(8)
            .align_y(iced::Center)
            .padding(Padding::from([4, 10]));

            let tab_view = column![
                container(content)
                    .width(190)
                    .clip(true)
                    .style(tab_style(active)),
                container(space()).width(190).height(2).style(underline_style(active)),
            ];

            let dragging = self
                .tab_drag
                .as_ref()
                .is_some_and(|d| d.moved && d.id == id);
            let area = mouse_area(tab_view)
                .on_press(Message::TabPressed(id))
                .on_double_click(Message::PinTab(id))
                .on_middle_press(Message::CloseTab(id))
                .on_right_press(Message::TabContext(id));
            Some(if dragging {
                area.interaction(Interaction::Grabbing).into()
            } else {
                area.into()
            })
        });

        mouse_area(
            column![
                container(
                    scrollable(Row::with_children(tabs))
                        .id(TABS_ID)
                        .direction(scrollable::Direction::Horizontal(
                            scrollable::Scrollbar::new().width(3).scroller_width(3),
                        ))
                        .width(Fill),
                )
                .width(Fill)
                .style(strip_style),
                container(space()).width(Fill).height(1).style(divider_style),
            ],
        )
        .on_scroll(|delta| Message::ScrollSideways(TABS_ID, delta))
        .into()
    }

    // ───────────────────────── request editor ─────────────────────────

    fn url_bar<'a>(&'a self, req: &'a Request, rt: &'a Runtime) -> Element<'a, Message> {
        let sending = matches!(rt.state, ResponseState::Sending);

        // The dropdown is tinted with the method's colour, like in the sidebar.
        let tint = method_color(req.method);
        let methods = pick_list(Method::ALL, Some(req.method), |m| {
            Message::Edit(Edit::Method(m))
        })
        .width(112)
        .padding(Padding::from([9, 12]))
        .font(BOLD)
        .style(move |theme: &Theme, status| {
            let mut style = pick_style(theme, status);
            style.text_color = tint;
            style.handle_color = tint;
            style.background = Background::Color(Color::TRANSPARENT);
            style.border = Border {
                radius: RADIUS_MD.into(),
                ..Border::default()
            };
            style
        })
        .menu_style(|theme: &Theme| {
            let mut style = iced::overlay::menu::default(theme);
            style.border.radius = RADIUS_MD.into();
            style
        });

        let url = self.var_input_with(
            InputLook::Bare,
            "Enter URL",
            &req.url,
            15.0,
            9.0,
            |s| Message::Edit(Edit::Url(s)),
            Some(Message::Send),
        );

        let action = if sending {
            button(text("Cancel").center())
                .style(danger_button)
                .on_press(Message::Cancel)
        } else {
            button(text("Send").center().color(Color::WHITE).font(SEMIBOLD))
                .style(primary_button)
                .on_press(Message::Send)
        }
        .width(84)
        .padding(Padding::from([9, 8]));

        let field = container(
            row![
                methods,
                container(space()).width(1).height(20).style(divider_style),
                url,
            ]
            .spacing(4)
            .align_y(iced::Center),
        )
        .padding(2)
        .width(Fill)
        .style(|theme: &Theme| {
            let p = theme.extended_palette();
            container::Style {
                background: Some(p.background.weak.color.scale_alpha(0.5).into()),
                border: Border {
                    color: p.background.strong.color.scale_alpha(0.8),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            }
        });

        row![field, action]
            .spacing(8)
            .align_y(iced::Center)
            .into()
    }

    fn section_bar<'a>(&'a self, req: &'a Request, rt: &'a Runtime) -> Element<'a, Message> {
        let badge = |n: usize| {
            if n > 0 {
                format!(" ({n})")
            } else {
                String::new()
            }
        };

        let sections = [
            (
                Section::Params,
                format!("Query Params{}", badge(active_count(&req.params))),
            ),
            (
                Section::Body,
                format!(
                    "Body{}",
                    if req.body_kind == BodyKind::None {
                        ""
                    } else {
                        " •"
                    }
                ),
            ),
            (
                Section::Headers,
                format!("Headers{}", badge(active_count(&req.headers))),
            ),
            (
                Section::Cookies,
                format!("Cookies{}", badge(active_count(&req.cookies))),
            ),
            (
                Section::Auth,
                format!(
                    "Auth{}",
                    if req.auth_kind == AuthKind::None {
                        ""
                    } else {
                        " •"
                    }
                ),
            ),
            (
                Section::Script,
                format!(
                    "Script{}",
                    if req.script.trim().is_empty() {
                        ""
                    } else {
                        " •"
                    }
                ),
            ),
        ];

        let mut bar = Row::with_children(sections.into_iter().map(|(section, label)| {
            underline_tab(label, rt.section == section, Message::SectionChanged(section))
        }))
        .spacing(2)
        .align_y(iced::alignment::Vertical::Bottom);

        // Shortcut to the variables of this request's collection.
        if let Some(root) = self
            .active
            .map(|id| self.tree.ancestors(id).last().copied().unwrap_or(id))
        {
            bar = bar
                .push(space().width(Fill))
                .push(
                    tool_button(ic::TERMINAL, "Copy as cURL", Message::CopyCurl, tooltip::Position::Bottom),
                )
                .push(
                    tool_button(ic::BRACES, "Collection variables", Message::OpenVariables(VarScope::Collection(root)), tooltip::Position::Bottom),
                );
        }
        bar.into()
    }

    fn section_content<'a>(&'a self, req: &'a Request, rt: &'a Runtime) -> Element<'a, Message> {
        match rt.section {
            Section::Params => kv_table(Some(self), KvList::Params, &req.params, "Key", "Value"),
            Section::Headers => kv_table(Some(self), KvList::Headers, &req.headers, "Header", "Value"),
            Section::Cookies => kv_table(Some(self), KvList::Cookies, &req.cookies, "Cookie name", "Value"),
            Section::Body => self.body_section(req, rt),
            Section::Auth => self.auth_section(req, rt),
            Section::Script => self.script_section(rt),
        }
    }

    fn body_section<'a>(&'a self, req: &'a Request, rt: &'a Runtime) -> Element<'a, Message> {
        let kinds = Row::with_children(BodyKind::ALL.iter().map(|&kind| {
            radio(kind.label(), kind, Some(req.body_kind), |k| {
                Message::Edit(Edit::BodyKind(k))
            })
            .size(14)
            .text_size(13)
            .spacing(6)
            .into()
        }))
        .spacing(18);

        let content: Element<'a, Message> = match req.body_kind {
            BodyKind::None => centered(
                text("This request does not have a body")
                    .size(13)
                    .style(muted),
            ),
            BodyKind::FormData => kv_table(Some(self), KvList::FormData, &req.form_data, "Key", "Value"),
            BodyKind::UrlEncoded => kv_table(Some(self), KvList::UrlEncoded, &req.url_encoded, "Key", "Value"),
            BodyKind::Binary => self.binary_body(req),
            BodyKind::Json | BodyKind::Xml | BodyKind::Text => {
                let placeholder = match req.body_kind {
                    BodyKind::Json => "{\n  \"hello\": \"world\"\n}",
                    BodyKind::Xml => "<root>\n  <hello>world</hello>\n</root>",
                    _ => "Plain text body",
                };
                let syntax = match req.body_kind {
                    BodyKind::Json => "json",
                    BodyKind::Xml => "xml",
                    _ => "txt",
                };
                text_editor(&rt.body_editor)
                    .highlight_with::<highlight::Highlighter>(
                        self.highlight_settings(syntax),
                        highlight::to_format,
                    )
                    .style(editor_style)
                    .placeholder(placeholder)
                    .on_action(|a| Message::Edit(Edit::BodyAction(a)))
                    .key_binding(tab_indents(Edit::BodyTab, Edit::BodyUntab))
                    .font(Font::MONOSPACE)
                    .size(13)
                    .padding(10)
                    .height(Fill)
                    .into()
            }
        };

        // In a narrow editor (response docked on the right) the options scroll sideways
        // instead of spilling over the response.
        // The vertical wheel scrolls them too (see `Message::ScrollSideways`).
        let kinds = mouse_area(
            scrollable(container(kinds).padding(Padding::from([0, 0]).bottom(8.0)))
                .id(BODY_KINDS_ID)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(4).scroller_width(4),
                ))
                .width(Fill),
        )
        .on_scroll(|delta| Message::ScrollSideways(BODY_KINDS_ID, delta));

        column![kinds, content].spacing(2).height(Fill).into()
    }

    /// The "binary" body: one file sent as it is.
    fn binary_body<'a>(&'a self, req: &'a Request) -> Element<'a, Message> {
        let path = req.body_file.trim();
        let info: Element<'a, Message> = if path.is_empty() {
            text("No file selected").size(13).style(muted).into()
        } else {
            let name = std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string());
            let detail = match std::fs::metadata(path) {
                Ok(meta) => format_size(meta.len() as usize),
                Err(_) => "file not found".to_string(),
            };
            let missing = std::fs::metadata(path).is_err();
            column![
                text(name).size(14).font(SEMIBOLD),
                text(path.to_string()).size(12).style(muted),
                if missing {
                    text(detail).size(12).color(color!(0xe5534b))
                } else {
                    text(detail).size(12).style(muted)
                },
            ]
            .spacing(3)
            .into()
        };

        let mut buttons = Row::new().spacing(8).push(
            button(text(if path.is_empty() { "Choose file…" } else { "Change file…" }).size(13))
                .padding(Padding::from([6, 14]))
                .style(primary_button)
                .on_press(Message::PickBodyFile),
        );
        if !path.is_empty() {
            buttons = buttons.push(
                tool_button(ic::TRASH, "Remove", Message::Edit(Edit::BodyFile(String::new())), tooltip::Position::Bottom),
            );
        }

        container(
            column![
                info,
                buttons,
                text("The file is sent as the raw request body (Content-Type: application/octet-stream unless you set a header).")
                    .size(12)
                    .style(muted),
            ]
            .spacing(12),
        )
        .padding(10)
        .width(Fill)
        .height(Fill)
        .into()
    }

    /// Approximate width of the request editor's content, in pixels.
    /// A one-line field that paints `{{variables}}` (orange when defined, red when not)
    /// and shows their values when hovered. The colouring is done by [`varpaint`].
    fn var_input<'a>(
        &'a self,
        placeholder: &str,
        value: &str,
        size: f32,
        padding: f32,
        on_input: impl Fn(String) -> Message + 'a,
        on_submit: Option<Message>,
    ) -> Element<'a, Message> {
        let look = if on_submit.is_some() {
            InputLook::Url
        } else {
            InputLook::Blend
        };
        self.var_input_with(look, placeholder, value, size, padding, on_input, on_submit)
    }

    /// Same as [`Self::var_input`] but with the default field look (auth tab).
    fn var_input_classic<'a>(
        &'a self,
        placeholder: &str,
        value: &str,
        size: f32,
        padding: f32,
        on_input: impl Fn(String) -> Message + 'a,
        on_submit: Option<Message>,
    ) -> Element<'a, Message> {
        self.var_input_with(InputLook::Classic, placeholder, value, size, padding, on_input, on_submit)
    }

    #[allow(clippy::too_many_arguments)]
    fn var_input_with<'a>(
        &'a self,
        look: InputLook,
        placeholder: &str,
        value: &str,
        size: f32,
        padding: f32,
        on_input: impl Fn(String) -> Message + 'a,
        on_submit: Option<Message>,
    ) -> Element<'a, Message> {
        let mut input = text_input(placeholder, value)
            .on_input(on_input)
            .size(size)
            .padding(padding);
        if let Some(message) = on_submit {
            input = input.on_submit(message);
        }

        let pieces = vars::pieces(value);
        let has_variables = pieces
            .iter()
            .any(|p| matches!(p, vars::Piece::Variable { .. }));
        let palette = self.theme().palette();
        let mut painted: Vec<varpaint::Piece> = Vec::new();
        let mut tips: Vec<Element<'a, Message>> = Vec::new();

        if let (true, Some(request)) = (has_variables, self.active) {
            let mut seen: Vec<&str> = Vec::new();
            // Where each piece starts, counted in graphemes like the input counts them.
            let mut at = 0;
            for piece in &pieces {
                match piece {
                    vars::Piece::Text(plain) => at += varpaint::grapheme_len(plain),
                    vars::Piece::Variable { raw, name } => {
                        let found = self.lookup_variable_in_scope(request, name);
                        let color = if found.is_some() {
                            palette.primary
                        } else {
                            palette.danger
                        };
                        let len = varpaint::grapheme_len(raw);
                        painted.push(varpaint::Piece {
                            range: at..at + len,
                            color,
                        });
                        at += len;

                        if !seen.contains(name) {
                            seen.push(name);
                            let line = match found {
                                Some((value, scope)) => {
                                    let shown: String = value.chars().take(120).collect();
                                    let more = if value.chars().count() > 120 { "…" } else { "" };
                                    text(format!("{{{{{name}}}}} = {shown}{more}   ({scope})"))
                                        .size(12)
                                }
                                None => text(format!("{{{{{name}}}}} is not defined"))
                                    .size(12)
                                    .color(palette.danger),
                            };
                            tips.push(line.into());
                        }
                    }
                }
            }
        }

        let input = input.style(move |theme: &Theme, status| {
            match look {
                InputLook::Url => url_style(theme, status),
                InputLook::Classic => classic_input_style(theme, status),
                InputLook::Blend => input_style(theme, status),
                InputLook::Bare => {
                    let mut style = text_input::default(theme, status);
                    style.background = Background::Color(Color::TRANSPARENT);
                    style.border.color = Color::TRANSPARENT;
                    style.border.width = 0.0;
                    style
                }
            }
        });

        let hint: Element<'a, Message> = if tips.is_empty() {
            space().into()
        } else {
            container(Column::with_children(tips).spacing(3))
                .padding(Padding::from([6, 10]))
                .style(card_style)
                .into()
        };
        let field = tooltip(
            // The input draws itself as usual and the `{{variables}}` are repainted on top,
            // following its sideways scroll (see `varpaint`). It is wrapped even with nothing
            // to colour, so the widget tree keeps its shape and the input keeps the keyboard
            // the moment a `{{variable}}` is closed.
            varpaint::paint(input, value, size, painted),
            hint,
            tooltip::Position::FollowCursor,
        )
        .gap(14)
        .delay(std::time::Duration::from_millis(250));

        // `{{na` typed at the end: offer the variables that start with "na".
        let mut items: Vec<suggest::Suggestion> = Vec::new();
        let mut partial_len = 0;
        if let (Some(partial), Some(request)) = (suggest::partial_at_end(value), self.active) {
            partial_len = partial.chars().count();
            let wanted = partial.to_lowercase();
            for name in self.defined_variables() {
                if name.to_lowercase().starts_with(&wanted) {
                    let hint = self
                        .lookup_variable(request, &name)
                        .map(|v| {
                            let short: String = v.chars().take(28).collect();
                            if v.chars().count() > 28 {
                                format!("{short}…")
                            } else {
                                short
                            }
                        })
                        .unwrap_or_default();
                    items.push(suggest::Suggestion { name, hint });
                }
            }
        }
        suggest::suggest(field, items, partial_len)
    }

    /// Highlighting of the body editor: JSON / XML colours plus `{{variables}}`.
    fn highlight_settings(&self, token: &str) -> highlight::Settings {
        let palette = self.theme().palette();
        highlight::Settings {
            syntax: iced::highlighter::Settings {
                theme: self.highlight_theme(),
                token: token.to_string(),
            },
            defined: self.defined_variables(),
            defined_color: palette.primary,
            undefined_color: palette.danger,
        }
    }

    /// Colours for the syntax highlighting of the body and response editors.
    fn highlight_theme(&self) -> iced::highlighter::Theme {
        if self.theme().extended_palette().is_dark {
            iced::highlighter::Theme::Base16Mocha
        } else {
            iced::highlighter::Theme::InspiredGitHub
        }
    }

    fn script_section<'a>(&'a self, rt: &'a Runtime) -> Element<'a, Message> {
        let mono = |line: &'static str| text(line).size(12).font(Font::MONOSPACE).style(muted);

        let explanation = container(
            column![
                text("Runs after every response. One assignment per line; the values become variables.")
                    .size(13),
                mono("token = body.data.access_token       (collection variable)"),
                mono("global.user = header.X-User-Id       (global variable)"),
                mono("auth = \"Bearer \" + body.token        (join text with +)"),
                mono("sources: body, body.a.b[0].c, header.Name, cookie.Name, status, time, \"text\", {{var}}"),
            ]
            .spacing(3),
        )
        .padding(Padding::from([8, 12]))
        .style(card_style);

        let badge = container(text("i").size(12).font(BOLD).center())
            .width(18)
            .height(18)
            .center_x(18)
            .center_y(18)
            .style(|theme: &Theme| {
                let palette = theme.extended_palette();
                container::Style {
                    text_color: Some(palette.background.base.text),
                    border: Border {
                        color: palette.background.strong.color,
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..container::Style::default()
                }
            });

        let help = row![
            tooltip(badge, explanation, tooltip::Position::Bottom)
                .gap(6)
                .delay(std::time::Duration::from_millis(150)),
            text("Script").size(13).style(muted),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let editor = text_editor(&rt.script_editor)
            .style(editor_style)
            .placeholder("token = body.access_token")
            .on_action(|a| Message::Edit(Edit::ScriptAction(a)))
            .key_binding(tab_indents(Edit::ScriptTab, Edit::ScriptUntab))
            .font(Font::MONOSPACE)
            .size(13)
            .padding(10)
            .height(Fill);

        let mut content = column![help, editor].spacing(8).height(Fill);
        if !rt.script_output.is_empty() {
            let lines = rt.script_output.iter().map(|(is_error, line)| {
                if *is_error {
                    text(format!("error: {line}"))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(color!(0xe5534b))
                        .into()
                } else {
                    text(format!("set {line}"))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(color!(0x4caf7d))
                        .into()
                }
            });
            content = content.push(Column::with_children(lines).spacing(2));
        }
        content.into()
    }

    /// The editor for global or collection variables.
    fn variables_dialog(&self, scope: VarScope) -> Option<Element<'_, Message>> {
        let rows = self.variables(scope)?;
        let (title, hint) = match scope {
            VarScope::Global => (
                "Global variables".to_string(),
                "Available in every collection. A collection variable with the same name wins.",
            ),
            VarScope::Collection(id) => (
                format!("Variables — {}", self.tree.get(id)?.name),
                "Only for the requests of this collection. They win over global variables with the same name.",
            ),
        };

        let card = container(
            column![
                text(title).size(17).font(BOLD),
                text(hint).size(13).style(muted),
                text("Use {{name}} in the URL, params, headers, cookies, body and auth. A request's Script tab can fill them from a response.")
                    .size(12)
                    .style(muted),
                container(kv_table(None, KvList::Vars, rows, "Variable", "Value")).height(300),
                row![
                    space().width(Fill),
                    button(text("Close").size(13).center())
                        .padding(Padding::from([7, 18]))
                        .style(primary_button)
                        .on_press(Message::CloseVariables),
                ],
            ]
            .spacing(10),
        )
        .padding(20)
        .width(580)
        .style(card_style);

        let dim = opaque(
            mouse_area(container(space()).width(Fill).height(Fill).style(|_| {
                container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.55))
            }))
            .on_press(Message::CloseVariables)
            .on_right_press(Message::CloseVariables),
        );

        Some(stack![dim, container(opaque(card)).center(Fill)].into())
    }

    /// Ctrl+K: type to find a command or jump to a request.
    fn palette_overlay<'a>(&'a self, palette: &'a Palette) -> Element<'a, Message> {
        let items = self.palette_items();
        let selected = palette.selected.min(items.len().saturating_sub(1));
        let start = (selected + 1).saturating_sub(PALETTE_ROWS);

        let input = text_input("Type a command or a request name…", &palette.query)
            .id(PALETTE_ID)
            .style(input_style)
            .on_input(Message::PaletteQuery)
            .on_submit(Message::PaletteRun)
            .size(14)
            .padding(Padding::from([9, 12]));

        let mut list = Column::new().spacing(1);
        for (index, item) in items.iter().enumerate().skip(start).take(PALETTE_ROWS) {
            let is_selected = index == selected;
            let right: Element<'_, Message> = match item.keys {
                Some(keys) => text(shortcut_label(keys)).size(11).style(muted).into(),
                None => text(item.detail.clone()).size(11).style(muted).into(),
            };
            let line = row![
                text(item.label.clone()).size(13).width(Fill),
                right,
            ]
            .spacing(16)
            .align_y(iced::Center);

            list = list.push(
                button(line)
                    .width(Fill)
                    .padding(Padding::from([6, 10]))
                    .style(move |theme: &Theme, status| {
                        let p = theme.extended_palette();
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: (is_selected || hovered)
                                .then(|| Background::Color(p.background.strong.color)),
                            text_color: p.background.base.text,
                            border: Border {
                                radius: RADIUS_SM.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }
                    })
                    .on_press(Message::PaletteRunAt(index)),
            );
        }
        if items.is_empty() {
            list = list.push(
                container(text("Nothing matches.").size(13).style(muted)).padding(Padding::from([8, 10])),
            );
        }

        let card = container(column![input, list].spacing(8))
            .padding(10)
            .width(560)
            .style(card_style);

        let dim = opaque(
            mouse_area(container(space()).width(Fill).height(Fill).style(|_| {
                container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.45))
            }))
            .on_press(Message::ClosePalette)
            .on_right_press(Message::ClosePalette),
        );

        stack![
            dim,
            container(opaque(card))
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .padding(Padding::default().top(70)),
        ]
        .into()
    }

    /// The settings window: pages on the left, the selected page on the right.
    fn settings_dialog(&self, tab: SettingsTab) -> Element<'_, Message> {
        let nav = Column::with_children(SettingsTab::ALL.iter().map(|t| {
            button(text(t.label()).size(13).width(Fill))
                .width(Fill)
                .padding(Padding::from([7, 12]))
                .style(pill_style(*t == tab))
                .on_press(Message::OpenSettings(*t))
                .into()
        }))
        .spacing(2)
        .width(170);

        let page: Element<'_, Message> = match tab {
            SettingsTab::Appearance => self.appearance_panel(),
            SettingsTab::Requests => self.requests_panel(),
            SettingsTab::Certificates => self.certs_panel(),
            SettingsTab::Data => self.data_panel(),
            SettingsTab::Shortcuts => shortcuts_panel(),
        };

        let height = (self.window_size.height - 80.0).clamp(380.0, 600.0);
        let card = container(
            column![
                row![
                    text("Settings").size(18).font(BOLD),
                    space().width(Fill),
                    button(text("Close").size(13).center())
                        .padding(Padding::from([6, 16]))
                        .style(primary_button)
                        .on_press(Message::CloseSettings),
                ]
                .align_y(iced::Center),
                row![
                    nav,
                    container(space()).width(1).height(Fill).style(divider_style),
                    scrollable(container(page).padding(Padding::from([0, 14]).right(18)))
                        .width(Fill)
                        .height(Fill),
                ]
                .spacing(14)
                .height(Fill),
            ]
            .spacing(14),
        )
        .padding(20)
        .width(Length::Fixed((self.window_size.width - 80.0).clamp(520.0, 860.0)))
        .height(Length::Fixed(height))
        .style(card_style);

        let dim = opaque(
            mouse_area(container(space()).width(Fill).height(Fill).style(|_| {
                container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.55))
            }))
            .on_press(Message::CloseSettings)
            .on_right_press(Message::CloseSettings),
        );

        stack![dim, container(opaque(card)).center(Fill)].into()
    }

    fn appearance_panel(&self) -> Element<'_, Message> {
        let choice = |label: &'static str, right: bool| {
            let active = self.response_right == right;
            let mut b = button(text(label).size(13))
                .padding(Padding::from([6, 12]))
                .style(pill_style(active));
            if !active {
                b = b.on_press(Message::ToggleResponseLayout);
            }
            b
        };

        column![
            text("Appearance").size(16).font(BOLD),
            labeled(
                "Theme",
                row![
                    pick_list(
                        theme::Choice::all(),
                        Some(theme::Choice(self.theme_index)),
                        Message::SetTheme
                    )
                    .width(240)
                    .padding(6)
                    .style(pick_style),
                    self.theme_toggle(),
                ]
                .spacing(10)
                .align_y(iced::Center),
            ),
            text("Each theme has a dark and a light version. The sun / moon button next to the theme (also in the sidebar) switches between them.")
                .size(12)
                .style(muted),
            space().height(6),
            labeled(
                "Response",
                row![choice("Below the request", false), choice("Beside the request", true)]
                    .spacing(6),
            ),
        ]
        .spacing(12)
        .into()
    }

    fn requests_panel(&self) -> Element<'_, Message> {
        column![
            text("Requests").size(16).font(BOLD),
            labeled(
                "Timeout (s)",
                text_input("120", &self.timeout_text)
                    .style(input_style)
                    .on_input(Message::SettingTimeout)
                    .size(13)
                    .padding(6)
                    .width(100),
            ),
            text("How long to wait for a response before giving up. Leave it empty or 0 for no limit.")
                .size(12)
                .style(muted),
            space().height(6),
            checkbox(self.settings.follow_redirects)
                .label("Follow redirects")
                .on_toggle(Message::SettingRedirects)
                .style(checkbox_style),
            text("When off, a 301 / 302 answer is shown as it is instead of being followed.")
                .size(12)
                .style(muted),
            space().height(6),
            checkbox(self.settings.verify_tls)
                .label("Verify TLS certificates")
                .on_toggle(Message::SettingVerifyTls)
                .style(checkbox_style),
            text("Turn this off only to reach a test server with a self-signed certificate. Anyone on the network could then impersonate the server.")
                .size(12)
                .style(muted),
        ]
        .spacing(8)
        .into()
    }

    /// Export everything to one file, or bring it back.
    fn data_panel(&self) -> Element<'_, Message> {
        let collections = self.tree.roots.len();
        let requests = self.tree.requests().len();
        let globals = self.globals.iter().filter(|g| !g.key.trim().is_empty()).count();
        let plural = |n: usize| if n == 1 { "" } else { "s" };

        column![
            text("Data & backup").size(16).font(BOLD),
            text(format!(
                "Right now: {collections} collection{}, {requests} request{} and {globals} global variable{}.",
                plural(collections),
                plural(requests),
                plural(globals),
            ))
            .size(13)
            .style(muted),
            column![
                text("Export").size(14).font(SEMIBOLD),
                text("Saves every collection (with its variables) and the global variables in a single file. Changes you have not saved with Ctrl+S are not included.")
                    .size(12)
                    .style(muted),
                action_button(ic::DOWNLOAD, "Export backup…", Message::ExportBackup, true),
            ]
            .spacing(6),
            column![
                text("Restore").size(14).font(SEMIBOLD),
                text("Adds the collections of a backup next to yours (nothing is deleted or overwritten) and sets its global variables. A global with the same name gets the value from the backup.")
                    .size(12)
                    .style(muted),
                action_button(ic::UPLOAD, "Restore backup…", Message::RestoreBackup, false),
            ]
            .spacing(6),
            column![
                text("Where your data lives").size(14).font(SEMIBOLD),
                text("Collections, variables, certificates and settings are files in the Oxide folder inside your Documents.")
                    .size(12)
                    .style(muted),
                action_button(ic::FOLDER_OPEN, "Show in folder", Message::MenuAction(MenuAction::ShowInFolder), false),
            ]
            .spacing(6),
            text("Certificates and OAuth 2.0 tokens are not part of a backup: they point to files on this computer and hold secrets.")
                .size(12)
                .style(muted),
        ]
        .spacing(14)
        .into()
    }

    /// Client certificates and private authorities, by host.
    fn certs_panel(&self) -> Element<'_, Message> {
        let green = color!(0x4caf7d);
        let red = color!(0xe5534b);

        let browse = |index: usize, file: CertFile| {
            tool_button(ic::FOLDER_OPEN, "Browse…", Message::CertBrowse(index, file), tooltip::Position::Bottom)
        };
        let path_row = |index: usize, label: &'static str, file: CertFile, value: &str, placeholder: &'static str| {
            labeled(
                label,
                row![
                    text_input(placeholder, value)
                        .style(input_style)
                        .on_input(move |s| Message::CertEdit(index, CertField::Path(file, s)))
                        .size(13)
                        .padding(6),
                    browse(index, file),
                ]
                .spacing(6)
                .align_y(iced::Center),
            )
        };

        let mut entries = Column::new().spacing(10);
        for (index, cert) in self.certs.iter().enumerate() {
            let mut form = Column::new().spacing(8);

            form = form.push(
                row![
                    checkbox(cert.enabled)
                        .on_toggle(move |on| Message::CertEdit(index, CertField::Enabled(on)))
                        .style(checkbox_style),
                    text_input("Host, e.g. api.example.com or *.example.com:8443", &cert.host)
                        .style(input_style)
                        .on_input(move |s| Message::CertEdit(index, CertField::Host(s)))
                        .size(13)
                        .padding(6),
                    tool_button(ic::TRASH, "Remove the file", Message::CertRemove(index), tooltip::Position::Bottom),
                ]
                .spacing(8)
                .align_y(iced::Center),
            );

            form = form.push(labeled(
                "Type",
                pick_list(CertKind::ALL, Some(cert.kind), move |k| {
                    Message::CertEdit(index, CertField::Kind(k))
                })
                .width(200)
                .padding(6)
                .style(pick_style),
            ));

            match cert.kind {
                CertKind::Pfx => {
                    form = form.push(path_row(
                        index,
                        "PFX file",
                        CertFile::Pfx,
                        &cert.pfx_path,
                        "Path to the .pfx or .p12 file",
                    ));
                    form = form.push(labeled(
                        "Passphrase",
                        text_input("Passphrase of the file", &cert.passphrase)
                            .style(input_style)
                            .on_input(move |s| Message::CertEdit(index, CertField::Passphrase(s)))
                            .secure(true)
                            .size(13)
                            .padding(6),
                    ));
                }
                CertKind::Pem => {
                    form = form.push(path_row(
                        index,
                        "Certificate",
                        CertFile::Cert,
                        &cert.cert_path,
                        "Path to the .crt / .pem file",
                    ));
                    form = form.push(path_row(
                        index,
                        "Private key",
                        CertFile::Key,
                        &cert.key_path,
                        "Path to the .key file (not password protected)",
                    ));
                }
            }
            form = form.push(path_row(
                index,
                "CA (optional)",
                CertFile::Ca,
                &cert.ca_path,
                "Extra authority to trust for this host",
            ));

            let status: Element<'_, Message> = match self.cert_status.get(index) {
                Some(Ok(())) => text("Ready: the files were read successfully.")
                    .size(12)
                    .color(green)
                    .into(),
                Some(Err(e)) => text(e.clone()).size(12).color(red).into(),
                None => space().into(),
            };
            form = form.push(status);

            entries = entries.push(
                container(form)
                    .padding(12)
                    .width(Fill)
                    .style(card_style),
            );
        }
        if self.certs.is_empty() {
            entries = entries.push(
                text("No certificates yet. Add one to authenticate with a client certificate (mutual TLS) or to trust a private certificate authority.")
                    .size(13)
                    .style(muted),
            );
        }

        column![
            text("Certificates").size(16).font(BOLD),
            text("Each entry applies to requests sent to its host. The first enabled entry that matches is used.")
                .size(13)
                .style(muted),
            entries,
            action_button(ic::PLUS, "Add certificate", Message::CertAdd, false),
        ]
        .spacing(10)
        .into()
    }

    fn auth_section<'a>(&'a self, req: &'a Request, rt: &'a Runtime) -> Element<'a, Message> {
        let kind = labeled(
            "Type",
            pick_list(AuthKind::ALL, Some(req.auth_kind), |k| {
                Message::Edit(Edit::AuthKind(k))
            })
            .width(200)
            .padding(6)
            .style(classic_pick_style),
        );

        let fields: Element<'a, Message> = match req.auth_kind {
            AuthKind::None => text("This request does not use any authorization.")
                .size(13)
                .style(muted)
                .into(),
            AuthKind::Bearer => labeled(
                "Token",
                self.var_input_classic(
                    "Token",
                    &req.bearer_token,
                    16.0,
                    6.0,
                    |s| Message::Edit(Edit::BearerToken(s)),
                    None,
                ),
            ),
            AuthKind::Basic => column![
                labeled(
                    "Username",
                    self.var_input_classic(
                        "Username",
                        &req.basic_user,
                        16.0,
                        6.0,
                        |s| Message::Edit(Edit::BasicUser(s)),
                        None,
                    ),
                ),
                labeled(
                    "Password",
                    text_input("Password", &req.basic_password)
                        .style(classic_input_style)
                        .on_input(|s| Message::Edit(Edit::BasicPassword(s)))
                        .secure(true)
                        .padding(6),
                ),
            ]
            .spacing(8)
            .into(),
            AuthKind::OAuth2 => self.oauth_fields(req, rt),
            AuthKind::ApiKey => column![
                labeled(
                    "Key",
                    self.var_input_classic(
                        "Key",
                        &req.api_key_name,
                        16.0,
                        6.0,
                        |s| Message::Edit(Edit::ApiKeyName(s)),
                        None,
                    ),
                ),
                labeled(
                    "Value",
                    self.var_input_classic(
                        "Value",
                        &req.api_key_value,
                        16.0,
                        6.0,
                        |s| Message::Edit(Edit::ApiKeyValue(s)),
                        None,
                    ),
                ),
                labeled(
                    "Add to",
                    pick_list(ApiKeyLocation::ALL, Some(req.api_key_in), |l| {
                        Message::Edit(Edit::ApiKeyIn(l))
                    })
                    .width(200)
                    .padding(6)
                    .style(classic_pick_style),
                ),
            ]
            .spacing(8)
            .into(),
        };

        scrollable(
            column![kind, fields]
                .spacing(14)
                .padding(Padding::from([4, 0]))
                .max_width(640),
        )
        .height(Fill)
        .into()
    }

    fn oauth_fields<'a>(&'a self, req: &'a Request, rt: &'a Runtime) -> Element<'a, Message> {
        let field = |label: &'static str, value: &'a str, edit: fn(String) -> Edit| {
            labeled(
                label,
                self.var_input_classic(label, value, 16.0, 6.0, move |s| Message::Edit(edit(s)), None),
            )
        };

        let mut form = Column::new().spacing(8).push(labeled(
            "Grant type",
            pick_list(OAuthGrant::ALL, Some(req.oauth_grant), |g| {
                Message::Edit(Edit::OAuthGrant(g))
            })
            .width(200)
            .padding(6)
            .style(classic_pick_style),
        ));
        form = form.push(field("Access Token URL", &req.oauth_token_url, Edit::OAuthTokenUrl));
        form = form.push(field("Client ID", &req.oauth_client_id, Edit::OAuthClientId));
        form = form.push(labeled(
            "Client Secret",
            text_input("Client Secret", &req.oauth_client_secret)
                .style(classic_input_style)
                .on_input(|s| Message::Edit(Edit::OAuthClientSecret(s)))
                .secure(true)
                .padding(6),
        ));
        if req.oauth_grant == OAuthGrant::Password {
            form = form.push(field("Username", &req.oauth_username, Edit::OAuthUsername));
            form = form.push(labeled(
                "Password",
                text_input("Password", &req.oauth_password)
                    .style(classic_input_style)
                    .on_input(|s| Message::Edit(Edit::OAuthPassword(s)))
                    .secure(true)
                    .padding(6),
            ));
        }
        form = form.push(field("Scope", &req.oauth_scope, Edit::OAuthScope));
        form = form.push(labeled(
            "Client auth",
            pick_list(OAuthClientAuth::ALL, Some(req.oauth_client_auth), |c| {
                Message::Edit(Edit::OAuthClientAuth(c))
            })
            .width(200)
            .padding(6)
            .style(classic_pick_style),
        ));

        // The token that is currently saved for this request.
        let token = self.active.and_then(|id| self.tokens.get(&id));
        let token_info: Element<'a, Message> = match token {
            Some(t) => {
                let shown: String = if t.access_token.chars().count() > 28 {
                    let head: String = t.access_token.chars().take(12).collect();
                    let tail: String = t.access_token.chars().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
                    format!("{head}…{tail}")
                } else {
                    t.access_token.clone()
                };
                let expiry = crate::oauth::describe_expiry(t);
                let refresh = if t.refresh_token.is_some() {
                    " · has refresh token (renewed automatically)"
                } else {
                    " · renewed by asking again"
                };
                let color = if t.is_expired() {
                    color!(0xe5534b)
                } else {
                    color!(0x4caf50)
                };
                column![
                    text(shown).size(13).font(Font::MONOSPACE),
                    text(format!("{expiry}{refresh}")).size(12).color(color),
                ]
                .spacing(3)
                .into()
            }
            None => text("No token yet. It is requested automatically when you send, or press the button.")
                .size(12)
                .style(muted)
                .into(),
        };

        let mut buttons = Row::new().spacing(8).push(
            button(text(if rt.oauth_busy { "Requesting…" } else { "Get new token" }).size(13))
                .padding(Padding::from([6, 14]))
                .style(primary_button)
                .on_press_maybe((!rt.oauth_busy).then_some(Message::OAuthFetch)),
        );
        if token.is_some() {
            buttons = buttons.push(
                button(text("Clear token").size(13))
                    .padding(Padding::from([6, 14]))
                    .style(secondary_button)
                    .on_press(Message::OAuthClear),
            );
        }

        let mut out = Column::new()
            .spacing(12)
            .push(form)
            .push(token_info)
            .push(buttons);
        if let Some((is_error, message)) = &rt.oauth_status {
            out = out.push(if *is_error {
                text(message).size(12).color(color!(0xe5534b))
            } else {
                text(message).size(12).style(muted)
            });
        }
        out.into()
    }

    // ───────────────────────── response ─────────────────────────

    fn response_panel<'a>(&'a self, rt: &'a Runtime) -> Element<'a, Message> {
        match &rt.state {
            ResponseState::Idle => centered(
                text("Enter the URL and click Send to get a response")
                    .size(13)
                    .style(muted),
            ),
            ResponseState::Sending => centered(text("Sending request…").size(14).style(muted)),
            ResponseState::Cancelled => centered(text("Request cancelled").size(14).style(muted)),
            ResponseState::Failed(error) => centered(
                column![
                    text("Could not send request")
                        .size(15)
                        .font(SEMIBOLD)
                        .color(color!(0xe5534b)),
                    text(error).size(13).style(muted),
                ]
                .spacing(6)
                .align_x(iced::Center),
            ),
            ResponseState::Done(resp) => self.response_done(rt, resp),
        }
    }

    fn response_done<'a>(
        &'a self,
        rt: &'a Runtime,
        resp: &'a crate::http::Response,
    ) -> Element<'a, Message> {
        let stat =
            |label: &'static str, value: String, color: Option<Color>| -> Element<'a, Message> {
                let value = text(value).size(13).font(SEMIBOLD);
                let value = match color {
                    Some(c) => value.color(c),
                    None => value,
                };
                row![text(label).size(13).style(muted), value]
                    .spacing(6)
                    .into()
            };

        let code = status_color(resp.status);
        let chip = container(
            text(format!("{} {}", resp.status, resp.status_text).trim().to_string())
                .size(12)
                .font(SEMIBOLD)
                .color(code),
        )
        .padding(Padding::from([3, 10]))
        .style(move |_theme: &Theme| container::Style {
            background: Some(code.scale_alpha(0.14).into()),
            border: Border {
                radius: 999.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
        let summary = row![
            text("Response").size(13).font(BOLD),
            chip,
            stat("Time", format_duration(resp.elapsed), None),
            stat("Size", format_size(resp.size), None),
        ]
        .spacing(18)
        .align_y(iced::Center);

        let tabs = [
            (ResponseTab::Body, "Body".to_string()),
            (
                ResponseTab::Headers,
                format!("Headers ({})", resp.headers.len()),
            ),
            (
                ResponseTab::Cookies,
                format!("Cookies ({})", resp.cookies.len()),
            ),
            (ResponseTab::Info, "Info".to_string()),
        ];
        let tab_row = Row::with_children(tabs.into_iter().map(|(tab, label)| {
            underline_tab(label, rt.response_tab == tab, Message::ResponseTabChanged(tab))
        }))
        .spacing(2)
        .align_y(iced::alignment::Vertical::Bottom);

        let tools: Element<'a, Message> = if rt.response_tab == ResponseTab::Body {
            let view_button = |label: &'static str, view: BodyView| {
                button(text(label).size(12))
                    .padding(Padding::from([3, 8]))
                    .style(pill_style(rt.body_view == view))
                    .on_press(Message::BodyViewChanged(view))
            };
            let mut tools = Row::new().spacing(4).align_y(iced::Center);
            if rt.body_view == BodyView::Tree && rt.json.is_some() {
                tools = tools
                    .push(
                        tool_button(ic::EXPAND, "Expand all", Message::JsonExpandAll, tooltip::Position::Bottom),
                    )
                    .push(
                        tool_button(ic::COLLAPSE, "Collapse all", Message::JsonCollapseAll, tooltip::Position::Bottom),
                    )
                    .push(space().width(8));
            }
            if rt.body_view == BodyView::Preview && rt.html.is_some() {
                tools = tools
                    .push(
                        tool_button(ic::EXTERNAL, "Open in your browser", Message::OpenInBrowser, tooltip::Position::Bottom),
                    )
                    .push(space().width(8));
            }
            tools = tools.push(view_button("Pretty", BodyView::Pretty));
            if rt.json.is_some() {
                tools = tools.push(view_button("Tree", BodyView::Tree));
            }
            if rt.html.is_some() || rt.preview.is_some() {
                tools = tools.push(view_button("Preview", BodyView::Preview));
            }
            tools = tools
                .push(view_button("Raw", BodyView::Raw))
                .push(
                    tool_button(ic::COPY, "Copy the response", Message::CopyBody, tooltip::Position::Bottom),
                )
                .push(
                    tool_button(ic::DOWNLOAD, "Save the response to a file", Message::SaveResponse, tooltip::Position::Bottom),
                );
            tools.into()
        } else {
            space().into()
        };

        let content: Element<'a, Message> = match rt.response_tab {
            ResponseTab::Body => {
                if resp.body_raw.is_empty() {
                    centered(text("This response has no body").size(13).style(muted))
                } else if rt.body_view == BodyView::Tree && rt.json.is_some() {
                    self.json_tree(rt)
                } else if rt.body_view == BodyView::Preview && rt.preview.is_some() {
                    let bar: Element<'a, Message> = match &rt.preview {
                        Some(Ok(preview)) => media_tools(preview),
                        _ => space().into(),
                    };
                    column![bar, self.media_preview(rt)].spacing(6).into()
                } else if rt.body_view == BodyView::Preview && rt.html.is_some() {
                    self.html_preview(rt)
                } else {
                    let editor = text_editor(&rt.response_editor)
                        .highlight(response_syntax(resp, rt.response_plain), self.highlight_theme())
                        .style(editor_style)
                        .on_action(Message::ResponseAction)
                        .font(Font::MONOSPACE)
                        .size(13)
                        .padding(10)
                        .height(Fill);
                    if rt.response_cut {
                        let total = resp.size.max(resp.body_raw.len());
                        let tree = if rt.json.is_some() { ", Save or the Tree view" } else { " or Save" };
                        let note = text(format!(
                            "Showing the first {} of {}. Copy{tree} gives all of it.",
                            format_size(rt.response_limit),
                            format_size(total),
                        ))
                        .size(12)
                        .style(muted)
                        .wrapping(text::Wrapping::None);
                        let mut bar = row![container(note).clip(true).width(Fill)]
                            .spacing(8)
                            .align_y(iced::Center);
                        // Laying out more text freezes the window for a moment, so only on request.
                        if rt.response_limit < RESPONSE_FULL_LIMIT {
                            let label = if total <= RESPONSE_FULL_LIMIT {
                                "Show all".to_string()
                            } else {
                                format!("Show first {}", format_size(RESPONSE_FULL_LIMIT))
                            };
                            bar = bar.push(
                                button(text(label).size(12).font(SEMIBOLD))
                                    .padding(Padding::from([2, 8]))
                                    .style(icon_button_style)
                                    .on_press(Message::ShowWholeResponse),
                            );
                        }
                        column![bar, editor].spacing(6).into()
                    } else {
                        editor.into()
                    }
                }
            }
            ResponseTab::Headers => {
                let rows = resp.headers.iter().map(|(k, v)| info_row(k, v));
                scrollable(
                    Column::with_children(rows)
                        .spacing(6)
                        .padding(Padding::from([4, 8])),
                )
                .width(Fill)
                .height(Fill)
                .into()
            }
            ResponseTab::Cookies => {
                if resp.cookies.is_empty() {
                    centered(
                        text("This response did not set any cookies")
                            .size(13)
                            .style(muted),
                    )
                } else {
                    let rows = resp.cookies.iter().map(|c| {
                        column![
                            row![
                                text(&c.name).size(13).font(SEMIBOLD),
                                text(&c.value).size(13),
                            ]
                            .spacing(10),
                            text(&c.attributes).size(12).style(muted),
                        ]
                        .spacing(2)
                        .into()
                    });
                    scrollable(
                        Column::with_children(rows)
                            .spacing(10)
                            .padding(Padding::from([4, 8])),
                    )
                    .width(Fill)
                    .height(Fill)
                    .into()
                }
            }
            ResponseTab::Info => {
                let mut rows: Vec<Element<'a, Message>> = vec![
                    info_row("Request URL", &resp.final_url),
                    info_row("HTTP Version", &resp.version),
                    info_row(
                        "Remote Address",
                        resp.remote_addr.as_deref().unwrap_or("unknown"),
                    ),
                    info_row("Body Size", &format_size(resp.size)),
                ];
                for name in ["content-type", "content-encoding", "server", "date"] {
                    if let Some(value) = resp.header(name) {
                        rows.push(info_row(name, value));
                    }
                }
                if resp.is_binary {
                    rows.push(info_row("Note", "Body is not valid UTF-8 text"));
                }
                scrollable(
                    Column::with_children(rows)
                        .spacing(6)
                        .padding(Padding::from([4, 8])),
                )
                .width(Fill)
                .height(Fill)
                .into()
            }
        };

        column![
            summary,
            column![
                row![tab_row, space().width(Fill), tools].align_y(iced::Center),
                container(space()).width(Fill).height(1).style(divider_style),
            ],
            content,
        ]
        .spacing(10)
        .into()
    }
}

/// Zoom / page controls and the open / save buttons of an image or PDF preview.
fn media_tools<'a>(preview: &'a crate::media::Preview) -> Element<'a, Message> {
    use crate::media::Preview;

    let small = |label: &'a str, message: Message| {
        button(text(label).size(12))
            .padding(Padding::from([3, 8]))
            .style(pill_style(false))
            .on_press(message)
    };
    let mut tools = Row::new().spacing(4).align_y(iced::Center);

    let percent = |zoom: f32| format!("{:.0}%", zoom * 100.0);
    match preview {
        Preview::Image { zoom, .. } => {
            tools = tools
                .push(small("Fit", Message::MediaFit))
                .push(small("−", Message::MediaZoom(false)))
                .push(
                    text(zoom.map(percent).unwrap_or_else(|| "auto".into()))
                        .size(12)
                        .width(Length::Fixed(40.0))
                        .center()
                        .style(muted),
                )
                .push(small("+", Message::MediaZoom(true)))
                .push(small("100%", Message::MediaActual));
        }
        Preview::Pdf(doc) => {
            let nav = |label: &'a str, message: Message, enabled: bool| {
                button(text(label).size(12))
                    .padding(Padding::from([3, 8]))
                    .style(pill_style(false))
                    .on_press_maybe(enabled.then_some(message))
            };
            tools = tools
                .push(nav("«", Message::PdfPage(PdfNav::First), doc.page > 0))
                .push(nav("‹", Message::PdfPage(PdfNav::Previous), doc.page > 0))
                .push(
                    text(format!("Page {} of {}", doc.page + 1, doc.pages))
                        .size(12)
                        .style(muted),
                )
                .push(nav("›", Message::PdfPage(PdfNav::Next), doc.page + 1 < doc.pages))
                .push(nav("»", Message::PdfPage(PdfNav::Last), doc.page + 1 < doc.pages))
                .push(space().width(6))
                .push(small("−", Message::MediaZoom(false)))
                .push(
                    text(percent(doc.zoom))
                        .size(12)
                        .width(Length::Fixed(40.0))
                        .center()
                        .style(muted),
                )
                .push(small("+", Message::MediaZoom(true)))
                .push(small("100%", Message::MediaActual));
        }
    }
    tools
        .push(space().width(6))
        .push(small("Open", Message::OpenMedia))
        .into()
}

impl Oxide {
    /// An image or a PDF page.
    fn media_preview<'a>(&'a self, rt: &'a Runtime) -> Element<'a, Message> {
        use crate::media::Preview;

        let both = || scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default(),
            horizontal: scrollable::Scrollbar::default(),
        };

        match &rt.preview {
            Some(Err(e)) => centered(text(e.clone()).size(13).color(color!(0xe5534b))),
            Some(Ok(Preview::Image { picture, zoom })) => match zoom {
                None => container(
                    iced::widget::image(picture.handle.clone())
                        .content_fit(iced::ContentFit::ScaleDown),
                )
                .padding(8)
                .center(Fill)
                .into(),
                Some(zoom) => scrollable(
                    container(
                        iced::widget::image(picture.handle.clone())
                            .width(Length::Fixed(picture.width as f32 * zoom))
                            .height(Length::Fixed(picture.height as f32 * zoom)),
                    )
                    .padding(8),
                )
                .direction(both())
                .width(Fill)
                .height(Fill)
                .into(),
            },
            Some(Ok(Preview::Pdf(doc))) => match &doc.handle {
                Some(handle) => scrollable(
                    container(
                        iced::widget::image(handle.clone())
                            .width(Length::Fixed(doc.size.0 as f32))
                            .height(Length::Fixed(doc.size.1 as f32)),
                    )
                    .padding(12),
                )
                .direction(both())
                .width(Fill)
                .height(Fill)
                .into(),
                None => centered(text("Could not draw this page.").size(13).style(muted)),
            },
            None => space().into(),
        }
    }

    /// The response as a collapsible JSON tree.
    fn json_tree<'a>(&'a self, rt: &'a Runtime) -> Element<'a, Message> {
        let Some(json) = &rt.json else {
            return space().into();
        };
        let palette = self.theme().palette();
        let string_color = palette.success;
        let number_color = palette.primary;
        let keyword_color = palette.danger;
        let (rows, truncated) = jsontree::rows(json, &rt.json_open);

        let mut list = Column::new().spacing(1);
        for node in rows {
            let is_container = matches!(node.leaf, jsontree::Leaf::Container { .. });
            let caret: Element<'a, Message> = if is_container {
                text(if node.open { "▾" } else { "▸" })
                    .size(12)
                    .width(14)
                    .style(muted)
                    .into()
            } else {
                space().width(14).into()
            };

            let mut line = Row::new()
                .spacing(0)
                .align_y(iced::Center)
                .push(space().width(node.depth as f32 * 18.0))
                .push(caret);

            match &node.key {
                jsontree::Key::Root => {}
                jsontree::Key::Name(name) => {
                    line = line
                        .push(text(format!("\"{name}\"")).size(13).font(Font::MONOSPACE))
                        .push(text(": ").size(13).font(Font::MONOSPACE).style(muted));
                }
                jsontree::Key::Index(index) => {
                    line = line
                        .push(text(format!("{index}")).size(13).font(Font::MONOSPACE).style(muted))
                        .push(text(": ").size(13).font(Font::MONOSPACE).style(muted));
                }
            }

            let value = |content: String, color: Option<Color>| {
                let t = text(content).size(13).font(Font::MONOSPACE);
                match color {
                    Some(c) => t.color(c),
                    None => t.style(muted),
                }
            };
            line = line.push(match &node.leaf {
                jsontree::Leaf::Container { array, len } => {
                    let (open, close) = if *array { ("[", "]") } else { ("{", "}") };
                    let noun = if *array { "item" } else { "key" };
                    let shape = if node.open {
                        open.to_string()
                    } else if *len == 0 {
                        format!("{open}{close}")
                    } else {
                        format!("{open}…{close}")
                    };
                    value(
                        format!("{shape}  {len} {noun}{}", if *len == 1 { "" } else { "s" }),
                        None,
                    )
                }
                jsontree::Leaf::Str(s) => value(format!("\"{s}\""), Some(string_color)),
                jsontree::Leaf::Number(n) => value(n.clone(), Some(number_color)),
                jsontree::Leaf::Bool(b) => value(b.to_string(), Some(keyword_color)),
                jsontree::Leaf::Null => value("null".into(), Some(keyword_color)),
            });

            if is_container {
                list = list.push(
                    mouse_area(line)
                        .interaction(Interaction::Pointer)
                        .on_press(Message::ToggleJsonNode(node.path.clone())),
                );
            } else {
                list = list.push(line);
            }
        }
        if truncated {
            list = list.push(
                text(format!(
                    "Showing the first {} rows. Collapse some nodes to see the rest.",
                    jsontree::ROW_LIMIT
                ))
                .size(12)
                .style(muted),
            );
        }

        container(scrollable(list.padding(Padding::from([4, 6]))).width(Fill).height(Fill))
            .padding(6)
            .width(Fill)
            .height(Fill)
            .style(|theme: &Theme| {
                let base = text_editor::default(theme, text_editor::Status::Active);
                container::Style {
                    background: Some(base.background),
                    border: Border {
                        radius: RADIUS_MD.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            })
            .into()
    }

    /// The response drawn as a simple page.
    fn html_preview<'a>(&'a self, rt: &'a Runtime) -> Element<'a, Message> {
        let Some(blocks) = &rt.html else {
            return space().into();
        };
        let palette = self.theme().palette();
        let link_color = palette.primary;
        let tint = Color {
            a: 0.14,
            ..palette.text
        };

        let rich = move |runs: &'a [htmlview::Run],
                         size: f32,
                         bold: bool|
              -> Element<'a, Message> {
            let spans: Vec<text::Span<'a, String, Font>> = runs
                .iter()
                .map(|run| {
                    let mut s = span(run.text.clone());
                    if run.code {
                        s = s.font(Font::MONOSPACE);
                    } else if run.bold || bold {
                        s = s.font(BOLD);
                    } else if run.italic {
                        s = s.font(ITALIC);
                    }
                    if run.code || run.mark {
                        s = s.background(tint);
                    }
                    if run.underline {
                        s = s.underline(true);
                    }
                    if run.strike {
                        s = s.strikethrough(true);
                    }
                    if let Some(link) = &run.link {
                        s = s.color(link_color).link(link.clone());
                    }
                    s
                })
                .collect();
            rich_text(spans)
                .size(size)
                .on_link_click(Message::OpenLink)
                .width(Fill)
                .into()
        };

        let mut page = Column::new().spacing(10).padding(Padding::from([8, 14]));
        for block in blocks {
            let element: Element<'a, Message> = match block {
                htmlview::Block::Heading(level, runs) => {
                    let size = match level {
                        1 => 28.0,
                        2 => 23.0,
                        3 => 19.0,
                        4 => 17.0,
                        _ => 15.0,
                    };
                    rich(runs, size, true)
                }
                htmlview::Block::Paragraph(runs) => rich(runs, 14.0, false),
                htmlview::Block::Item {
                    depth,
                    marker,
                    runs,
                } => row![
                    space().width(8.0 + *depth as f32 * 22.0),
                    text(marker.clone()).size(14).width(22),
                    rich(runs, 14.0, false),
                ]
                .into(),
                htmlview::Block::Quote(runs) => container(rich(runs, 14.0, false))
                    .padding(Padding::from([6, 12]))
                    .width(Fill)
                    .style(card_style)
                    .into(),
                htmlview::Block::Pre(code) => container(
                    text(code.clone()).size(13).font(Font::MONOSPACE).width(Fill),
                )
                .padding(10)
                .width(Fill)
                .style(card_style)
                .into(),
                htmlview::Block::Rule => container(space().height(1))
                    .width(Fill)
                    .style(divider_style)
                    .into(),
                htmlview::Block::Row(cells) => Row::with_children(cells.iter().map(|cell| {
                    container(rich(cell, 13.0, false))
                        .padding(Padding::from([4, 8]))
                        .width(Fill)
                        .style(card_style)
                        .into()
                }))
                .spacing(2)
                .into(),
            };
            page = page.push(element);
        }

        container(scrollable(page).width(Fill).height(Fill))
            .width(Fill)
            .height(Fill)
            .style(|theme: &Theme| {
                let base = text_editor::default(theme, text_editor::Status::Active);
                container::Style {
                    background: Some(base.background),
                    border: Border {
                        radius: RADIUS_MD.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            })
            .into()
    }
}

/// A `name   value` line used by the response headers/info tabs.
fn info_row<'a>(name: &str, value: &str) -> Element<'a, Message> {
    row![
        text(name.to_string()).size(13).width(170).style(muted),
        text(value.to_string()).size(13).width(Fill),
    ]
    .spacing(10)
    .into()
}

// ───────────────────────────── key/value table ─────────────────────────────

fn kv_table<'a>(
    app: Option<&'a Oxide>,
    list: KvList,
    rows: &'a [KeyValue],
    key_placeholder: &'static str,
    value_placeholder: &'static str,
) -> Element<'a, Message> {
    let header = row![
        space().width(24),
        text(key_placeholder)
            .size(12)
            .font(SEMIBOLD)
            .style(muted)
            .width(Fill),
        text(value_placeholder)
            .size(12)
            .font(SEMIBOLD)
            .style(muted)
            .width(Fill),
        space().width(30),
    ]
    .spacing(8);

    let body = rows.iter().enumerate().map(|(i, kv)| {
        let is_last = i + 1 == rows.len();

        let toggle: Element<'a, Message> = if is_last && kv.is_blank() {
            space().width(18).into()
        } else {
            checkbox(kv.enabled)
                .style(checkbox_style)
                .on_toggle(move |on| Message::Edit(Edit::KvToggle(list, i, on)))
                .into()
        };

        let remove: Element<'a, Message> = if is_last && kv.is_blank() {
            space().width(30).into()
        } else {
            button(glyph(ic::CLOSE, 13.0).center())
                .width(30)
                .padding(Padding::from([2, 0]))
                .style(icon_button_style)
                .on_press(Message::Edit(Edit::KvRemove(list, i)))
                .into()
        };

        let key_input: Element<'a, Message> = match app {
            Some(app) => app.var_input(
                key_placeholder,
                &kv.key,
                13.0,
                6.0,
                move |s| Message::Edit(Edit::KvKey(list, i, s)),
                None,
            ),
            None => text_input(key_placeholder, &kv.key)
                .style(input_style)
                .on_input(move |s| Message::Edit(Edit::KvKey(list, i, s)))
                .size(13)
                .padding(6)
                .into(),
        };
        let value_input: Element<'a, Message> = match app {
            Some(app) => app.var_input(
                value_placeholder,
                &kv.value,
                13.0,
                6.0,
                move |s| Message::Edit(Edit::KvValue(list, i, s)),
                None,
            ),
            None => text_input(value_placeholder, &kv.value)
                .style(input_style)
                .on_input(move |s| Message::Edit(Edit::KvValue(list, i, s)))
                .size(13)
                .padding(6)
                .into(),
        };

        row![toggle, key_input, value_input, remove]
            .spacing(8)
            .align_y(iced::Center)
    });

    // A thin line between the header and each row.
    let line = || container(space()).width(Fill).height(1).style(divider_style);
    let mut table = Column::new().spacing(6).push(header);
    for row in body {
        table = table.push(line()).push(row);
    }

    scrollable(
        table
            .spacing(6)
            .padding(Padding::from([2, 4]).right(10)),
    )
    .height(Fill)
    .into()
}

/// Every keyboard shortcut, by area.
fn shortcuts_panel<'a>() -> Element<'a, Message> {
    let group = |title: &'static str, rows: &[(&'static str, &'static str)]| -> Element<'a, Message> {
        let mut list = Column::new().spacing(5);
        for (keys, what) in rows {
            list = list.push(
                row![
                    text(shortcut_label(keys)).size(13).width(170).font(SEMIBOLD),
                    text(*what).size(13).style(muted),
                ]
                .spacing(8),
            );
        }
        column![text(title).size(14).font(BOLD), list].spacing(8).into()
    };

    column![
        text("Keyboard shortcuts").size(16).font(BOLD),
        group(
            "General",
            &[
                ("Ctrl+K  /  F1", "Command palette"),
                ("Ctrl+,", "Settings"),
                ("Ctrl+O", "Import collection"),
                ("Ctrl+B", "Show / hide the sidebar"),
                ("Ctrl+F", "Search requests"),
                ("Esc", "Close a window, cancel a drag"),
            ],
        ),
        group(
            "Requests",
            &[
                ("Ctrl+Enter", "Send the request"),
                ("Ctrl+N", "New request"),
                ("Ctrl+Shift+N", "New folder"),
                ("Ctrl+S", "Save the request"),
                ("Ctrl+D", "Duplicate"),
                ("F2", "Rename"),
                ("Del", "Delete"),
                ("Ctrl+Z  /  Ctrl+Y", "Undo / redo"),
            ],
        ),
        group(
            "Tabs and selection",
            &[
                ("Ctrl+1 … Ctrl+9", "Go to tab"),
                ("Ctrl+W", "Close the tab"),
                ("Shift+Click", "Select a range"),
                ("Ctrl+Click", "Add to the selection"),
                ("Tab / Shift+Tab", "Indent / unindent in the body and script editors"),
            ],
        ),
    ]
    .spacing(18)
    .into()
}
