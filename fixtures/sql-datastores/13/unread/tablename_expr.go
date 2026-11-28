package models

import "gorm.io/gorm"

const prefix = "t_"

type Ledger struct {
	gorm.Model
}

func (Ledger) TableName() string {
	return prefix + "ledger"
}
