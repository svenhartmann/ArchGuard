import sqlite3


def f(cur, table):
    cur.execute("SELECT * FROM {} WHERE id = 1".format(table))
