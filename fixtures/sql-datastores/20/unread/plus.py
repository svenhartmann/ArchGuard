import sqlite3


def f(cur, cond):
    cur.execute("SELECT * FROM t WHERE " + cond)
