//! Tests of the keyboard widget.

use super::render::KeyLook;
use super::*;
use crate::{
    KeyPosition, KeyStyle, KeyboardConfig, KeyboardTheme,
    layout::{Layout, Page},
};
use embedded_graphics::{
    Drawable,
    draw_target::DrawTarget,
    geometry::Size,
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::BinaryColor,
};

/// A second, differently shaped layout: 3 columns, single page.
const KEYPAD: Layout = Layout::new(&[Page::new(
    "123",
    &[
        &KeyAction::chars(b"123"),
        &KeyAction::chars(b"456"),
        &KeyAction::chars(b"789"),
        &[KeyAction::Backspace, KeyAction::Char('0'), KeyAction::Enter],
    ],
)]);

type TestKeyboard = Keyboard<BinaryColor, MonoTextStyle<'static, BinaryColor>>;

const BOUNDS: Rectangle = Rectangle::new(Point::new(3, 7), Size::new(397, 203));

fn config(layout: Layout) -> KeyboardConfig<BinaryColor, MonoTextStyle<'static, BinaryColor>> {
    let font = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let idle = KeyStyle::new(font).with_border(BinaryColor::On, 1);
    let theme = KeyboardTheme {
        idle,
        selected: idle.with_fill(BinaryColor::On),
        pressed: idle.with_fill(BinaryColor::On),
    };
    KeyboardConfig::new(BOUNDS, theme).with_layout(layout)
}

fn keyboard(layout: Layout) -> TestKeyboard {
    Keyboard::new(config(layout)).unwrap()
}

fn all_pages(kb: &mut TestKeyboard) -> impl Iterator<Item = alloc_free::PageKeys> + '_ {
    let count = kb.config.layout.pages.len();
    (0..count).map(move |page| {
        kb.page = page;
        kb.clamp_selection(false);
        alloc_free::PageKeys::from(&*kb)
    })
}

/// Fixed-capacity key list, the crate being `no_std` without `alloc`.
mod alloc_free {
    use super::*;

    pub struct PageKeys {
        pub keys: [Option<Key>; 64],
        pub rows: usize,
    }

    impl From<&TestKeyboard> for PageKeys {
        fn from(kb: &TestKeyboard) -> Self {
            let mut keys = [None; 64];
            for (slot, key) in keys.iter_mut().zip(kb.keys()) {
                *slot = Some(key);
            }
            Self {
                keys,
                rows: kb.current_page().rows.len(),
            }
        }
    }

    impl PageKeys {
        pub fn iter(&self) -> impl Iterator<Item = Key> + '_ {
            self.keys.iter().flatten().copied()
        }
    }
}

#[test]
fn regular_keys_share_one_size_across_pages() {
    for layout in [Layout::QWERTY, KEYPAD] {
        let mut kb = keyboard(layout);
        let size = kb.grid.key_size;
        for page in all_pages(&mut kb) {
            for key in page.iter().filter(|k| k.row + 1 < page.rows) {
                assert_eq!(key.bounds.size, size, "{key:?}");
            }
        }
    }
}

#[test]
fn action_row_spans_the_grid_without_gaps() {
    for layout in [Layout::QWERTY, KEYPAD] {
        let mut kb = keyboard(layout);
        let grid = kb.keys_bounds();
        let spacing = kb.config.spacing as i32;
        for page in all_pages(&mut kb) {
            let mut action = page.iter().filter(|k| k.row + 1 == page.rows);
            let first = action.next().unwrap();
            assert_eq!(first.bounds.top_left.x, grid.top_left.x);
            let last = action.fold(first, |prev, key| {
                let prev_end = prev.bounds.top_left.x + prev.bounds.size.width as i32;
                assert_eq!(prev_end + spacing, key.bounds.top_left.x);
                key
            });
            assert_eq!(
                last.bounds.bottom_right().unwrap(),
                grid.bottom_right().unwrap()
            );
        }
    }
}

#[test]
fn keys_stay_inside_bounds_and_grid_is_tight() {
    let mut kb = keyboard(Layout::QWERTY);
    let grid = kb.keys_bounds();
    // At most one unused pixel per column (10 on QWERTY).
    assert!(BOUNDS.size.width - grid.size.width < 10);
    for page in all_pages(&mut kb) {
        for key in page.iter() {
            assert!(grid.contains(key.bounds.top_left));
            assert!(grid.contains(key.bounds.bottom_right().unwrap()));
        }
    }
}

#[test]
fn horizontal_navigation_wraps() {
    let mut kb = keyboard(Layout::QWERTY);
    kb.handle_button(NavButton::Left);
    assert_eq!(kb.selected_key().action, KeyAction::Char('p'));
    kb.handle_button(NavButton::Right);
    assert_eq!(kb.selected_key().action, KeyAction::Char('q'));
}

#[test]
fn vertical_navigation_picks_the_closest_key() {
    let mut kb = keyboard(Layout::QWERTY);
    kb.handle_button(NavButton::Down);
    assert_eq!(kb.selected_key().action, KeyAction::Char('a'));
    kb.handle_button(NavButton::Down);
    assert_eq!(kb.selected_key().action, KeyAction::Char('z'));
    // `z` sits above the "123" key, the Shift key being further left.
    kb.handle_button(NavButton::Down);
    assert_eq!(kb.selected_key().action, KeyAction::Page(1));

    kb.reset();
    kb.handle_button(NavButton::Up);
    assert_eq!(kb.selected_key().action, KeyAction::Shift);
    kb.handle_button(NavButton::Down);
    assert_eq!(kb.selected_key().action, KeyAction::Char('q'));
}

#[test]
fn shift_once_then_caps_lock_then_off() {
    let mut kb = keyboard(Layout::QWERTY);
    let type_q = |kb: &mut TestKeyboard| kb.handle_touch(kb.key(0, 0).bounds.center());
    let shift = kb.key(3, 0).bounds.center();

    kb.handle_touch(shift);
    assert_eq!(kb.shift_state(), ShiftState::Once);
    assert_eq!(type_q(&mut kb), Some(KeyEvent::Char('Q')));
    assert_eq!(type_q(&mut kb), Some(KeyEvent::Char('q')));

    kb.handle_touch(shift);
    kb.handle_touch(shift);
    assert_eq!(kb.shift_state(), ShiftState::Locked);
    assert_eq!(type_q(&mut kb), Some(KeyEvent::Char('Q')));
    assert_eq!(type_q(&mut kb), Some(KeyEvent::Char('Q')));

    kb.handle_touch(shift);
    assert_eq!(kb.shift_state(), ShiftState::Off);
    assert_eq!(type_q(&mut kb), Some(KeyEvent::Char('q')));
}

#[test]
fn page_keys_switch_pages_and_keep_the_action_row_selected() {
    let mut kb = keyboard(Layout::QWERTY);
    kb.selected = (3, 1);
    assert_eq!(kb.handle_button(NavButton::Validate), None);
    assert_eq!(kb.page(), 1);
    assert_eq!(kb.selected.0, 3);
    assert_eq!(kb.selected_key().action, KeyAction::Space);

    kb.handle_button(NavButton::Left);
    assert_eq!(kb.handle_button(NavButton::Validate), None);
    assert_eq!(kb.page(), 0);
}

#[test]
fn page_switch_keeps_a_letter_row_off_the_action_row() {
    // 5 rows (4 letter rows + action row) to a 4-row page.
    const TALL: Layout = Layout::new(&[
        Page::new(
            "abc",
            &[
                &KeyAction::chars(b"ab"),
                &KeyAction::chars(b"cd"),
                &KeyAction::chars(b"ef"),
                &[KeyAction::Page(1), KeyAction::Char('g')],
                &[KeyAction::Enter],
            ],
        ),
        Page::new(
            "123",
            &[
                &KeyAction::chars(b"12"),
                &KeyAction::chars(b"34"),
                &KeyAction::chars(b"56"),
                &[KeyAction::Page(0)],
            ],
        ),
    ]);
    let mut kb = keyboard(TALL);
    kb.selected = (3, 0);
    kb.handle_button(NavButton::Validate);
    assert_eq!(kb.page(), 1);
    assert_eq!(kb.selected, (2, 0));
}

#[test]
fn space_emits_a_space_character() {
    let mut kb = keyboard(Layout::QWERTY);
    let space = kb.keys().find(|k| k.action == KeyAction::Space).unwrap();
    assert_eq!(
        kb.handle_touch(space.bounds.center()),
        Some(KeyEvent::Char(' '))
    );
}

/// Frame buffer covering `BOUNDS`, counting the pixels drawn into it.
struct Screen {
    pixels: [[BinaryColor; 410]; 220],
    drawn: usize,
    touched: Option<Rectangle>,
}

impl Screen {
    fn new() -> Self {
        Self {
            pixels: [[BinaryColor::Off; 410]; 220],
            drawn: 0,
            touched: None,
        }
    }

    fn reset_stats(&mut self) {
        self.drawn = 0;
        self.touched = None;
    }
}

impl Dimensions for Screen {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(410, 220))
    }
}

impl DrawTarget for Screen {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = embedded_graphics::Pixel<BinaryColor>>,
    {
        for embedded_graphics::Pixel(p, color) in pixels {
            self.pixels[p.y as usize][p.x as usize] = color;
            self.drawn += 1;
            let pixel = Rectangle::new(p, Size::new(1, 1));
            self.touched = Some(match self.touched {
                Some(r) => Rectangle::with_corners(
                    r.top_left.component_min(p),
                    r.bottom_right().unwrap().component_max(p),
                ),
                None => pixel,
            });
        }
        Ok(())
    }
}

#[test]
fn redraw_matches_a_full_draw() {
    // Keys mixing fills and corner radii: some changes need erasing first.
    let font = MonoTextStyle::new(&FONT_6X10, BinaryColor::Off);
    let rounded = KeyStyle::new(font)
        .with_fill(BinaryColor::On)
        .with_corner_radius(8);
    let rounded = KeyboardConfig::new(
        BOUNDS,
        KeyboardTheme {
            idle: rounded,
            selected: rounded
                .with_corner_radius(0)
                .with_fill(BinaryColor::Off)
                .with_border(BinaryColor::On, 1)
                .with_font(MonoTextStyle::new(&FONT_6X10, BinaryColor::On)),
            pressed: rounded.with_corner_radius(4),
        },
    );
    for config in [config(Layout::QWERTY), rounded] {
        check_redraw(Keyboard::new(config).unwrap());
    }
}

fn check_redraw(mut kb: TestKeyboard) {
    let mut screen = Screen::new();
    let shift = kb.key(3, 0).bounds.center();
    let page = kb.key(3, 1).bounds.center();

    let steps: &[&dyn Fn(&mut TestKeyboard)] = &[
        &|_| {},
        &|kb| {
            kb.handle_button(NavButton::Right);
        },
        &|kb| {
            kb.handle_button(NavButton::Down);
        },
        &|kb| {
            kb.handle_button(NavButton::Validate);
        },
        &|kb| kb.release(),
        &|kb| {
            kb.handle_touch(shift);
        },
        &|kb| kb.release(),
        &|kb| {
            kb.handle_button(NavButton::Up);
        },
        &|kb| {
            kb.handle_button(NavButton::Validate);
        },
        &|kb| {
            kb.handle_touch(page);
        },
        &|kb| kb.release(),
        &|kb| {
            kb.handle_button(NavButton::Left);
        },
        &|kb| kb.reset(),
    ];
    for (i, step) in steps.iter().enumerate() {
        step(&mut kb);
        kb.redraw(&mut screen, BinaryColor::Off).unwrap();

        let mut expected = Screen::new();
        kb.draw(&mut expected).unwrap();
        assert!(screen.pixels == expected.pixels, "step {i}");
    }
}

#[test]
fn redraw_only_touches_changed_keys() {
    let mut kb = keyboard(Layout::QWERTY);
    let mut screen = Screen::new();
    kb.redraw(&mut screen, BinaryColor::Off).unwrap();
    let full = screen.drawn;

    screen.reset_stats();
    kb.redraw(&mut screen, BinaryColor::Off).unwrap();
    assert_eq!(screen.drawn, 0);

    let (q, w) = (kb.key(0, 0).bounds, kb.key(0, 1).bounds);
    kb.handle_button(NavButton::Right);
    kb.redraw(&mut screen, BinaryColor::Off).unwrap();
    let both = Rectangle::with_corners(q.top_left, w.bottom_right().unwrap());
    assert_eq!(screen.touched, Some(both));
    assert!(screen.drawn * 10 < full);
}

#[test]
fn touch_outside_keys_does_nothing() {
    let mut kb = keyboard(Layout::QWERTY);
    assert_eq!(kb.handle_touch(Point::zero()), None);
    assert_eq!(kb.pressed, None);
}

#[test]
fn up_from_first_row_focuses_the_field() {
    // Disabled by default: Up wraps to the last row.
    let mut kb = keyboard(Layout::QWERTY);
    kb.handle_button(NavButton::Up);
    assert!(!kb.is_field_focused());
    assert_eq!(kb.selected.0, 3);

    let mut kb = Keyboard::new(config(Layout::QWERTY).with_field_navigation(true)).unwrap();
    kb.handle_button(NavButton::Right);
    kb.handle_button(NavButton::Down);
    kb.handle_button(NavButton::Up);
    assert!(!kb.is_field_focused());
    let before = kb.selected;
    assert_eq!(before.0, 0);
    kb.handle_button(NavButton::Up);
    assert!(kb.is_field_focused());
    assert_eq!(kb.snapshot().look_of(&kb.selected_key()), KeyLook::Idle);

    assert_eq!(kb.handle_button(NavButton::Up), None);
    assert_eq!(
        kb.handle_button(NavButton::Left),
        Some(KeyEvent::CursorLeft)
    );
    assert_eq!(
        kb.handle_button(NavButton::Right),
        Some(KeyEvent::CursorRight)
    );
    assert!(kb.is_field_focused());

    // Back on the key that was selected before.
    assert_eq!(kb.handle_button(NavButton::Down), None);
    assert!(!kb.is_field_focused());
    assert_eq!(kb.selected, before);

    kb.handle_button(NavButton::Up);
    assert_eq!(kb.handle_button(NavButton::Validate), None);
    assert!(!kb.is_field_focused());

    kb.set_field_focused(true);
    kb.handle_touch(kb.key(1, 2).bounds.center());
    assert!(!kb.is_field_focused());
    assert_eq!(kb.selected, (1, 2));
}

#[test]
fn invalid_configs_are_rejected() {
    const EMPTY_ROW: Layout = Layout::new(&[Page::new("x", &[&[]])]);
    const BAD_PAGE: Layout = Layout::new(&[Page::new("x", &[&[KeyAction::Page(1)]])]);
    assert_eq!(
        Keyboard::new(config(Layout::new(&[]))).err(),
        Some(ConfigError::EmptyLayout)
    );
    assert_eq!(
        Keyboard::new(config(EMPTY_ROW)).err(),
        Some(ConfigError::EmptyLayout)
    );
    assert_eq!(
        Keyboard::new(config(BAD_PAGE)).err(),
        Some(ConfigError::InvalidPage(KeyPosition {
            page: 0,
            row: 0,
            col: 0
        }))
    );

    let mut tiny = config(Layout::QWERTY);
    tiny.bounds.size = Size::new(80, 40);
    let Err(ConfigError::LabelTooLarge { size, max, .. }) = Keyboard::new(tiny) else {
        panic!("expected LabelTooLarge");
    };
    assert!(size.width > max.width || size.height > max.height);
}

#[test]
fn set_config_keeps_state_or_fails_atomically() {
    let mut kb = keyboard(Layout::QWERTY);
    kb.handle_touch(kb.key(3, 1).bounds.center());
    assert_eq!(kb.page(), 1);

    let mut tiny = config(Layout::QWERTY);
    tiny.bounds.size = Size::new(10, 10);
    assert!(kb.set_config(tiny).is_err());
    assert_eq!(kb.page(), 1);

    kb.set_config(config(KEYPAD)).unwrap();
    assert_eq!(kb.page(), 0);
}

#[test]
fn set_config_while_a_key_is_held_does_not_panic() {
    let mut kb = keyboard(Layout::QWERTY);
    let mut screen = Screen::new();
    // Hold 'p' (row 0, column 9), which does not exist on the keypad.
    for _ in 0..9 {
        kb.handle_button(NavButton::Right);
    }
    kb.handle_button(NavButton::Validate);
    kb.redraw(&mut screen, BinaryColor::Off).unwrap();

    kb.set_config(config(KEYPAD)).unwrap();
    kb.redraw(&mut screen, BinaryColor::Off).unwrap();
    kb.release();
    kb.redraw(&mut screen, BinaryColor::Off).unwrap();
}

#[test]
fn huge_spacing_is_rejected_without_overflow() {
    let config = config(Layout::QWERTY).with_spacing(u32::MAX);
    assert!(matches!(
        Keyboard::new(config),
        Err(ConfigError::LabelTooLarge { .. })
    ));
}

#[test]
#[should_panic(expected = "ASCII")]
fn chars_rejects_non_ascii_bytes() {
    let _ = KeyAction::chars(&[b'a', 0xE9]);
}
