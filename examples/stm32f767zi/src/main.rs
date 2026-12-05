//! On-screen keyboard on a NUCLEO-F767ZI with an ILI9488 SPI display (480x320),
//! driven by five push buttons, with Embassy and `mipidsi`.
//!
//! ```sh
//! cd examples/stm32f767zi
//! cargo run --release
//! ```
//!
//! See the README of this folder for the wiring.

#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::{
    Config,
    gpio::{Input, Level, Output, Pull, Speed},
    spi::{self, Spi},
    time::Hertz,
};
use embassy_time::{Delay, Duration, Ticker};
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::Rgb666,
    prelude::*,
    primitives::Rectangle,
};
use embedded_graphics_keyboard::{
    CursorStyle, FrameStyle, KeyEvent, KeyStyle, Keyboard, KeyboardConfig, KeyboardTheme,
    NavButton, TextField, TextFieldStyle,
};
use embedded_hal_bus::spi::ExclusiveDevice;
use mipidsi::{
    Builder,
    interface::SpiInterface,
    models::ILI9488Rgb666,
    options::{ColorOrder, Orientation, Rotation},
};
use {defmt_rtt as _, panic_probe as _};

const BACKGROUND: Rgb666 = Rgb666::BLACK;
const MARGIN: u32 = 4;
const GAP: u32 = 6;
/// Buttons are sampled at this period, which also debounces them.
const POLL: Duration = Duration::from_millis(10);
/// The cursor blinks every `BLINK_TICKS * POLL`.
const BLINK_TICKS: u32 = 50;

/// A push button wired to a GPIO.
struct Button {
    pin: Input<'static>,
    nav: NavButton,
    /// `true` for a button pulling the pin to GND (internal pull-up).
    active_low: bool,
    was_down: bool,
}

impl Button {
    fn new(pin: Input<'static>, nav: NavButton, active_low: bool) -> Self {
        Self {
            pin,
            nav,
            active_low,
            was_down: false,
        }
    }

    /// Returns `Some(true)` when the button was just pressed, `Some(false)`
    /// when it was just released.
    fn edge(&mut self) -> Option<bool> {
        let down = self.pin.is_low() == self.active_low;
        let changed = down != self.was_down;
        self.was_down = down;
        changed.then_some(down)
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(clocks());
    info!("keyboard demo starting");

    // --- Display: ILI9488 on SPI1 (write only) ---
    let mut spi_config = spi::Config::default();
    // SPI1 runs on APB2 (108 MHz): the closest lower rate is 13.5 MHz. Raise it
    // (e.g. 27 MHz) if your module and wires allow it.
    spi_config.frequency = Hertz(20_000_000);
    // PB5 rather than PA7 for MOSI: on the NUCLEO-144, PA7 is also wired to
    // the Ethernet PHY.
    let spi = Spi::new_blocking_txonly(p.SPI1, p.PA5, p.PB5, spi_config);
    let cs = Output::new(p.PD14, Level::High, Speed::VeryHigh);
    let dc = Output::new(p.PD15, Level::Low, Speed::VeryHigh);
    let rst = Output::new(p.PF12, Level::High, Speed::Low);

    let spi_device = ExclusiveDevice::new(spi, cs, Delay).unwrap();
    let mut buffer = [0u8; 512];
    let interface = SpiInterface::new(spi_device, dc, &mut buffer);
    // In SPI mode the ILI9488 only accepts 18-bit colors, hence Rgb666.
    let mut display = Builder::new(ILI9488Rgb666, interface)
        .reset_pin(rst)
        // Landscape, 480x320. If the image is mirrored or the colors are
        // swapped, change the orientation or the color order: it depends on
        // the module.
        .orientation(Orientation::new().rotate(Rotation::Deg90))
        .color_order(ColorOrder::Bgr)
        .init(&mut Delay)
        .unwrap();
    display.clear(BACKGROUND).unwrap();

    // --- Buttons: four directions on the Arduino header, Validate on B1 USER ---
    let mut buttons = [
        Button::new(Input::new(p.PE9, Pull::Up), NavButton::Up, true), // D6
        Button::new(Input::new(p.PE11, Pull::Up), NavButton::Down, true), // D5
        Button::new(Input::new(p.PF14, Pull::Up), NavButton::Left, true), // D4
        Button::new(Input::new(p.PE13, Pull::Up), NavButton::Right, true), // D3
        // The blue user button of the Nucleo is active high, with its own pull-down.
        Button::new(Input::new(p.PC13, Pull::None), NavButton::Validate, false),
    ];

    // --- Widgets ---
    let accent = Rgb666::YELLOW;
    let field_style = TextFieldStyle::new(
        MonoTextStyle::new(&FONT_10X20, accent),
        MonoTextStyle::new(&FONT_10X20, Rgb666::CSS_SILVER),
    )
    .with_frame(
        FrameStyle::new()
            // A filled frame covers the previous text: no need to clear the screen.
            .with_fill(Rgb666::new(4, 8, 4))
            .with_border(accent, 2)
            .with_corner_radius(8),
    )
    .with_cursor(CursorStyle {
        color: accent,
        width: 2,
        gap: 2,
    });
    // Blue border while the field has the focus, like the selected key.
    let focused_style = TextFieldStyle {
        frame: field_style.frame.with_border(Rgb666::CSS_DODGER_BLUE, 2),
        ..field_style
    };
    let field_height = field_style.height(true);

    let screen = display.bounding_box().offset(-(MARGIN as i32));
    let keyboard_area = Rectangle::new(
        screen.top_left + Point::new(0, (field_height + GAP) as i32),
        Size::new(screen.size.width, screen.size.height - field_height - GAP),
    );
    let dark_text = MonoTextStyle::new(&FONT_10X20, Rgb666::BLACK);
    let idle = KeyStyle::new(MonoTextStyle::new(&FONT_10X20, Rgb666::WHITE))
        .with_fill(Rgb666::new(8, 20, 16))
        .with_border(Rgb666::new(24, 48, 24), 1)
        .with_corner_radius(8);
    let theme = KeyboardTheme {
        idle,
        selected: idle.with_fill(Rgb666::CSS_DODGER_BLUE).with_font(dark_text),
        pressed: idle.with_fill(Rgb666::WHITE).with_font(dark_text),
    };
    // Up from the first row moves the focus to the text field, where Left and
    // Right move the cursor.
    let mut keyboard =
        Keyboard::new(KeyboardConfig::new(keyboard_area, theme).with_field_navigation(true))
            .unwrap();

    let keys = keyboard.keys_bounds();
    let field_bounds = Rectangle::new(
        Point::new(keys.top_left.x, screen.top_left.y),
        Size::new(keys.size.width, field_height),
    );

    // --- Event loop ---
    let mut text = heapless::String::<64>::new();
    // Byte index of the cursor in `text`.
    let mut cursor = 0;
    let mut field_focused = false;
    let mut ticker = Ticker::every(POLL);
    let mut tick = 0u32;
    let mut field_dirty = true;

    loop {
        for button in &mut buttons {
            match button.edge() {
                Some(true) => {
                    if let Some(event) = keyboard.handle_button(button.nav) {
                        match event {
                            KeyEvent::Char(c) => {
                                // Ignored once the buffer is full.
                                if text.insert(cursor, c).is_ok() {
                                    cursor += c.len_utf8();
                                }
                            }
                            KeyEvent::Backspace => {
                                if let Some(c) = text[..cursor].chars().next_back() {
                                    cursor -= c.len_utf8();
                                    text.remove(cursor);
                                }
                            }
                            KeyEvent::Back => {
                                text.clear();
                                cursor = 0;
                            }
                            KeyEvent::Enter => {
                                info!("submitted: {}", text.as_str());
                                text.clear();
                                cursor = 0;
                            }
                            KeyEvent::CursorLeft => {
                                cursor -=
                                    text[..cursor].chars().next_back().map_or(0, char::len_utf8);
                            }
                            KeyEvent::CursorRight => {
                                cursor += text[cursor..].chars().next().map_or(0, char::len_utf8);
                            }
                        }
                        field_dirty = true;
                    }
                    if keyboard.is_field_focused() != field_focused {
                        field_focused = keyboard.is_field_focused();
                        field_dirty = true;
                    }
                }
                Some(false) => keyboard.release(),
                None => {}
            }
        }

        // The field is redrawn only when its text changes or the cursor blinks...
        if tick.is_multiple_of(BLINK_TICKS) {
            field_dirty = true;
        }
        if field_dirty {
            let cursor_on = (tick / BLINK_TICKS).is_multiple_of(2);
            let style = if field_focused {
                &focused_style
            } else {
                &field_style
            };
            TextField::new(field_bounds, &text, style)
                .with_title("Message")
                .with_cursor_position(cursor)
                .with_cursor_visible(cursor_on)
                .draw(&mut display)
                .unwrap();
            field_dirty = false;
        }
        // ...and the keyboard only sends the keys whose look changed (none
        // most of the time).
        keyboard.redraw(&mut display, BACKGROUND).unwrap();

        tick = tick.wrapping_add(1);
        ticker.next().await;
    }
}

/// 216 MHz from the 8 MHz clock of the ST-LINK (HSE bypass).
fn clocks() -> Config {
    use embassy_stm32::rcc::*;

    let mut config = embassy_stm32::Config::default();
    config.rcc.hse = Some(Hse {
        freq: Hertz(8_000_000),
        mode: HseMode::Bypass,
    });
    config.rcc.pll_src = PllSource::HSE;
    config.rcc.pll = Some(Pll {
        prediv: PllPreDiv::DIV4,
        mul: PllMul::MUL216,
        divp: Some(PllPDiv::DIV2),
        divq: None,
        divr: None,
    });
    config.rcc.ahb_pre = AHBPrescaler::DIV1;
    config.rcc.apb1_pre = APBPrescaler::DIV4;
    config.rcc.apb2_pre = APBPrescaler::DIV2;
    config.rcc.sys = Sysclk::PLL1_P;
    config
}
