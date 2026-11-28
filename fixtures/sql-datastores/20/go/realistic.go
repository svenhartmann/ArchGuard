package repo

import (
	"context"
	"database/sql"
)

// body
const ordersSQL = `SELECT id, total FROM orders WHERE customer_id = $1`

func Load(ctx context.Context, db *sql.DB, q Queue, jobs Jobs, h Http) {
	db.Query("SELECT * FROM customers WHERE id = ?", 1)
	db.QueryContext(ctx, ordersSQL, 1)
	db.Exec("INSERT INTO items (a, b) VALUES ($1, $2)", 1, 2)
	db.QueryRow(`
		SELECT count(*) FROM stock
		WHERE sku = $1`, "x")
	db.ExecContext(ctx, "DELETE FROM sessions WHERE expires < now()")
	stmt, _ := db.Prepare("SELECT a.id FROM accounts a JOIN users u ON u.id = a.user_id")
	db.Query(
		"SELECT * FROM audit WHERE id = 1",
	)
	db.Query("SELECT * FROM invoices")
	q.Query("rebuild-index")
	q.Exec("send mail")
	jobs.Prepare("nightly")
	jobs.Query("Select the next job to run")
	jobs.Exec("Update the dashboard")
	jobs.QueryRow("Insert coin to play")
	jobs.Exec("With care now")
	h.Get("/api/select_all")
}
