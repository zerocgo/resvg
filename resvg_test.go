package resvg

import (
	"bytes"
	"errors"
	"image/png"
	"os"
	"path/filepath"
	"testing"

	scarf "github.com/ekesti/scarf/runtime"
)

const testSVG = `<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="0 0 32 16">
  <rect x="0" y="0" width="16" height="16" fill="#ff0000"/>
  <rect x="16" y="0" width="16" height="16" fill="#00ff00"/>
</svg>`

func testLibPath(t testing.TB) string {
	t.Helper()
	if p := os.Getenv("SCARF_TEST_LIB"); p != "" {
		return p
	}
	return filepath.Join("target", "release", scarf.PlatformLibFilename(DefaultLibName))
}

func initDefaultForTest(t testing.TB) {
	t.Helper()
	SetDefaultOptions(scarf.WithPath(testLibPath(t)))
	if err := Init(); err != nil {
		t.Fatalf("Init: %v", err)
	}
}

func TestRenderImageAndFitModes(t *testing.T) {
	initDefaultForTest(t)

	tree, err := TreeParse([]byte(testSVG))
	if err != nil {
		t.Fatalf("TreeParse: %v", err)
	}
	defer tree.Close()

	sz := tree.Size()
	if sz.Width != 32 || sz.Height != 16 {
		t.Fatalf("Size = %+v, want {32 16}", sz)
	}

	img, err := tree.RenderImage(DefaultRenderOptions())
	if err != nil {
		t.Fatalf("RenderImage: %v", err)
	}
	if img.Bounds().Dx() != 32 || img.Bounds().Dy() != 16 {
		t.Fatalf("bounds = %v, want 32x16", img.Bounds())
	}
	left := img.RGBAAt(4, 8)
	right := img.RGBAAt(24, 8)
	if left.R != 255 || left.G != 0 || left.B != 0 || left.A != 255 {
		t.Fatalf("left pixel = %+v, want red", left)
	}
	if right.R != 0 || right.G != 255 || right.B != 0 || right.A != 255 {
		t.Fatalf("right pixel = %+v, want green", right)
	}

	// HiDPI 2x scaling with FitModeWidth.
	scaled, err := tree.RenderImage(RenderOptions{
		Fit:   FitModeWidth{Value: 64},
		Scale: 2,
	})
	if err != nil {
		t.Fatalf("RenderImage scaled: %v", err)
	}
	if scaled.Bounds().Dx() != 128 || scaled.Bounds().Dy() != 64 {
		t.Fatalf("scaled bounds = %v, want 128x64", scaled.Bounds())
	}

	// Contain fit preserves 2:1 aspect ratio inside 20x20 box -> 20x10.
	info, err := tree.Measure(RenderOptions{
		Fit:   FitModeContain{Width: 20, Height: 20},
		Scale: 1,
	})
	if err != nil {
		t.Fatalf("Measure contain: %v", err)
	}
	if info.Width != 20 || info.Height != 10 || info.ByteLen != 20*10*4 {
		t.Fatalf("contain info = %+v, want 20x10", info)
	}
}

func TestOwnedBytesAndPNGAndErrors(t *testing.T) {
	initDefaultForTest(t)

	bg := uint32(0x112233ff)
	ob, err := RenderRgba([]byte(testSVG), RenderOptions{
		Fit:            FitModeOriginal{},
		Scale:          1,
		BackgroundRgba: &bg,
	})
	if err != nil {
		t.Fatalf("RenderRgba: %v", err)
	}
	defer ob.Close()
	if ob.Len() != 32*16*4 {
		t.Fatalf("OwnedBytes len = %d, want %d", ob.Len(), 32*16*4)
	}

	pngBytes, err := RenderPng([]byte(testSVG), DefaultRenderOptions())
	if err != nil {
		t.Fatalf("RenderPng: %v", err)
	}
	defer pngBytes.Close()
	decoded, err := png.Decode(bytes.NewReader(pngBytes.Bytes()))
	if err != nil {
		t.Fatalf("png.Decode: %v", err)
	}
	if decoded.Bounds().Dx() != 32 || decoded.Bounds().Dy() != 16 {
		t.Fatalf("decoded png bounds = %v", decoded.Bounds())
	}

	// Buffer too small returns typed error.
	_, err = RenderRgbaInto([]byte(testSVG), DefaultRenderOptions(), make([]byte, 8))
	var tooSmall ResvgErrorBufferTooSmall
	if !errors.As(err, &tooSmall) || tooSmall.Need != 32*16*4 || tooSmall.Got != 8 {
		t.Fatalf("expected ResvgErrorBufferTooSmall, got %T (%v)", err, err)
	}

	// Invalid XML returns typed Parse error.
	_, err = TreeParse([]byte("<svg><broken"))
	var parseErr ResvgErrorParse
	if !errors.As(err, &parseErr) {
		t.Fatalf("expected ResvgErrorParse, got %T (%v)", err, err)
	}
}
