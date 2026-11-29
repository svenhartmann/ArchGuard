package models

import "gorm.io/gorm"

type Account struct {
	gorm.Model
	Legacy bool
}

func (a Account) TableName() string {
	if a.Legacy {
		return "old_accounts"
	}
	return "accounts"
}
