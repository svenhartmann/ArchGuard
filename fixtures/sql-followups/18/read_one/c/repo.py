import psycopg2


def run(cur):
    cur.execute("INSERT INTO crm.orders (id) VALUES (1)")
