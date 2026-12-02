import psycopg2


def save(cur, order):
    cur.execute("INSERT INTO parcels (id, total) VALUES (%s, %s)", order)
