import psycopg2


def load(cur):
    cur.execute("SELECT * FROM orders")
