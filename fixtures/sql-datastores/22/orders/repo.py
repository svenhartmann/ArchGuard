import psycopg2


def save(cur, order):
    cur.execute("INSERT INTO orders (id, total) VALUES (%s, %s)", order)
    cur.execute("SELECT id FROM customers WHERE id = %s", (1,))
