package repo

import "database/sql"

func F(db *sql.DB, t string) {
	db.Query(fmt.Sprintf("SELECT * FROM %s WHERE id = 1", t))
}
