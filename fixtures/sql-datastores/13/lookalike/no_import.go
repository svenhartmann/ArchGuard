package models

type Order struct {
	ID uint `gorm:"primaryKey"`
}

func (Order) TableName() string {
	return "orders_elsewhere"
}

func read(db interface{ Table(string) int }) int {
	return db.Table("not_gorm")
}
