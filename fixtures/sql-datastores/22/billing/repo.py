import psycopg2


def settle(cur, order):
    cur.execute("UPDATE orders SET paid = true WHERE id = %s", order)
    cur.execute("INSERT INTO invoices (order_id) VALUES (%s)", order)
