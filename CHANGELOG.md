# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and
the project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- `handle_button` and `handle_touch` return a `KeyEvent` (`Char`, `Backspace`,
  `Enter`, `Back`) instead of a `KeyAction`; the Space key emits `Char(' ')`.
- `TextFieldStyle` and `TextField` take a single font type for the value and the title.
- Modules are private: import everything from the crate root.
- Key styling: `KeyboardTheme { idle, selected, pressed }` holds one `KeyStyle`
  (frame and font) per state, and `KeyboardConfig::new(bounds, theme)` no longer
  takes fonts. `Keyboard` and `KeyboardConfig` are now generic over `<C, S>` only.
- An active Shift key uses the `selected` font, like its background.
- `ConfigError::LabelTooLarge` gives the label size and the largest size that
  fits: `LabelTooLarge { position, size, max }`, and its message shows both.
- `KeyEvent`, `KeyboardConfig`, `TextFieldStyle`, `FrameStyle`, `CursorStyle`
  and `Labels` are `#[non_exhaustive]`, so that later additions are not breaking:
  match `KeyEvent` with a `_` arm, and build the structs with `new` and the
  `with_*` methods.
- `KeyAction::chars` panics on non-ASCII bytes instead of reading them as Latin-1.
- `KeyStyle::with_frame`, `with_fill`, `with_border` and `with_corner_radius`
  are `const`.
- Builders and getters are `#[must_use]`.
- `TextFieldStyle::with_padding` is documented as the margin on every side,
  which it always was.

### Removed

- `font_fits` and `draw_cursor_bar`.
- `KeyStyleRenderer`, `KeyState` and `KeyboardTheme::new`: use an icon font in
  the theme and `Labels` to draw icons.

### Added

- Text field navigation: with `KeyboardConfig::with_field_navigation(true)`,
  `Up` on the first row moves the focus to the text field (`Keyboard::is_field_focused`,
  `Keyboard::set_field_focused`), where `Left` / `Right` emit the new
  `KeyEvent::CursorLeft` / `KeyEvent::CursorRight`; `Down`, `Validate` or a touch
  on a key give the focus back to the keys.
- `TextField::with_cursor_position`: draws the cursor inside the value, and
  scrolls long values so that the cursor stays visible.
- `TextFieldStyle::height`, the height of a field for its fonts, padding and border.
- `Keyboard::redraw`: draws only the keys whose look changed since the previous
  call (typically 2 keys instead of the whole keyboard), and `Keyboard::invalidate`
  to force a full redraw. `draw` still draws everything.
- `CursorStyle::new`, `CursorStyle::with_width` and `CursorStyle::with_gap`.
- `Labels::with_shift`, `with_caps_lock`, `with_backspace`, `with_space`,
  `with_enter` and `with_back`.
- `TextFieldStyle` implements `PartialEq` and `Eq`.

### Fixed

- Switching to a page with fewer rows no longer moves the selection from a
  letter row to the action row.
- `Keyboard::set_config` while a key is held no longer makes the next
  `redraw` panic when that key does not exist in the new layout.
- No arithmetic overflow (panic in debug builds) with very large spacing,
  padding or cursor sizes.
- A `TextField` title wider than the field is clipped to its bounds.

## [0.1.2]

### Fixed

- docs.rs build: `doc_auto_cfg` was removed from nightly rustdoc, use `doc_cfg`.
- README images use absolute URLs, so they show on crates.io and docs.rs.

## [0.1.0]

### Added

- `Keyboard` widget: QWERTY layout with a digits and symbols page, custom
  layouts, one-shot Shift and caps lock, button and touch input.
- Equal-sized letter keys computed from the bounds, full-width action row,
  `Keyboard::keys_bounds` to align other widgets.
- `TextField` widget with title, frame, cursor and horizontal scrolling.
- `FrameStyle`, `KeyboardTheme` and the `KeyStyleRenderer` trait for styling.
- `FontStyle` trait, implemented for `MonoTextStyle` and, behind the `glyphix`
  feature, `GlyphixStyle`.
- Configuration checked by `Keyboard::new` (`ConfigError`).
