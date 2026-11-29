package models

import (
	"gorm.io/gorm"
	"gorm.io/gorm/schema"
)

type Shipment struct {
	gorm.Model
}

func (Shipment) TableName(n schema.Namer) string {
	return n.TableName("shipment")
}
