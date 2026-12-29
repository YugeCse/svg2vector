# svg2vector

A Rust library that converts SVG strings into Android VectorDrawable XML.

## Current status

This is an initial MVP, not yet a complete replacement for Android Studio Vector Asset Studio.

Implemented:
- SVG parsing through `usvg`
- SVG path data conversion (`M`, `L`, `Q`, `C`, `Z`)
- Solid fill and stroke colors
- `fill-opacity` / `stroke-opacity` -> `android:fillAlpha` / `android:strokeAlpha`
- Individual path opacity (resolved by usvg into paint alpha)
- Absolute transforms baked into path coordinates
- Basic fill rule and stroke properties
- Warnings for group opacity, clipping, masks, filters, images and unsupported paints

Not yet implemented:
- Correct group opacity compositing (VectorDrawable has no group alpha)
- Gradients, patterns, masks and filter effects
- Full clipPath conversion
- Text-to-path conversion parity with Android Studio
- Pixel-by-pixel compatibility testing

## Usage

```rust
let svg = std::fs::read_to_string("icon.svg")?;
let result = svg2vector::convert(&svg)?;

std::fs::write("icon.xml", result.xml)?;

for warning in result.warnings {
    eprintln!("Warning: {warning}");
}
```

## Important

The converter intentionally reports unsupported features. It must not silently claim visual parity when an SVG effect cannot be represented by Android VectorDrawable.
