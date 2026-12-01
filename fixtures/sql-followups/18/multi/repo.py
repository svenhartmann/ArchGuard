import psycopg2


def save(cur, order):
    cur.execute("INSERT INTO ledger (id, total) VALUES (%s, %s)", order)
