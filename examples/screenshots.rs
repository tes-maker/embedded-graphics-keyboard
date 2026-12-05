//! Renders the screenshots of the README into `assets/` (or the given directory).
//!
//! ```sh
//! cargo run --example screenshots [output_dir]
//! ```

use embedded_graphics::{
    mono_font::{
        MonoFont, MonoTextStyle,
        ascii::{FONT_6X10, FONT_9X18_BOLD, FONT_10X20},
    },
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
};
use embedded_graphics_keyboard::{
    CursorStyle, FrameStyle, KeyAction, KeyStyle, Keyboard, KeyboardConfig, KeyboardTheme,
    NavButton, TextField, TextFieldStyle,
};
use embedded_graphics_simulator::{OutputSettings, SimulatorDisplay};

type Font = MonoTextStyle<'static, Rgb565>;
type Config = KeyboardConfig<Rgb565, Font>;

/// Simulated user input, replayed before the screenshot.
enum Input {
    Button(NavButton),
    /// Touches the key with this action, then releases it.
    Tap(KeyAction),
    /// Touches the key with this action and keeps it pressed.
    Hold(KeyAction),
}

struct Scene<'a> {
    name: &'a str,
    size: Size,
    background: Rgb565,
    margin: u32,
    gap: u32,
    title: &'a str,
    text: &'a str,
    field: TextFieldStyle<Rgb565, Font>,
    keyboard: fn(Rectangle) -> Config,
    inputs: &'a [Input],
}

impl Scene<'_> {
    fn render(&self, dir: &str) {
        let mut display = SimulatorDisplay::<Rgb565>::new(self.size);
        display.clear(self.background).unwrap();

        let field_height = self.field.height(true);

        let screen = display.bounding_box().offset(-(self.margin as i32));
        let top = field_height + self.gap;
        let area = Rectangle::new(
            screen.top_left + Point::new(0, top as i32),
            Size::new(screen.size.width, screen.size.height - top),
        );
        let mut keyboard = Keyboard::new((self.keyboard)(area)).unwrap();

        for input in self.inputs {
            match *input {
                Input::Button(button) => drop(keyboard.handle_button(button)),
                Input::Tap(action) | Input::Hold(action) => {
                    let key = keyboard.keys().find(|k| k.action == action).unwrap();
                    keyboard.handle_touch(key.bounds.center());
                    if matches!(input, Input::Tap(_)) {
                        keyboard.release();
                    }
                }
            }
        }

        // When the keyboard has a frame, align the field on the frame, else on the keys.
        let align = if keyboard.config().frame == FrameStyle::new() {
            keyboard.keys_bounds()
        } else {
            keyboard.config().bounds
        };
        let field_bounds = Rectangle::new(
            Point::new(align.top_left.x, screen.top_left.y),
            Size::new(align.size.width, field_height),
        );
        TextField::new(field_bounds, self.text, &self.field)
            .with_title(self.title)
            .draw(&mut display)
            .unwrap();
        keyboard.draw(&mut display).unwrap();

        let path = format!("{dir}/{}.png", self.name);
        display
            .to_rgb_output_image(&OutputSettings::default())
            .save_png(&path)
            .unwrap();
        println!("{path}");
    }
}

fn field(
    font: &'static MonoFont,
    accent: Rgb565,
    title: Rgb565,
    fill: Rgb565,
    radius: u32,
) -> TextFieldStyle<Rgb565, Font> {
    TextFieldStyle::new(
        MonoTextStyle::new(font, accent),
        MonoTextStyle::new(font, title),
    )
    .with_frame(
        FrameStyle::new()
            .with_fill(fill)
            .with_border(accent, 2)
            .with_corner_radius(radius),
    )
    .with_cursor(CursorStyle {
        color: accent,
        width: 2,
        gap: 2,
    })
}

/// Filled keys: the selected and pressed keys change background and text color.
fn filled_theme(
    font: &'static MonoFont,
    [idle, selected, pressed, border]: [Rgb565; 4],
    [text, selected_text]: [Rgb565; 2],
    radius: u32,
) -> KeyboardTheme<Rgb565, Font> {
    let idle_style = KeyStyle::new(MonoTextStyle::new(font, text))
        .with_fill(idle)
        .with_border(border, 1)
        .with_corner_radius(radius);
    let selected_font = MonoTextStyle::new(font, selected_text);
    KeyboardTheme {
        idle: idle_style,
        selected: idle_style.with_fill(selected).with_font(selected_font),
        pressed: idle_style.with_fill(pressed).with_font(selected_font),
    }
}

fn dark_keyboard(area: Rectangle) -> Config {
    let theme = filled_theme(
        &FONT_10X20,
        [
            Rgb565::new(4, 10, 8),
            Rgb565::CSS_DODGER_BLUE,
            Rgb565::WHITE,
            Rgb565::new(12, 24, 12),
        ],
        [Rgb565::WHITE, Rgb565::BLACK],
        8,
    );
    KeyboardConfig::new(area, theme)
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "assets".into());
    std::fs::create_dir_all(&dir).unwrap();

    let dark_field = field(
        &FONT_10X20,
        Rgb565::YELLOW,
        Rgb565::CSS_SILVER,
        Rgb565::new(2, 4, 2),
        8,
    );
    let light_bg = Rgb565::new(29, 59, 29);

    let scenes = [
        // Default look: 480x320, rounded keys, selection moved with the buttons.
        Scene {
            name: "qwerty",
            size: Size::new(480, 320),
            background: Rgb565::BLACK,
            margin: 4,
            gap: 6,
            title: "Wi-Fi network",
            text: "Hello",
            field: dark_field,
            keyboard: dark_keyboard,
            inputs: &[
                Input::Button(NavButton::Down),
                Input::Button(NavButton::Down),
                Input::Button(NavButton::Right),
                Input::Button(NavButton::Right),
            ],
        },
        // Digits and symbols page, a key held down.
        Scene {
            name: "symbols",
            size: Size::new(480, 320),
            background: Rgb565::BLACK,
            margin: 4,
            gap: 6,
            title: "Password",
            text: "hunter2",
            field: dark_field,
            keyboard: dark_keyboard,
            inputs: &[
                Input::Tap(KeyAction::Page(1)),
                Input::Hold(KeyAction::Char('@')),
            ],
        },
        // Light theme, square keys, caps lock on.
        Scene {
            name: "caps_lock_light",
            size: Size::new(480, 320),
            background: light_bg,
            margin: 6,
            gap: 8,
            title: "Device name",
            text: "SENSOR",
            field: field(
                &FONT_10X20,
                Rgb565::CSS_DARK_SLATE_GRAY,
                Rgb565::CSS_DIM_GRAY,
                Rgb565::WHITE,
                0,
            ),
            keyboard: |area| {
                let theme = filled_theme(
                    &FONT_10X20,
                    [
                        Rgb565::WHITE,
                        Rgb565::CSS_ORANGE,
                        Rgb565::CSS_DARK_ORANGE,
                        Rgb565::CSS_DARK_GRAY,
                    ],
                    [Rgb565::BLACK, Rgb565::BLACK],
                    0,
                );
                KeyboardConfig::new(area, theme).with_spacing(3)
            },
            inputs: &[Input::Tap(KeyAction::Shift), Input::Tap(KeyAction::Shift)],
        },
        // 800x480, keyboard inside a frame, outlined keys with a per-state FrameStyle.
        Scene {
            name: "framed_800x480",
            size: Size::new(800, 480),
            background: Rgb565::new(1, 2, 4),
            margin: 12,
            gap: 12,
            title: "Search",
            text: "embedded rust",
            field: field(
                &FONT_10X20,
                Rgb565::CSS_AQUA,
                Rgb565::CSS_AQUA,
                Rgb565::BLACK,
                16,
            ),
            keyboard: |area| {
                let outline = KeyStyle::new(MonoTextStyle::new(&FONT_10X20, Rgb565::CSS_AQUA))
                    .with_corner_radius(14);
                let white_text = MonoTextStyle::new(&FONT_10X20, Rgb565::WHITE);
                let theme = KeyboardTheme {
                    idle: outline.with_border(Rgb565::CSS_TEAL, 2),
                    selected: outline
                        .with_border(Rgb565::CSS_AQUA, 3)
                        .with_fill(Rgb565::new(0, 12, 12))
                        .with_font(white_text),
                    pressed: outline.with_fill(Rgb565::CSS_AQUA).with_font(white_text),
                };
                KeyboardConfig::new(area, theme)
                    .with_frame(
                        FrameStyle::new()
                            .with_fill(Rgb565::new(2, 5, 8))
                            .with_border(Rgb565::CSS_TEAL, 2)
                            .with_corner_radius(16),
                    )
                    .with_padding(10)
                    .with_spacing(8)
            },
            inputs: &[Input::Button(NavButton::Up), Input::Button(NavButton::Left)],
        },
        // Small 320x240 screen with a small font.
        Scene {
            name: "small_320x240",
            size: Size::new(320, 240),
            background: Rgb565::BLACK,
            margin: 3,
            gap: 4,
            title: "Name",
            text: "Ada",
            field: field(
                &FONT_6X10,
                Rgb565::CSS_LIME,
                Rgb565::CSS_SILVER,
                Rgb565::new(2, 4, 2),
                4,
            )
            .with_padding(4),
            keyboard: |area| {
                let theme = filled_theme(
                    &FONT_9X18_BOLD,
                    [
                        Rgb565::new(6, 12, 6),
                        Rgb565::CSS_LIME,
                        Rgb565::WHITE,
                        Rgb565::new(10, 20, 10),
                    ],
                    [Rgb565::WHITE, Rgb565::BLACK],
                    4,
                );
                KeyboardConfig::new(area, theme).with_spacing(3)
            },
            inputs: &[Input::Button(NavButton::Right)],
        },
    ];

    for scene in &scenes {
        scene.render(&dir);
    }
}
