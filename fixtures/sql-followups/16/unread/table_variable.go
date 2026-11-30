package repo

import "gorm.io/gorm"

func Count(db *gorm.DB, name string) int64 {
	var n int64
	db.Table(name).Count(&n)
	return n
}
