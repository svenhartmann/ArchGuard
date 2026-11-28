package shop;

import org.springframework.jdbc.core.JdbcTemplate;

class Repo {
    private final JdbcTemplate jdbc;

    void all() {
        jdbc.query("SELECT * FROM t1", m);
        jdbc.query("SELECT * FROM t2 WHERE id = ?", m, 1);
        jdbc.update("UPDATE t3 SET a = 1");
        jdbc.update("INSERT INTO t4 (a) VALUES (?)", 1);
        jdbc.execute("DELETE FROM t5");
        jdbc.queryForObject("SELECT count(*) FROM t6", Long.class);
        jdbc.queryForList("SELECT * FROM t7");
        jdbc.batchUpdate("INSERT INTO t8 (a) VALUES (?)", args);
        jdbc.update("UPDATE t9 SET a = 1 WHERE id = :id", params);
        jdbc.query("SELECT * FROM t10", m);
    }
}
