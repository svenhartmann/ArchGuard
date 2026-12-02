import psycopg2


def run(cur):
    cur.execute("SELECT id FROM orders")
