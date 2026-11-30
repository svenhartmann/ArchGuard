package repo

import (
	"gorm.io/gorm"
	"text/tabwriter"
)

type Report struct {
	gorm.Model
}

func Print(tw *tabwriter.Writer) {
	tw.Table("report_rows")
}
