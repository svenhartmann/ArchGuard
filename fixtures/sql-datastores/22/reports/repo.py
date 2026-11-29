import psycopg2


def report(cur):
    cur.execute("SELECT * FROM orders")
    cur.execute("SELECT * FROM invoices")
