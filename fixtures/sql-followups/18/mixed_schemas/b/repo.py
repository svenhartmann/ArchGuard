import psycopg2


def run(cur):
    cur.execute("INSERT INTO sales.orders (id) VALUES (1)")
