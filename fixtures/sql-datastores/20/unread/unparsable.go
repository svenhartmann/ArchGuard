package repo

import "database/sql"

func F(db *sql.DB) {
	db.Query("SELECT FROM WHERE")
}
