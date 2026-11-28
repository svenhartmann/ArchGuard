import sqlite3


def f(cur, table):
    cur.execute("SELECT * FROM %s WHERE id = 1" % table)
