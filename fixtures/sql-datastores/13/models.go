package models

import (
	"time"

	"gorm.io/gorm"
)

// Order embeds gorm.Model: the table is orders.
type Order struct {
	gorm.Model
	Total float64
}

type (
	// Customer is known by its tags only.
	Customer struct {
		ID   uint   `gorm:"primaryKey"`
		Name string `json:"name" gorm:"size:100"`
	}

	// OrderItem inherits gorm.Model through Base.
	OrderItem struct {
		*Base
		Qty int
	}

	Base struct {
		gorm.Model
	}

	Category struct {
		ID uint `gorm:"primaryKey"`
	}
)

type Audit struct {
	ID    uint
	Stamp time.Time
}

func (Audit) TableName() string {
	return "audit_log"
}

type Invoice struct {
	ID uint
}

func (i *Invoice) TableName() string {
	return "billing.invoices"
}

type Repo[T any] struct {
	gorm.Model
	items []T
}

type Holder struct {
	Meta struct {
		Note string `gorm:"size:10"`
	}
}

func archive(db *gorm.DB) {
	db.
		Table("deleted_users").
		Find(nil)
	db.Table("sales.reports r").Count(nil)
	db.Table("(?) as u", db.Table("inner")).Find(nil)
}
