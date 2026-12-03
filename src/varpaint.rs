//! Colours parts of a text input (the `{{variables}}`).
//!
//! iced cannot colour part of a `text_input`, so [`paint`] wraps one: the input draws itself as
//! usual (text, caret, selection), then each coloured piece is drawn again on top, exactly over
//! its own glyphs. The input scrolls its text sideways while it has the keyboard and the text is
//! longer than the field; the scroll is worked out here the same way iced does it (from the
//! caret position), so the colours stay in place at any width.

use std::ops::Range;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{self, Widget};
use iced::advanced::{overlay, Clipboard, Shell};
use iced::widget::text_input::{self, cursor, Value};
use iced::{
    alignment, mouse, window, Color, Element, Event, Length, Pixels, Point, Rectangle, Size,
    Theme, Vector,
};

type Paragraph = <iced::Renderer as text::Renderer>::Paragraph;

/// A run of the input's text to draw in `color`; `range` counts graphemes, like the input.
#[derive(Debug, Clone)]
pub struct Piece {
    pub range: Range<usize>,
    pub color: Color,
}

/// Wraps `input`, which shows `value` at `size` pixels in the default font.
pub fn paint<'a, Message: 'a>(
    input: impl Into<Element<'a, Message>>,
    value: &str,
    size: f32,
    pieces: Vec<Piece>,
) -> Element<'a, Message> {
    Element::new(Paint {
        content: input.into(),
        value: value.to_string(),
        size,
        pieces,
    })
}

/// Splits `text` into graphemes the way the input counts them.
pub fn grapheme_len(text: &str) -> usize {
    Value::new(text).len()
}

struct Paint<'a, Message> {
    content: Element<'a, Message>,
    value: String,
    size: f32,
    pieces: Vec<Piece>,
}

struct State {
    /// iced only scrolls the text while the window has the keyboard.
    window_focused: bool,
}

impl<Message> Paint<'_, Message> {
    fn paragraph(&self, content: &str, height: f32, renderer: &iced::Renderer) -> Paragraph {
        Paragraph::with_text(text::Text {
            content,
            bounds: Size::new(f32::INFINITY, height),
            size: Pixels(self.size),
            line_height: text::LineHeight::default(),
            font: renderer.default_font(),
            align_x: text::Alignment::Default,
            align_y: alignment::Vertical::Center,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::default(),
        })
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Paint<'_, Message> {
    fn children(&self) -> Vec<widget::Tree> {
        vec![widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut widget::Tree) {
        tree.diff_children(&[self.content.as_widget()]);
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State {
            window_focused: true,
        })
    }

    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut widget::Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        match event {
            Event::Window(window::Event::Focused) => {
                tree.state.downcast_mut::<State>().window_focused = true;
            }
            Event::Window(window::Event::Unfocused) => {
                tree.state.downcast_mut::<State>().window_focused = false;
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        if self.pieces.is_empty() || self.value.is_empty() {
            return;
        }
        let Some(text_bounds) = layout.children().next().map(|l| l.bounds()) else {
            return;
        };
        let Some(clip) = text_bounds.intersection(viewport) else {
            return;
        };

        let input = tree.children[0]
            .state
            .downcast_ref::<text_input::State<Paragraph>>();
        let full = self.paragraph(&self.value, text_bounds.height, renderer);

        // Same as iced: while focused, the text scrolls so the caret (or the moving end of a
        // selection) stays in view.
        let window_focused = tree.state.downcast_ref::<State>().window_focused;
        let offset = if input.is_focused() && window_focused {
            let at = match input.cursor().state(&Value::new(&self.value)) {
                cursor::State::Index(i) => i,
                cursor::State::Selection { end, .. } => end,
            };
            let x = full.grapheme_position(0, at).map_or(0.0, |p| p.x);
            ((x + 5.0) - text_bounds.width).max(0.0)
        } else {
            0.0
        };

        let value = Value::new(&self.value);
        for piece in &self.pieces {
            let end = piece.range.end.min(value.len());
            if piece.range.start >= end {
                continue;
            }
            let content = value.select(piece.range.start, end).to_string();
            let x = full
                .grapheme_position(0, piece.range.start)
                .map_or(0.0, |p| p.x);
            // `fill_text`, not `fill_paragraph`: the renderer keeps only a weak reference to a
            // paragraph, and one built here is gone before the frame is drawn.
            let text = text::Text {
                content,
                bounds: Size::new(full.min_width() + 16.0, text_bounds.height),
                size: Pixels(self.size),
                line_height: text::LineHeight::default(),
                font: renderer.default_font(),
                align_x: text::Alignment::Left,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            // With centred vertical alignment the position's `y` is the middle line.
            let position = Point::new(text_bounds.x + x - offset, text_bounds.center_y());
            renderer.fill_text(text, position, piece.color, clip);
        }
    }

    fn operate(
        &mut self,
        tree: &mut widget::Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut widget::Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
