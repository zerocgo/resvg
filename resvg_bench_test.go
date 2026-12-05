package resvg

import (
	"fmt"
	"strings"
	"testing"
)

const benchIconSVG = `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#3b82f6"/>
      <stop offset="100%" stop-color="#1d4ed8"/>
    </linearGradient>
  </defs>
  <rect x="4" y="4" width="56" height="56" rx="14" fill="url(#bg)"/>
  <circle cx="32" cy="28" r="12" fill="#ffffff" fill-opacity="0.9"/>
  <path d="M16 50 C16 40 48 40 48 50 Z" fill="#ffffff" fill-opacity="0.9"/>
</svg>`

func buildBenchSceneSVG() []byte {
	var b strings.Builder
	b.WriteString(`<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">`)
	b.WriteString(`<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#0f172a"/><stop offset="100%" stop-color="#1e293b"/></linearGradient></defs>`)
	b.WriteString(`<rect width="512" height="512" fill="url(#g)"/>`)
	colors := []string{"#ef4444", "#f59e0b", "#10b981", "#3b82f6", "#8b5cf6", "#ec4899"}
	for i := range 64 {
		x := (i%8)*60 + 16
		y := (i/8)*60 + 16
		c := colors[i%len(colors)]
		fmt.Fprintf(&b, `<rect x="%d" y="%d" width="44" height="44" rx="8" fill="%s" fill-opacity="0.85"/>`, x, y, c)
		fmt.Fprintf(&b, `<circle cx="%d" cy="%d" r="14" fill="#ffffff" fill-opacity="0.35"/>`, x+22, y+22)
	}
	b.WriteString(`</svg>`)
	return []byte(b.String())
}

func BenchmarkRenderIcon64Into(b *testing.B) {
	initTestLib(b)
	tree, err := TreeParse([]byte(benchIconSVG))
	if err != nil {
		b.Fatalf("TreeParse: %v", err)
	}
	defer tree.Close()

	opts := RenderOptions{Fit: FitModeWidth{Value: 64}, Scale: 1}
	dst := make([]byte, 64*64*4)
	b.ResetTimer()
	for b.Loop() {
		if _, err := tree.RenderRgbaInto(opts, dst); err != nil {
			b.Fatalf("RenderRgbaInto: %v", err)
		}
	}
}

func BenchmarkRenderIcon256Into(b *testing.B) {
	initTestLib(b)
	tree, err := TreeParse([]byte(benchIconSVG))
	if err != nil {
		b.Fatalf("TreeParse: %v", err)
	}
	defer tree.Close()

	opts := RenderOptions{Fit: FitModeWidth{Value: 256}, Scale: 1}
	dst := make([]byte, 256*256*4)
	b.ResetTimer()
	for b.Loop() {
		if _, err := tree.RenderRgbaInto(opts, dst); err != nil {
			b.Fatalf("RenderRgbaInto: %v", err)
		}
	}
}

func BenchmarkRenderScene512Into(b *testing.B) {
	initTestLib(b)
	tree, err := TreeParse(buildBenchSceneSVG())
	if err != nil {
		b.Fatalf("TreeParse: %v", err)
	}
	defer tree.Close()

	opts := DefaultRenderOptions()
	dst := make([]byte, 512*512*4)
	b.ResetTimer()
	for b.Loop() {
		if _, err := tree.RenderRgbaInto(opts, dst); err != nil {
			b.Fatalf("RenderRgbaInto: %v", err)
		}
	}
}

func BenchmarkParseAndRenderIcon64(b *testing.B) {
	initTestLib(b)
	svg := []byte(benchIconSVG)
	opts := DefaultRenderOptions()
	dst := make([]byte, 64*64*4)
	b.ResetTimer()
	for b.Loop() {
		if _, err := RenderRgbaInto(svg, opts, dst); err != nil {
			b.Fatalf("RenderRgbaInto: %v", err)
		}
	}
}
