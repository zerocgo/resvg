### resvg

[![CI](https://github.com/zerocgo/resvg/actions/workflows/ci.yml/badge.svg)](https://github.com/zerocgo/resvg/actions/workflows/ci.yml)
[![Go Reference](https://pkg.go.dev/badge/github.com/zerocgo/resvg.svg)](https://pkg.go.dev/github.com/zerocgo/resvg)

Zero-`cgo` Go bindings for [`resvg`](https://github.com/linebender/resvg) powered by [`scarf`](https://github.com/ekesti/scarf).

Renders SVG documents to premultiplied RGBA8 buffers, `*image.RGBA`, or PNG with `CGO_ENABLED=0` across 64-bit `linux`, `darwin`, and `windows` (`amd64` and `arm64`).

#### Usage

```sh
go get github.com/zerocgo/resvg
```

```go
img, err := resvg.RenderImage(svgBytes, resvg.DefaultRenderOptions())
if err != nil {
	log.Fatal(err)
}

// Or stream directly from an io.Reader:
img, err = resvg.RenderReader(r, resvg.DefaultRenderOptions())

// Parse once, render at multiple sizes/DPIs directly into Go slices:
tree, err := resvg.TreeParse(svgBytes)
if err != nil {
	log.Fatal(err)
}
defer tree.Close()

hiDPI, err := tree.RenderImage(resvg.RenderOptions{
	Fit:   resvg.FitModeWidth{Value: 64},
	Scale: 2,
})
```

##### Reusable Font Database

Scan system fonts once or load custom TTF/OTF/TTC font bytes from memory, and reuse the `*resvg.FontDatabase` across thousands of SVG parses:

```go
fonts := resvg.FontDatabaseNewSystem()
defer fonts.Close()

fonts.LoadFontData(customFontBytes)
// or: err := fonts.LoadFontFile("/path/to/font.ttf")

tree, err := resvg.TreeParseWithFonts(svgBytes, fonts)
if err != nil {
	log.Fatal(err)
}
defer tree.Close()
```

##### Node Bounding Boxes & Subregion Tiling

Inspect any SVG element by `id` and render cropped canvas subregions directly into caller-allocated buffers:

```go
if bbox := tree.NodeBbox("hero"); bbox != nil {
	info, err := tree.MeasureRegion(resvg.DefaultRenderOptions(), *bbox)
	if err != nil {
		log.Fatal(err)
	}
	buf := make([]byte, info.ByteLen)
	_, err = tree.RenderRegionRgbaInto(resvg.DefaultRenderOptions(), *bbox, buf)
}
```

For zero-copy GPU texture uploads, call `tree.RenderRgba(opts)` (or `tree.RenderRegionRgba(opts, region)`) to receive a `*scarf.OwnedBytes` view backed by Rust memory, or `tree.RenderRgbaInto(opts, dst)` / `tree.RenderRegionRgbaInto(opts, region, dst)` to render directly into a caller-allocated slice.

#### Benchmarks

Measured on Linux `amd64` (Ryzen 7 PRO 8840HS, Go 1.27.3 `CGO_ENABLED=0`, release `cdylib` with `lto = "fat"`, reproducible via `just bench`):

| Workload | Time/op | Go Heap Allocs |
| --- | ---: | ---: |
| Icon 64x64 (`Tree.RenderRgbaInto`) | `37.4 µs` | `0 B` (`0 allocs`) |
| Icon 64x64 parse + render (`RenderRgbaInto`) | `47.8 µs` | `0 B` (`0 allocs`) |
| Icon 256x256 (`Tree.RenderRgbaInto`) | `312 µs` | `0 B` (`0 allocs`) |
| 64-shape scene 512x512 (`Tree.RenderRgbaInto`) | `2.25 ms` | `0 B` (`0 allocs`) |

### License

[MIT](LICENSE). Made by [Ray](https://github.com/so1ve) & [Ekesti Labs](https://github.com/ekesti) with ♥️
