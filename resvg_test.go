package resvg

import (
	"bytes"
	"errors"
	"image/png"
	"os"
	"strings"
	"testing"
	"testing/iotest"

	scarf "github.com/ekesti/scarf/runtime"
)

const testSVG = `<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="0 0 32 16">
  <rect x="0" y="0" width="16" height="16" fill="#ff0000"/>
  <rect id="hero" x="16" y="0" width="16" height="16" fill="#00ff00"/>
</svg>`

const testRegionSVG = `<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="0 0 32 16">
  <rect x="0" y="0" width="32" height="16" fill="#ff0000"/>
  <rect id="hero" x="16" y="4" width="12" height="8" fill="#00ff00"/>
</svg>`

const testTextSVG = `<svg xmlns="http://www.w3.org/2000/svg" width="64" height="24" viewBox="0 0 64 24">
  <rect x="0" y="0" width="64" height="24" fill="#ffffff"/>
  <text x="4" y="18" font-size="16" fill="#000000">Hi</text>
</svg>`

func initTestLib(t testing.TB) {
	t.Helper()
	if p := os.Getenv("SCARF_TEST_LIB"); p != "" {
		if err := Init(scarf.WithPath(p)); err != nil {
			t.Fatalf("Init(%q): %v", p, err)
		}
		return
	}
	if err := Init(); err != nil {
		if os.Getenv("SCARF_REQUIRE_EMBEDDED") != "" {
			t.Fatalf("Init() with embedded library failed: %v", err)
		}
		t.Skipf("skipping FFI test (set SCARF_TEST_LIB or embed native lib): %v", err)
	}
}

func TestRenderImageAndFitModes(t *testing.T) {
	initTestLib(t)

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
	initTestLib(t)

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

func TestFontDatabase(t *testing.T) {
	initTestLib(t)

	empty := FontDatabaseNewEmpty()
	defer empty.Close()
	if got := empty.FaceCount(); got != 0 {
		t.Fatalf("empty FaceCount = %d, want 0", got)
	}

	// Invalid bytes do not panic and add no faces.
	empty.LoadFontData([]byte("not a font"))
	if got := empty.FaceCount(); got != 0 {
		t.Fatalf("FaceCount after invalid data = %d, want 0", got)
	}

	// Missing font file returns typed ResvgErrorFont.
	err := empty.LoadFontFile("/nonexistent/resvg-test-font.ttf")
	var fontErr ResvgErrorFont
	if !errors.As(err, &fontErr) {
		t.Fatalf("expected ResvgErrorFont, got %T (%v)", err, err)
	}

	// Reusable system font database parses multiple SVGs cleanly.
	sys := FontDatabaseNewSystem()
	defer sys.Close()
	for range 3 {
		tree, err := TreeParseWithFonts([]byte(testTextSVG), sys)
		if err != nil {
			t.Fatalf("TreeParseWithFonts(sys): %v", err)
		}
		img, err := tree.RenderImage(DefaultRenderOptions())
		tree.Close()
		if err != nil {
			t.Fatalf("RenderImage with system fonts: %v", err)
		}
		if img.Bounds().Dx() != 64 || img.Bounds().Dy() != 24 {
			t.Fatalf("bounds = %v, want 64x24", img.Bounds())
		}
	}

	// Empty font database also parses SVGs cleanly.
	tree, err := TreeParseWithFonts([]byte(testSVG), empty)
	if err != nil {
		t.Fatalf("TreeParseWithFonts(empty): %v", err)
	}
	defer tree.Close()
	if sz := tree.Size(); sz.Width != 32 || sz.Height != 16 {
		t.Fatalf("Size = %+v, want {32 16}", sz)
	}
}

func TestNodeBboxAndRenderRegion(t *testing.T) {
	initTestLib(t)

	tree, err := TreeParse([]byte(testRegionSVG))
	if err != nil {
		t.Fatalf("TreeParse: %v", err)
	}
	defer tree.Close()

	bbox := tree.NodeBbox("hero")
	if bbox == nil {
		t.Fatal("NodeBbox(hero) = nil, want non-nil")
	}
	wantBbox := Rect{X: 16, Y: 4, Width: 12, Height: 8}
	if *bbox != wantBbox {
		t.Fatalf("NodeBbox(hero) = %+v, want %+v", *bbox, wantBbox)
	}
	if missing := tree.NodeBbox("does-not-exist"); missing != nil {
		t.Fatalf("NodeBbox(does-not-exist) = %+v, want nil", *missing)
	}

	opts := DefaultRenderOptions()
	info, err := tree.MeasureRegion(opts, *bbox)
	if err != nil {
		t.Fatalf("MeasureRegion: %v", err)
	}
	if info.Width != 12 || info.Height != 8 || info.ByteLen != 12*8*4 {
		t.Fatalf("MeasureRegion = %+v, want 12x8", info)
	}

	buf := make([]byte, info.ByteLen)
	gotInfo, err := tree.RenderRegionRgbaInto(opts, *bbox, buf)
	if err != nil {
		t.Fatalf("RenderRegionRgbaInto: %v", err)
	}
	if gotInfo != info {
		t.Fatalf("RenderRegionRgbaInto info = %+v, want %+v", gotInfo, info)
	}
	// Every pixel inside the cropped hero region must be green.
	for i := 0; i < len(buf); i += 4 {
		if buf[i] != 0 || buf[i+1] != 255 || buf[i+2] != 0 || buf[i+3] != 255 {
			t.Fatalf("pixel %d = %v, want green [0 255 0 255]", i/4, buf[i:i+4])
		}
	}

	// Scaled cropped region renders cleanly via RenderRegionImage.
	scaledImg, err := tree.RenderRegionImage(RenderOptions{
		Fit:   FitModeOriginal{},
		Scale: 2,
	}, *bbox)
	if err != nil {
		t.Fatalf("RenderRegionImage scaled: %v", err)
	}
	if scaledImg.Bounds().Dx() != 24 || scaledImg.Bounds().Dy() != 16 {
		t.Fatalf("scaled region bounds = %v, want 24x16", scaledImg.Bounds())
	}
	center := scaledImg.RGBAAt(12, 8)
	if center.R != 0 || center.G != 255 || center.B != 0 || center.A != 255 {
		t.Fatalf("scaled center pixel = %+v, want green", center)
	}

	// Zero-sized region returns typed InvalidDimensions error.
	_, err = tree.RenderRegionRgbaInto(opts, Rect{X: 0, Y: 0, Width: 0, Height: 8}, buf)
	var invalidDim ResvgErrorInvalidDimensions
	if !errors.As(err, &invalidDim) {
		t.Fatalf("expected ResvgErrorInvalidDimensions, got %T (%v)", err, err)
	}

	// Undersized destination buffer returns typed BufferTooSmall error.
	_, err = tree.RenderRegionRgbaInto(opts, *bbox, make([]byte, 4))
	var tooSmall ResvgErrorBufferTooSmall
	if !errors.As(err, &tooSmall) || tooSmall.Need != info.ByteLen || tooSmall.Got != 4 {
		t.Fatalf("expected ResvgErrorBufferTooSmall, got %T (%v)", err, err)
	}
}

func TestReaderHelpers(t *testing.T) {
	initTestLib(t)

	tree, err := TreeParseReader(strings.NewReader(testSVG))
	if err != nil {
		t.Fatalf("TreeParseReader: %v", err)
	}
	defer tree.Close()
	if sz := tree.Size(); sz.Width != 32 || sz.Height != 16 {
		t.Fatalf("TreeParseReader Size = %+v, want {32 16}", sz)
	}

	img, err := RenderReader(strings.NewReader(testSVG), DefaultRenderOptions())
	if err != nil {
		t.Fatalf("RenderReader: %v", err)
	}
	if img.Bounds().Dx() != 32 || img.Bounds().Dy() != 16 {
		t.Fatalf("RenderReader bounds = %v, want 32x16", img.Bounds())
	}
	left := img.RGBAAt(4, 8)
	right := img.RGBAAt(24, 8)
	if left.R != 255 || left.G != 0 || left.B != 0 || left.A != 255 {
		t.Fatalf("left pixel = %+v, want red", left)
	}
	if right.R != 0 || right.G != 255 || right.B != 0 || right.A != 255 {
		t.Fatalf("right pixel = %+v, want green", right)
	}

	fonts := FontDatabaseNewEmpty()
	defer fonts.Close()
	treeWithFonts, err := TreeParseReaderWithFonts(strings.NewReader(testSVG), fonts)
	if err != nil {
		t.Fatalf("TreeParseReaderWithFonts: %v", err)
	}
	defer treeWithFonts.Close()

	// Reader errors propagate directly.
	readBoom := errors.New("read failed")
	if _, err := RenderReader(iotest.ErrReader(readBoom), DefaultRenderOptions()); !errors.Is(err, readBoom) {
		t.Fatalf("expected %v, got %v", readBoom, err)
	}
}
