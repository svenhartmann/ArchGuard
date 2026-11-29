package models

import "gorm.io/gorm"

type HTTPRequest struct {
	gorm.Model
}

type OAuth2Token struct {
	gorm.Model
}

type UserID struct {
	gorm.Model
}
