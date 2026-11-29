package repo

import "database/sql"

func F(db *sql.DB, cond string) {
	db.Query("SELECT * FROM t WHERE " + cond)
}
