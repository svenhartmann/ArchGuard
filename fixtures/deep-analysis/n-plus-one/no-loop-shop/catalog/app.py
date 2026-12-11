import psycopg2


def load_catalog(cur, category_id):
    cur.execute("SELECT * FROM products WHERE category_id = %s", (category_id,))
    return cur.fetchall()


def get_catalog(cur, category_id):
    return load_catalog(cur, category_id)
