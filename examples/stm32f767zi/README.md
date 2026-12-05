# NUCLEO-F767ZI + ILI9488 example

The keyboard on real hardware: a NUCLEO-F767ZI board, a 480x320 ILI9488 SPI
display driven by [`mipidsi`](https://crates.io/crates/mipidsi), and five push
buttons, on [Embassy](https://embassy.dev).

It uses `Keyboard::redraw`: after the first frame, pressing a button only sends
the two keys that changed to the display.

## Wiring

Pin names are the ones printed on the Nucleo-144 board (Arduino/Zio headers).
Check them against the board user manual (UM1974) before powering up.

| Display (ILI9488) | STM32 pin | Nucleo header |
| ----------------- | --------- | ------------- |
| VCC               | 3V3       | CN8           |
| GND               | GND       | CN8           |
| SCK               | PA5       | D13           |
| SDI (MOSI)        | PB5       | D22           |
| CS                | PD14      | D10           |
| DC / RS           | PD15      | D9            |
| RESET             | PF12      | D8            |
| LED (backlight)   | 3V3       | CN8           |

MOSI goes to PB5 rather than D11 (PA7): on the Nucleo-144, PA7 is also wired to
the Ethernet PHY. The display's SDO (MISO) pin is not used.

| Button   | STM32 pin | Nucleo header                 |
| -------- | --------- | ----------------------------- |
| Up       | PE9       | D6                            |
| Down     | PE11      | D5                            |
| Left     | PF14      | D4                            |
| Right    | PE13      | D3                            |
| Validate | PC13      | blue **B1 USER** button, on board |

The four direction buttons connect their pin to GND when pressed (internal
pull-ups are enabled).

## Running

You need the `thumbv7em-none-eabihf` target and
[`probe-rs`](https://probe.rs):

```sh
rustup target add thumbv7em-none-eabihf
cargo install probe-rs-tools
```

Then, with the board plugged in through its ST-LINK USB port:

```sh
cd examples/stm32f767zi
cargo run --release
```

The submitted text is printed in the terminal through `defmt`.

## If the display looks wrong

ILI9488 modules differ. In `src/main.rs`, in the `mipidsi::Builder` chain:

- red and blue swapped: change `ColorOrder::Bgr` to `ColorOrder::Rgb`;
- mirrored or rotated image: change the `Orientation` (`rotate`, `flip_horizontal`);
- inverted colors: add `.invert_colors(ColorInversion::Inverted)`;
- garbage or nothing at all: lower `spi_config.frequency`, and check the wires.
