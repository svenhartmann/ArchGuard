package models

import "gorm.io/gorm"

var _ *gorm.DB

// Account is declared in another file of the package.
func (Account) TableName() string {
	return "accounts_x"
}
