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

For zero-copy GPU texture uploads, call `tree.RenderRgba(opts)` to receive a `*runtime.OwnedBytes` view backed by Rust memory, or `tree.RenderRgbaInto(opts, dst)` to render directly into a caller-allocated slice.

#### Benchmarks

Measured on Linux `amd64` (Ryzen 7 PRO 8840HS, Go 1.27.3 `CGO_ENABLED=0`, release `cdylib` with `lto = "thin"`):

| Workload | Native Rust | `zerocgo/resvg` | Pure Go (`oksvg`) | Speedup vs Go |
| --- | ---: | ---: | ---: | ---: |
| Icon 64×64 (`RenderRgbaInto`) | `45.8 µs` | `47.8 µs` (`0 B`) | `240.5 µs` (`53.5 KB`) | **5.0×** |
| Icon 256×256 (`RenderRgbaInto`) | `328.5 µs` | `339.6 µs` (`0 B`) | `3.49 ms` (`812 KB`) | **10.3×** |
| Scene 512×512 (`RenderRgbaInto`) | `4.11 ms` | `3.62 ms` (`0 B`) | `22.94 ms` (`4.23 MB`) | **6.3×** |

### License

[MIT](LICENSE). Made by [Ray](https://github.com/so1ve) & [Ekesti Labs](https://github.com/ekesti) with ♥️
