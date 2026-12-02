import psycopg2


def run(cur):
    cur.execute("INSERT INTO orders (id) VALUES (1)")
