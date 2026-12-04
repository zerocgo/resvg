package resvg

import (
	"image"
	"io"
)

// DefaultRenderOptions returns options rendering at the SVG's natural size with
// a transparent background.
func DefaultRenderOptions() RenderOptions {
	return RenderOptions{
		Fit:   FitModeOriginal{},
		Scale: 1,
	}
}

// TreeParseReader reads an SVG document from r and parses it into a reusable Tree.
func TreeParseReader(r io.Reader) (*Tree, error) {
	data, err := io.ReadAll(r)
	if err != nil {
		return nil, err
	}
	return TreeParse(data)
}

// TreeParseReaderWithFonts reads an SVG document from r and parses it using
// the provided reusable FontDatabase.
func TreeParseReaderWithFonts(r io.Reader, fonts *FontDatabase) (*Tree, error) {
	data, err := io.ReadAll(r)
	if err != nil {
		return nil, err
	}
	return TreeParseWithFonts(data, fonts)
}

// RenderImage parses and renders svg into a standard premultiplied *image.RGBA.
func RenderImage(svg []byte, opts RenderOptions) (*image.RGBA, error) {
	tree, err := TreeParse(svg)
	if err != nil {
		return nil, err
	}
	defer tree.Close()
	return tree.RenderImage(opts)
}

// RenderReader reads an SVG document from r and renders it into a standard
// premultiplied *image.RGBA.
func RenderReader(r io.Reader, opts RenderOptions) (*image.RGBA, error) {
	tree, err := TreeParseReader(r)
	if err != nil {
		return nil, err
	}
	defer tree.Close()
	return tree.RenderImage(opts)
}

// RenderImage renders the parsed SVG tree into a standard premultiplied *image.RGBA.
func (o *Tree) RenderImage(opts RenderOptions) (*image.RGBA, error) {
	info, err := o.Measure(opts)
	if err != nil {
		return nil, err
	}
	img := image.NewRGBA(image.Rect(0, 0, int(info.Width), int(info.Height)))
	if _, err := o.RenderRgbaInto(opts, img.Pix); err != nil {
		return nil, err
	}
	return img, nil
}

// RenderRegionImage renders a cropped SVG canvas region into a standard
// premultiplied *image.RGBA.
func (o *Tree) RenderRegionImage(opts RenderOptions, region Rect) (*image.RGBA, error) {
	info, err := o.MeasureRegion(opts, region)
	if err != nil {
		return nil, err
	}
	img := image.NewRGBA(image.Rect(0, 0, int(info.Width), int(info.Height)))
	if _, err := o.RenderRegionRgbaInto(opts, region, img.Pix); err != nil {
		return nil, err
	}
	return img, nil
}
