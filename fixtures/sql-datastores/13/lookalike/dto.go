package models

import "gorm.io/gorm"

// CreateOrder is a request body: json tags only.
type CreateOrder struct {
	Name  string `json:"name"`
	Items []int  `json:"items" yaml:"items"`
}

// Row is read with sqlx, not GORM.
type Row struct {
	ID int `db:"id"`
}

type Names []string

func (Names) TableName() string {
	return "not_a_struct"
}

type Tag struct {
	Key string `xgorm:"size:3"`
}

// gorm.Model in a comment
var _ = "gorm.Model"

func use(db *gorm.DB) {
	// db.Table("in_comment")
	_ = `db.Table("in_string")`
	db.Table("select * from t").Find(nil)
}
