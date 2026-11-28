import sqlite3
import pandas as pd
from sqlalchemy import text
# body
ORDERS = "SELECT id, total FROM orders WHERE customer_id = ?"


def load(conn, cur, rows, queue, jobs, http):
    cur.execute("SELECT * FROM customers WHERE id = %s", (1,))
    cur.execute(ORDERS, (1,))
    cur.executemany("INSERT INTO items (a, b) VALUES (?, ?)", rows)
    conn.execute(text("UPDATE stock SET qty = qty - 1 WHERE sku = :sku"))
    pd.read_sql("SELECT * FROM invoices", conn)
    cur.execute(
        """
        DELETE FROM sessions
        WHERE expires < now()
        """
    )
    cur.execute("SELECT a.id FROM accounts a JOIN users u ON u.id = a.user_id")
    cur.execute(
        "SELECT * FROM "
        "audit WHERE id = 1"
    )
    queue.execute("rebuild-index")
    queue.execute("send mail")
    jobs.executemany("nightly", ["a"])
    jobs.execute("Select the next job to run")
    jobs.execute("Update the dashboard")
    jobs.execute("Insert coin to play")
    jobs.execute("With care now")
    http.fetch("/api/select_all")
