import psycopg2


def normalize_tag(tag):
    return tag.strip().lower()


def fetch_line_items(cur, order_id):
    cur.execute("SELECT * FROM line_items WHERE order_id = %s", (order_id,))
    return cur.fetchall()


def direct_n_plus_one(cur, order_ids):
    rows = []
    for oid in order_ids:
        cur.execute("SELECT * FROM items WHERE order_id = %s", (oid,))
        rows.append(cur.fetchall())
    return rows


def indirect_n_plus_one(cur, order_ids):
    rows = []
    for oid in order_ids:
        rows.append(fetch_line_items(cur, oid))
    return rows


def inner_nested(cells):
    total = 0
    for cell in cells:
        total += cell
    return total


def outer_nested(matrix):
    total = 0
    for row in matrix:
        total += inner_nested(row)
    return total


def recursive_loop_a(nodes):
    for node in nodes:
        recursive_loop_b(node)


def recursive_loop_b(node):
    if node:
        recursive_loop_a(node)


def single_query_no_loop(cur, customer_id):
    cur.execute("SELECT * FROM customers WHERE id = %s", (customer_id,))
    return cur.fetchone()


def query_outside_loop_with_unrelated_loop(cur, setting_id, tags):
    cur.execute("SELECT * FROM settings WHERE id = %s", (setting_id,))
    cleaned = []
    for tag in tags:
        cleaned.append(normalize_tag(tag))
    return cleaned
