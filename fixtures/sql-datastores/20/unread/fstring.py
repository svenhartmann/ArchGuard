import sqlite3


def f(cur, table):
    cur.execute(f"SELECT * FROM {table} WHERE id = 1")
