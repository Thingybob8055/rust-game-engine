//! Linux has no message box that is always installed, so this draws a small window on the CPU.

use std::num::NonZeroU32;
use std::rc::Rc;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use bevy::log::error;
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// A copy of Bevy's default font. Turning on Bevy's `default_font` feature instead would hide missing
/// fonts in a game on Linux only.
const FONT: &[u8] = include_bytes!("FiraMono-subset.ttf");

const ADVICE: &str = "This app needs a GPU and a driver that support Vulkan 1.1 or newer.\n\n\
    Installing your distribution's Vulkan driver often fixes this. On Ubuntu and Debian, the \
    package for AMD and Intel GPUs is mesa-vulkan-drivers.";
const CLOSE: &str = "Press Enter or Esc to close.";

const WIDTH: f32 = 600.0;
const MARGIN: f32 = 28.0;
const TITLE_SIZE: f32 = 24.0;
const TEXT_SIZE: f32 = 16.0;
const BACKGROUND: [u8; 3] = [0x0d, 0x12, 0x1f];
const TITLE_COLOR: [u8; 3] = [0xff, 0xff, 0xff];
const TEXT_COLOR: [u8; 3] = [0xc8, 0xd0, 0xe0];

pub(super) fn show(title: &str, details: &str) {
    if let Err(error) = run(title, details) {
        error!("Could not open a window for the message: {error}");
    }
}

fn run(title: &str, details: &str) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new()?;
    let mut message = MessageWindow {
        title: title.to_owned(),
        text: format!("{ADVICE}\n\n{details}\n\n{CLOSE}"),
        font: FontRef::try_from_slice(FONT)?,
        context: Context::new(event_loop.owned_display_handle())?,
        surface: None,
        result: Ok(()),
    };
    event_loop.run_app(&mut message)?;
    message.result
}

struct MessageWindow {
    title: String,
    text: String,
    font: FontRef<'static>,
    context: Context<OwnedDisplayHandle>,
    surface: Option<Surface<OwnedDisplayHandle, Rc<Window>>>,
    result: Result<(), Box<dyn std::error::Error>>,
}

impl MessageWindow {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn std::error::Error>> {
        let attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(WIDTH, self.height()))
            .with_resizable(false);
        let window = Rc::new(event_loop.create_window(attributes)?);
        self.surface = Some(Surface::new(&self.context, window)?);
        Ok(())
    }

    /// The height that fits all the text, before scaling for the screen.
    fn height(&self) -> f32 {
        let title = lines(&self.font, &self.title, TITLE_SIZE, WIDTH - 2.0 * MARGIN);
        let text = lines(&self.font, &self.text, TEXT_SIZE, WIDTH - 2.0 * MARGIN);
        2.0 * MARGIN
            + title.len() as f32 * line_height(&self.font, TITLE_SIZE)
            + TEXT_SIZE
            + text.len() as f32 * line_height(&self.font, TEXT_SIZE)
    }

    fn draw(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(surface) = &mut self.surface else {
            return Ok(());
        };
        let size = surface.window().inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        let scale = surface.window().scale_factor() as f32;

        surface.resize(width, height)?;
        let mut pixels = surface.buffer_mut()?;
        pixels.fill(pack(BACKGROUND));

        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: size.width as usize,
            font: &self.font,
            margin: MARGIN * scale,
            y: MARGIN * scale,
        };
        canvas.write(&self.title, TITLE_SIZE * scale, TITLE_COLOR);
        canvas.y += TEXT_SIZE * scale;
        canvas.write(&self.text, TEXT_SIZE * scale, TEXT_COLOR);

        pixels.present()?;
        Ok(())
    }
}

impl ApplicationHandler for MessageWindow {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.surface.is_none() {
            self.result = self.open(event_loop);
            if self.result.is_err() {
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => {
                self.result = self.draw();
                if self.result.is_err() {
                    event_loop.exit();
                }
            }
            WindowEvent::CloseRequested
            | WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Enter | NamedKey::Escape),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => event_loop.exit(),
            _ => {}
        }
    }
}

struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: usize,
    font: &'a FontRef<'static>,
    margin: f32,
    y: f32,
}

impl Canvas<'_> {
    fn write(&mut self, text: &str, size: f32, color: [u8; 3]) {
        let font = self.font.as_scaled(PxScale::from(size));
        let line_width = self.width as f32 - 2.0 * self.margin;
        for line in lines(self.font, text, size, line_width) {
            let baseline = self.y + font.ascent();
            let mut x = self.margin;
            for c in line.chars() {
                let id = font.glyph_id(c);
                let glyph = id.with_scale_and_position(size, point(x, baseline));
                x += font.h_advance(id);
                if let Some(outline) = self.font.outline_glyph(glyph) {
                    let origin = outline.px_bounds().min;
                    outline.draw(|dx, dy, coverage| {
                        let x = origin.x as usize + dx as usize;
                        let y = origin.y as usize + dy as usize;
                        if x < self.width
                            && let Some(pixel) = self.pixels.get_mut(y * self.width + x)
                        {
                            *pixel = pack(blend(color, coverage));
                        }
                    });
                }
            }
            self.y += line_height(self.font, size);
        }
    }
}

fn line_height(font: &FontRef, size: f32) -> f32 {
    let font = font.as_scaled(PxScale::from(size));
    font.height() + font.line_gap()
}

fn lines(font: &FontRef, text: &str, size: f32, width: f32) -> Vec<String> {
    let font = font.as_scaled(PxScale::from(size));
    wrap(text, width, |c| font.h_advance(font.glyph_id(c)))
}

fn blend(color: [u8; 3], coverage: f32) -> [u8; 3] {
    std::array::from_fn(|i| {
        let (from, to) = (f32::from(BACKGROUND[i]), f32::from(color[i]));
        (from + (to - from) * coverage).round() as u8
    })
}

fn pack([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, red, green, blue])
}

/// Breaks `text` into lines no wider than `width`, between words where possible.
fn wrap(text: &str, width: f32, advance: impl Fn(char) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut used = 0.0;
        for word in paragraph.split_inclusive(' ') {
            let word_width: f32 = word.trim_end().chars().map(&advance).sum();
            if used + word_width > width && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            for c in word.chars() {
                if c != ' ' && used + advance(c) > width && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    used = 0.0;
                }
                line.push(c);
                used += advance(c);
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap_at(width: f32, text: &str) -> Vec<String> {
        wrap(text, width, |_| 1.0)
            .iter()
            .map(|line| line.trim_end().to_owned())
            .collect()
    }

    #[test]
    fn text_breaks_between_words_and_keeps_blank_lines() {
        assert_eq!(
            wrap_at(9.0, "one two three\n\nfour"),
            ["one two", "three", "", "four"]
        );
    }

    #[test]
    fn a_word_wider_than_the_window_is_split() {
        assert_eq!(wrap_at(4.0, "a longword"), ["a", "long", "word"]);
    }
}
