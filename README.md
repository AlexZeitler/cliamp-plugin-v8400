# cliamp-plugin-v8400

https://github.com/user-attachments/assets/8d0a6869-5ae7-4a24-97fc-1391308f4ce4

A perspective level display for [cliamp](https://cliamp.stream), modeled on the
liquid crystal display of the Grundig V 8400, a hi-fi amplifier from the late
1980s. Two wings, a power meter and a tone display open up from one vanishing
point, drawn with Unicode braille (U+2800 to U+28FF).

This is a fan project. It is not affiliated with Grundig.

## Install

The plugin needs cliamp 3.

```sh
cliamp plugins install AlexZeitler/cliamp-plugin-v8400
```

The installer shows the SHA-256 and the permissions of `v8400.wasm` and asks for
your approval. The plugin needs no permissions. Then start cliamp and press `v`
to cycle visualizers until `v8400` appears, or start it directly:

```sh
cliamp --visualizer v8400
```

Press `V` for the full-screen view.

To pin a specific version:

```sh
cliamp plugins install AlexZeitler/cliamp-plugin-v8400@v1.0.0
```

Remove with:

```sh
cliamp plugins remove v8400
```

## What it shows

From 18 lines and 60 columns on, the plugin draws the whole display:

| Element  | Follows                                          |
|----------|--------------------------------------------------|
| L and R  | Mids and treble, both wings always move together |
| POWER    | Bass                                             |
| TONE     | Bass on the left, treble on the right            |
| dB scale | Nothing, it is decoration                        |

Smaller panels, such as the default view of cliamp, show only the two wings and
the scale. The wings lie on their side there and split into frequency lanes,
with the bass at the bottom.

## Tuning

The constants are at the top of `src/display.rs`:

| Constant                         | Effect                                   |
|----------------------------------|------------------------------------------|
| `LIT`, `HOT`, `DIM`              | Color codes: lit, outer rings, unlit     |
| `HOT_FROM`                       | Level from which the accent color starts |
| `RELEASE_FRAMES`                 | How slowly the automatic gain recovers   |
| `MIN_PEAK`                       | Smallest peak the gain amplifies to full |
| `CONTRAST`, `CONTRAST_TOTAL`     | Exponents that spread the level range    |
| `RINGS`                          | Rings per surface in the full display    |
| `MIN_FULL_ROWS`, `MIN_FULL_COLS` | Panel size that shows the full display   |

`CONTRAST_TOTAL` applies to the wings of the full display, POWER and the bass
side of TONE. `CONTRAST` applies to everything else.

The installed `.wasm` file is compiled. Change the constants, then build and
install your own file. The build needs Rust with the WebAssembly target
(`rustup target add wasm32-unknown-unknown`).

```sh
cliamp plugins build .
cliamp plugins remove v8400
cliamp plugins install ./v8400.wasm
```

## How it works

cliamp gives visualizer plugins ten mono spectrum values per frame. There are no
separate channels, so L and R mirror each other.

Every level is measured against its own recent peak, which decays over about 15
seconds. Music fills the bass almost completely and the treble hardly to a
third, so without this gain the outer part of the display would stay dark. The
display therefore shows movement, not absolute levels.

cliamp stops a plugin when one frame takes longer than 50 ms, and the picture
freezes. The plugin computes its geometry once per panel size and spreads that
work over several frames in large panels. After that a frame only compares
levels with thresholds.

The colors are ANSI 16-color codes, so the terminal theme supplies the actual
RGB values. The lit surfaces use bright cyan, the outer two of the ten rings
bright yellow, and the unlit grid bright black.

## Requirements

- cliamp 3
- A terminal with ANSI color support and Unicode braille glyphs

## Related plugins

- [vu-meter](https://github.com/AlexZeitler/cliamp-plugin-vu-meter) - Ten
  analog-needle VU meters, one per spectrum band.
- [led-burst](https://github.com/AlexZeitler/cliamp-plugin-led-burst) - LED
  matrix that bursts outward from a center divider, with peak hold.
- [block-burst](https://github.com/AlexZeitler/cliamp-plugin-block-burst) -
  Nested LED pyramid where each tier responds to a different frequency range.

## License

MIT - see [LICENSE](LICENSE).
