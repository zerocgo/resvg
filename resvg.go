package resvg

import "image"

// DefaultRenderOptions returns options rendering at the SVG's natural size with
// a transparent background.
func DefaultRenderOptions() RenderOptions {
	return RenderOptions{
		Fit:   FitModeOriginal{},
		Scale: 1,
	}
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
