package single

import "github.com/maxeo/ctop/models"

// diskDetails returns the disk size of the container (see
// container/size.go) for the detail view of the IO panel.
func (h *Header) diskDetails() models.DetailSection {
	return models.DetailSection{
		Title: "Disk size",
		Rows: []models.DetailRow{
			{Key: "writable layer (size)", Value: h.value("size")},
			{Key: "with the image (vsize)", Value: h.value("vsize")},
			{Key: "note", Value: "every 60s while shown; the image layers are shared by the containers of the same image"},
		},
	}
}
