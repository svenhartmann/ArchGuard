import psycopg2


def save(cur, order):
    cur.execute("INSERT INTO orders (id, total) VALUES (%s, %s)", order)
