package models

import "gorm.io/gorm"

var _ *gorm.DB

type Ledger struct {
	ID int
}

func (Ledger) TableName() (name string) {
	return "ledgers_x"
}
