package models

import "gorm.io/gorm"

type Person struct {
	gorm.Model
}

type Fish struct {
	gorm.Model
}

type Status struct {
	gorm.Model
}

type Wolf struct {
	gorm.Model
}
