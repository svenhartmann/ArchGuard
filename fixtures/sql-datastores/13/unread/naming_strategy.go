package models

import (
	"gorm.io/gorm"
	"gorm.io/gorm/schema"
)

type Parcel struct {
	gorm.Model
}

func open(dial gorm.Dialector) (*gorm.DB, error) {
	return gorm.Open(dial, &gorm.Config{
		NamingStrategy: schema.NamingStrategy{TablePrefix: "t_", SingularTable: true},
	})
}
